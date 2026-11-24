use java2rust_jvm::{Error, JavaArgument as A, JavaRef, JavaValue, Jvm, Method};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn object<'a>(v: JavaValue<'a>) -> JavaRef<'a> {
    v.into_reference().unwrap().unwrap()
}
fn host<T: std::fmt::Debug>(r: java2rust_jvm::Result<'_, T>, expected: i32) {
    assert!(
        matches!(r, Err(Error::Host(e)) if e.code == expected),
        "expected host {expected}: {r:?}"
    );
}
fn thrown<'a>(
    vm: &'a Jvm,
    r: java2rust_jvm::Result<'a, JavaValue<'a>>,
    expected: &str,
) -> JavaRef<'a> {
    let Err(Error::Java(error)) = r else {
        panic!("expected Java {expected}: {r:?}")
    };
    assert_eq!(
        vm.class_name(&vm.class_of(&error).unwrap()).unwrap(),
        u(expected)
    );
    error
}
fn prepared<'a>(
    vm: &'a Jvm,
    class: &java2rust_jvm::JavaClass<'a>,
    name: &str,
    descriptor: &str,
) -> Method<'a> {
    vm.declared_method(class, &u(name), &u(descriptor))
        .unwrap()
        .prepare_public_interface()
        .unwrap()
}
#[test]
fn public_interface_calls_preserve_initialization_lanes_aliases_and_exceptions() {
    let scratch = std::env::temp_dir().join(format!(
        "java2rust-interface-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let classes = scratch.join("classes");
    std::fs::create_dir_all(&classes).unwrap();
    let jdk = Path::new(env!("JAVA2RUST_JVM_BUILD_JDK"));
    let mut javac = Command::new(jdk.join("bin/javac"));
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        javac.env_remove(key);
    }
    let output = javac
        .args([
            "-J-Xss8m",
            "-g",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
            "",
            "-sourcepath",
            "",
            "-d",
        ])
        .arg(&classes)
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/InterfaceCallProbe.java"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut java = Command::new(jdk.join("bin/java"));
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "CLASSPATH",
    ] {
        java.env_remove(key);
    }
    let original = java
        .args(["-Xss8m", "-Xcheck:jni", "-cp"])
        .arg(&classes)
        .arg("InterfaceCallProbe")
        .output()
        .unwrap();
    assert!(
        original.status.success(),
        "{}",
        String::from_utf8_lossy(&original.stderr)
    );
    assert_eq!(original.stdout, b"interface-mechanics=0\n");
    assert!(original.stderr.is_empty());
    let mut vm = Jvm::start(classes.to_str().unwrap(), true).unwrap();
    {
        // Multiple owners cannot coexist through the public safe runtime API.
        assert!(matches!(Jvm::start("",true),Err(e) if e.code == -100));
        let _thread = vm.attach_thread().unwrap();
        let probe = vm.load_class(&u("InterfaceCallProbe"), true).unwrap();
        let initialized = vm
            .declared_method(&probe, &u("initialized"), &u("()I"))
            .unwrap();
        let check_init = || {
            assert_eq!(
                initialized.invoke_static(&[]).unwrap().into_int().unwrap(),
                0
            )
        };
        let contract = vm
            .load_class(&u("InterfaceCallProbe$Contract"), false)
            .unwrap();
        let original_echo = vm
            .declared_method(
                &contract,
                &u("echo"),
                &u("(Ljava/lang/Object;)Ljava/lang/Object;"),
            )
            .unwrap();
        check_init();
        let echo = original_echo.prepare_public_interface().unwrap();
        check_init();
        let shared_echo = echo.clone();
        let prepared_again = echo.prepare_public_interface().unwrap();
        drop(echo);
        let implementation = vm
            .load_class(&u("InterfaceCallProbe$Implementation"), false)
            .unwrap();
        let receiver = vm
            .declared_constructor(&implementation, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        check_init();
        let object_class = vm.load_class(&u("java.lang.Object"), false).unwrap();
        let token = vm
            .declared_constructor(&object_class, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        host(
            original_echo.invoke_interface(Some(&receiver), &[A::Reference(Some(&token))]),
            -108,
        );
        host(
            shared_echo.invoke_virtual(Some(&receiver), &[A::Reference(Some(&token))]),
            -108,
        );
        host(
            shared_echo.invoke_nonvirtual(Some(&receiver), &[A::Reference(Some(&token))]),
            -108,
        );
        host(
            original_echo.invoke_virtual(Some(&receiver), &[A::Reference(Some(&token))]),
            -108,
        );
        drop(original_echo);
        let result = object(
            shared_echo
                .invoke_interface(Some(&receiver), &[A::Reference(Some(&token))])
                .unwrap(),
        );
        assert!(vm.same(Some(&result), Some(&token)).unwrap());
        assert!(
            prepared_again
                .invoke_interface(Some(&receiver), &[A::Reference(None)])
                .unwrap()
                .into_reference()
                .unwrap()
                .is_none()
        );
        host(
            shared_echo.invoke_interface(Some(&token), &[A::Reference(Some(&token))]),
            -9,
        );
        let text = vm.new_string(&[65, 0xd800, 66]).unwrap();
        let text_method = prepared(
            &vm,
            &contract,
            "text",
            "(Ljava/lang/String;)Ljava/lang/String;",
        );
        let result = object(
            text_method
                .invoke_interface(Some(&receiver), &[A::Reference(Some(&text))])
                .unwrap(),
        );
        assert!(vm.same(Some(&result), Some(&text)).unwrap());
        assert_eq!(vm.string_units(&result).unwrap(), vec![65, 0xd800, 66]);
        host(
            text_method.invoke_interface(Some(&receiver), &[A::Reference(Some(&token))]),
            -8,
        );
        let number = prepared(&vm, &contract, "number", "(I)I");
        for value in [i32::MIN, 0, i32::MAX] {
            assert_eq!(
                number
                    .invoke_interface(Some(&receiver), &[A::Int(value)])
                    .unwrap()
                    .into_int()
                    .unwrap(),
                value
            );
        }
        host(
            number.invoke_interface(Some(&receiver), &[A::Boolean(true)]),
            -112,
        );
        host(number.invoke_interface(Some(&receiver), &[]), -111);
        let yes = prepared(&vm, &contract, "yes", "(Z)Z");
        for value in [true, false] {
            assert_eq!(
                yes.invoke_interface(Some(&receiver), &[A::Boolean(value)])
                    .unwrap()
                    .into_boolean()
                    .unwrap(),
                value
            );
        }
        let unit = prepared(&vm, &contract, "unit", "(C)C");
        for value in [0, 0x8000, 0xd800, 0xffff] {
            assert_eq!(
                unit.invoke_interface(Some(&receiver), &[A::Char(value)])
                    .unwrap()
                    .into_char()
                    .unwrap(),
                value
            );
        }
        let record = prepared(&vm, &contract, "record", "(I)V");
        assert!(matches!(
            record
                .invoke_interface(Some(&receiver), &[A::Int(73)])
                .unwrap(),
            JavaValue::Void
        ));
        assert_eq!(
            vm.declared_method(&probe, &u("recorded"), &u("()I"))
                .unwrap()
                .invoke_static(&[])
                .unwrap()
                .into_int()
                .unwrap(),
            73
        );
        let array = prepared(
            &vm,
            &contract,
            "array",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
        );
        let retained = vm.new_object_array(&object_class, 2, None).unwrap();
        vm.object_array_set(Some(&retained), 0, Some(&token))
            .unwrap();
        vm.object_array_set(Some(&retained), 1, Some(&text))
            .unwrap();
        let result = object(
            array
                .invoke_interface(Some(&receiver), &[A::Reference(Some(&retained))])
                .unwrap(),
        );
        assert!(vm.same(Some(&result), Some(&retained)).unwrap());
        let fail = prepared(&vm, &contract, "fail", "()Ljava/lang/Object;");
        let failure = object(
            vm.declared_method(&probe, &u("failure"), &u("()Ljava/lang/Object;"))
                .unwrap()
                .invoke_static(&[])
                .unwrap(),
        );
        let caught = thrown(
            &vm,
            fail.invoke_interface(Some(&receiver), &[]),
            "java.lang.IllegalStateException",
        );
        assert!(vm.same(Some(&caught), Some(&failure)).unwrap());
        let argument = object(
            vm.declared_method(
                &probe,
                &u("argument"),
                &u("(Ljava/lang/Object;)Ljava/lang/Object;"),
            )
            .unwrap()
            .invoke_static(&[A::Reference(Some(&token))])
            .unwrap(),
        );
        thrown(
            &vm,
            shared_echo.invoke_interface(None, &[A::Reference(Some(&argument))]),
            "java.lang.NullPointerException",
        );
        assert_eq!(
            vm.declared_method(&probe, &u("arguments"), &u("()I"))
                .unwrap()
                .invoke_static(&[])
                .unwrap()
                .into_int()
                .unwrap(),
            1
        );
        let defaults = vm
            .load_class(&u("InterfaceCallProbe$DefaultContract"), false)
            .unwrap();
        assert_eq!(
            prepared(&vm, &defaults, "defaultValue", "()I")
                .invoke_interface(Some(&receiver), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            31
        );
        let empty = object(
            vm.declared_method(&probe, &u("emptyList"), &u("()Ljava/util/List;"))
                .unwrap()
                .invoke_static(&[])
                .unwrap(),
        );
        let list = vm.load_class(&u("java.util.List"), false).unwrap();
        assert_eq!(
            prepared(&vm, &list, "size", "()I")
                .invoke_interface(Some(&empty), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            0
        );
        let private = vm
            .load_class(&u("InterfaceCallProbe$PrivateMethods"), false)
            .unwrap();
        host(
            vm.declared_method(&private, &u("secret"), &u("()I"))
                .unwrap()
                .prepare_public_interface(),
            -108,
        );
        host(
            vm.declared_method(&private, &u("staticValue"), &u("()I"))
                .unwrap()
                .prepare_public_interface(),
            -108,
        );
        let hidden = vm
            .load_class(&u("InterfaceCallProbe$Hidden"), false)
            .unwrap();
        host(
            vm.declared_method(&hidden, &u("number"), &u("(I)I"))
                .unwrap()
                .prepare_public_interface(),
            -108,
        );
        host(
            vm.declared_method(&object_class, &u("toString"), &u("()Ljava/lang/String;"))
                .unwrap()
                .prepare_public_interface(),
            -108,
        );
        // Public modifiers alone do not grant access through a module boundary.
        let unexported = vm.load_class(&u("sun.nio.ch.SelChImpl"), false).unwrap();
        let unexported_method = vm
            .declared_method(&unexported, &u("getFDVal"), &u("()I"))
            .unwrap();
        let Err(Error::Java(access)) = unexported_method.prepare_public_interface() else {
            panic!("publicLookup must reject an unexported interface");
        };
        assert_eq!(
            vm.class_name(&vm.class_of(&access).unwrap()).unwrap(),
            u("java.lang.IllegalAccessException")
        );
        // Identical binary names from another loader are not receiver authority.
        let loader = vm.new_definition_loader().unwrap();
        let foreign_contract = vm
            .define_class(
                &loader,
                &std::fs::read(classes.join("InterfaceCallProbe$Contract.class")).unwrap(),
            )
            .unwrap();
        let foreign_impl = vm
            .define_class(
                &loader,
                &std::fs::read(classes.join("InterfaceCallProbe$Implementation.class")).unwrap(),
            )
            .unwrap();
        let foreign_receiver = vm
            .declared_constructor(foreign_impl.class(), &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        assert_eq!(
            vm.class_name(foreign_contract.class()).unwrap(),
            vm.class_name(&contract).unwrap()
        );
        host(
            shared_echo.invoke_interface(Some(&foreign_receiver), &[A::Reference(Some(&token))]),
            -9,
        );
        // Shared handles can invoke and be destroyed from a detached worker.
        let worker_number = number.clone();
        let worker_receiver = receiver.clone();
        std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    assert_eq!(
                        worker_number
                            .invoke_interface(Some(&worker_receiver), &[A::Int(89)])
                            .unwrap()
                            .into_int()
                            .unwrap(),
                        89
                    );
                })
                .join()
                .unwrap();
        });
        check_init();
    }
    vm.close().unwrap();
    std::fs::remove_dir_all(scratch).unwrap();
}
