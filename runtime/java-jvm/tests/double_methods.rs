use java2rust_jvm::{Error, JavaArgument as A, JavaRef, JavaValue, Jvm, ValueKind};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
fn u(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
fn host<T: std::fmt::Debug>(result: java2rust_jvm::Result<'_, T>, code: i32) {
    assert!(
        matches!(result,Err(Error::Host(error))if error.code==code),
        "{result:?}"
    );
}
fn object<'vm>(value: JavaValue<'vm>) -> JavaRef<'vm> {
    value.into_reference().unwrap().unwrap()
}
#[test]
fn checked_double_methods_preserve_lanes_bits_interface_dispatch_and_throwables() {
    let scratch = std::env::temp_dir().join(format!(
        "java2rust-double-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let classes = scratch.join("classes");
    std::fs::create_dir_all(&classes).unwrap();
    let empty = scratch.join("empty");
    std::fs::create_dir(&empty).unwrap();
    let jdk = Path::new(env!("JAVA2RUST_JVM_BUILD_JDK"));
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/DoubleMethodProbe.java");
    let guarded = vec![
        source.clone(),
        jdk.join("bin/java"),
        jdk.join("bin/javac"),
        jdk.join("lib/modules"),
        jdk.join("release"),
    ];
    let inputs = guarded
        .iter()
        .map(|p| (p.clone(), std::fs::read(p).unwrap()))
        .collect::<Vec<_>>();
    let check = || {
        for (path, bytes) in &inputs {
            assert_eq!(std::fs::read(path).unwrap(), *bytes, "{}", path.display());
        }
    };
    let clear = |command: &mut Command| {
        for key in [
            "JAVA_TOOL_OPTIONS",
            "_JAVA_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "JDK_JAVAC_OPTIONS",
            "CLASSPATH",
        ] {
            command.env_remove(key);
        }
    };
    let mut javac = Command::new(jdk.join("bin/javac"));
    clear(&mut javac);
    let output = javac
        .args([
            "-J-Xss8m",
            "-g",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
        ])
        .arg(&empty)
        .arg("-sourcepath")
        .arg(&empty)
        .arg("-d")
        .arg(&classes)
        .arg(&source)
        .output()
        .unwrap();
    check();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let class_inputs = std::fs::read_dir(&classes)
        .unwrap()
        .map(|entry| {
            let p = entry.unwrap().path();
            let bytes = std::fs::read(&p).unwrap();
            (p, bytes)
        })
        .collect::<Vec<_>>();
    let mut java = Command::new(jdk.join("bin/java"));
    clear(&mut java);
    let original = java
        .args(["-Xss8m", "-Xcheck:jni", "-cp"])
        .arg(&classes)
        .arg("DoubleMethodProbe")
        .output()
        .unwrap();
    check();
    assert!(
        original.status.success(),
        "{}",
        String::from_utf8_lossy(&original.stderr)
    );
    assert_eq!(original.stdout, b"double-method-mechanics=0\n");
    assert!(original.stderr.is_empty());
    let mut vm = Jvm::start(classes.to_str().unwrap(), true).unwrap();
    {
        let probe = vm.load_class(&u("DoubleMethodProbe"), true).unwrap();
        let base = vm.load_class(&u("DoubleMethodProbe$Base"), false).unwrap();
        let contract = vm
            .load_class(&u("DoubleMethodProbe$Contract"), false)
            .unwrap();
        let constructor = vm.declared_constructor(&base, &u("(D)V")).unwrap();
        let receiver = constructor.new_object(&[A::Double(-0.0)]).unwrap();
        let stored = vm.declared_method(&base, &u("stored"), &u("()D")).unwrap();
        assert_eq!(stored.return_kind(), ValueKind::Double);
        assert_eq!(
            stored
                .invoke_virtual(Some(&receiver), &[])
                .unwrap()
                .into_double()
                .unwrap()
                .to_bits(),
            (-0.0f64).to_bits()
        );
        let born = constructor
            .begin_birth()
            .unwrap()
            .finish(&[A::Double(1.25)])
            .unwrap();
        assert_eq!(
            stored
                .invoke_virtual(Some(&born), &[])
                .unwrap()
                .into_double()
                .unwrap(),
            1.25
        );
        let identity = vm
            .declared_method(&probe, &u("identity"), &u("(D)D"))
            .unwrap();
        let echo = vm.declared_method(&base, &u("echo"), &u("(D)D")).unwrap();
        let interface = vm
            .declared_method(&contract, &u("echo"), &u("(D)D"))
            .unwrap()
            .prepare_public_interface()
            .unwrap();
        let reset = vm.declared_method(&probe, &u("reset"), &u("()V")).unwrap();
        let calls = vm.declared_method(&probe, &u("calls"), &u("()I")).unwrap();
        for value in [
            0.0f64,
            -0.0,
            1.25,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            reset.invoke_static(&[]).unwrap().into_void().unwrap();
            for result in [
                identity.invoke_static(&[A::Double(value)]),
                echo.invoke_virtual(Some(&receiver), &[A::Double(value)]),
                interface.invoke_interface(Some(&receiver), &[A::Double(value)]),
            ] {
                assert_eq!(
                    result.unwrap().into_double().unwrap().to_bits(),
                    value.to_bits()
                );
            }
            assert_eq!(calls.invoke_static(&[]).unwrap().into_int().unwrap(), 422);
        }
        reset.invoke_static(&[]).unwrap();
        host(identity.invoke_static(&[A::Int(1)]), -112);
        host(
            interface.invoke_interface(Some(&receiver), &[A::Int(1)]),
            -112,
        );
        host(calls.invoke_static(&[A::Double(1.0)]), -111);
        let integer = vm
            .declared_method(&probe, &u("intIdentity"), &u("(I)I"))
            .unwrap();
        host(integer.invoke_static(&[A::Double(1.0)]), -112);
        host(vm.declared_field(&base, &u("stored"), &u("D")), -11);
        assert_eq!(calls.invoke_static(&[]).unwrap().into_int().unwrap(), 0);
        host(JavaValue::Int(1).into_double(), -112);
        let child_class = vm.load_class(&u("DoubleMethodProbe$Child"), false).unwrap();
        let child = vm.new_public_zero(&child_class).unwrap();
        let overridden = vm
            .declared_method(&base, &u("overridden"), &u("(D)D"))
            .unwrap();
        assert_eq!(
            overridden
                .invoke_virtual(Some(&child), &[A::Double(2.5)])
                .unwrap()
                .into_double()
                .unwrap(),
            3.5
        );
        assert_eq!(
            overridden
                .invoke_nonvirtual(Some(&child), &[A::Double(2.5)])
                .unwrap()
                .into_double()
                .unwrap(),
            2.5
        );
        let failure = object(
            vm.declared_method(&probe, &u("failure"), &u("()Ljava/lang/Throwable;"))
                .unwrap()
                .invoke_static(&[])
                .unwrap(),
        );
        let fail = vm
            .declared_method(&contract, &u("fail"), &u("(D)D"))
            .unwrap()
            .prepare_public_interface()
            .unwrap();
        reset.invoke_static(&[]).unwrap();
        let Err(Error::Java(actual)) = fail.invoke_interface(Some(&receiver), &[A::Double(4.0)])
        else {
            panic!("lost actual Throwable");
        };
        assert!(vm.same(Some(&actual), Some(&failure)).unwrap());
        assert_eq!(calls.invoke_static(&[]).unwrap().into_int().unwrap(), 3);
        let virtual_fail = vm.declared_method(&base, &u("fail"), &u("(D)D")).unwrap();
        let Err(Error::Java(direct_error)) =
            virtual_fail.invoke_virtual(Some(&receiver), &[A::Double(0.0)])
        else {
            panic!("lost direct D Throwable");
        };
        assert!(vm.same(Some(&direct_error), Some(&failure)).unwrap());
        let Err(Error::Java(ctor_error)) = constructor.new_object(&[A::Double(f64::NAN)]) else {
            panic!("lost D constructor Throwable");
        };
        assert!(vm.same(Some(&ctor_error), Some(&failure)).unwrap());
        let Err(Error::Java(birth_error)) = constructor
            .begin_birth()
            .unwrap()
            .finish(&[A::Double(f64::NAN)])
        else {
            panic!("lost D birth Throwable");
        };
        assert!(vm.same(Some(&birth_error), Some(&failure)).unwrap());
        let Err(Error::Java(null_error)) = echo.invoke_virtual(None, &[A::Double(1.0)]) else {
            panic!("missing null-receiver NPE");
        };
        assert_eq!(
            vm.class_name(&vm.class_of(&null_error).unwrap()).unwrap(),
            u("java.lang.NullPointerException")
        );
        let exception = vm.load_class(&u("java.lang.Exception"), false).unwrap();
        let error = vm.load_class(&u("java.lang.Error"), false).unwrap();
        let string = vm.load_class(&u("java.lang.String"), false).unwrap();
        assert!(vm.throwable_is_instance(&exception, &actual).unwrap());
        assert!(!vm.throwable_is_instance(&error, &actual).unwrap());
        assert!(!vm.throwable_is_instance(&string, &actual).unwrap());
        let selector = vm
            .load_class(&u("DoubleMethodProbe$UninitializedSelector"), false)
            .unwrap();
        let initialized = vm
            .declared_method(&probe, &u("selectorInitializations"), &u("()I"))
            .unwrap();
        assert!(!vm.throwable_is_instance(&selector, &actual).unwrap());
        assert_eq!(
            initialized.invoke_static(&[]).unwrap().into_int().unwrap(),
            0
        );
        let selected = vm.new_public_zero(&selector).unwrap();
        assert!(vm.throwable_is_instance(&selector, &selected).unwrap());
        assert_eq!(
            initialized.invoke_static(&[]).unwrap().into_int().unwrap(),
            1
        );
        let non_throwable = vm.new_string(&u("not Throwable")).unwrap();
        host(vm.throwable_is_instance(&exception, &non_throwable), -4);
        assert!(vm.same(Some(&actual), Some(&failure)).unwrap());
        // The same checked prepared interface supports a detached worker.
        let worker = interface.clone();
        let target = receiver.clone();
        std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    assert_eq!(
                        worker
                            .invoke_interface(Some(&target), &[A::Double(-0.0)])
                            .unwrap()
                            .into_double()
                            .unwrap()
                            .to_bits(),
                        (-0.0f64).to_bits()
                    )
                })
                .join()
                .unwrap();
        });
    }
    vm.close().unwrap();
    check();
    for (path, bytes) in class_inputs {
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    std::fs::remove_dir_all(scratch).unwrap();
}
