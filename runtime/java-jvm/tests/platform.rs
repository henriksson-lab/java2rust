use java2rust_jvm::{
    CallbackFrame, CallbackHandler, Constructor, Error, JavaArgument as A, JavaRef, JavaValue, Jvm,
    Method,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
fn u(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}
fn host<T: std::fmt::Debug>(result: java2rust_jvm::Result<'_, T>, code: i32) {
    assert!(
        matches!(result,Err(Error::Host(error))if error.code==code),
        "expected host{code}"
    );
}
fn thrown<'a, T: std::fmt::Debug>(
    vm: &'a Jvm,
    result: java2rust_jvm::Result<'a, T>,
    name: &str,
) -> JavaRef<'a> {
    let Err(Error::Java(error)) = result else {
        panic!("expected {name}: {result:?}")
    };
    assert_eq!(
        vm.class_name(&vm.class_of(&error).unwrap()).unwrap(),
        u(name)
    );
    error
}
fn object<'a>(value: JavaValue<'a>) -> JavaRef<'a> {
    value.into_reference().unwrap().unwrap()
}
#[test]
fn actual_platform_members_arrays_static_storage_and_ordered_birth() {
    let root = std::env::temp_dir().join(format!(
        "java2rust-jvm-platform-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let classes = root.join("classes");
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
    javac.arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/PlatformCallback.java"));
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
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/PlatformProbe.java"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let oracle = Command::new(jdk.join("bin/java"))
        .args(["-Xss8m", "-Xcheck:jni", "-cp"])
        .arg(&classes)
        .arg("PlatformProbe")
        .output()
        .unwrap();
    assert!(oracle.status.success());
    let mut vm = Jvm::start(classes.to_str().unwrap(), true).unwrap();
    {
        let probe = vm.load_class(&u("PlatformProbe"), true).unwrap();
        let reset = vm.declared_method(&probe, &u("reset"), &u("()V")).unwrap();
        let trace = vm
            .declared_method(&probe, &u("trace"), &u("()Ljava/lang/String;"))
            .unwrap();
        let events = || {
            let text = object(trace.invoke_static(&[]).unwrap());
            vm.string_units(&text).unwrap()
        };
        let oi = vm
            .declared_method(&probe, &u("overload"), &u("(I)I"))
            .unwrap();
        let oc = vm
            .declared_method(&probe, &u("overload"), &u("(C)I"))
            .unwrap();
        assert_eq!(
            oi.invoke_static(&[A::Int(3)]).unwrap().into_int().unwrap(),
            103
        );
        assert_eq!(
            oc.invoke_static(&[A::Char(3)]).unwrap().into_int().unwrap(),
            203
        );
        host(oi.invoke_static(&[A::Char(3)]), -112);
        host(oi.invoke_static(&[]), -111);
        host(oi.invoke_virtual(None, &[A::Int(3)]), -109);
        host(vm.declared_method(&probe, &u("overload"), &u("(I)Z")), -110);
        host(vm.declared_method(&probe, &u("missing"), &u("()I")), -110);
        let child = vm.load_class(&u("PlatformProbe$Child"), false).unwrap();
        let base = vm.load_class(&u("PlatformProbe$Base"), false).unwrap();
        let child_object = vm
            .declared_constructor(&child, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        let answer = vm.declared_method(&base, &u("answer"), &u("()I")).unwrap();
        assert_eq!(
            answer
                .invoke_virtual(Some(&child_object), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            22
        );
        assert_eq!(
            answer
                .invoke_nonvirtual(Some(&child_object), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            11
        );
        thrown(
            &vm,
            answer.invoke_virtual(None, &[]),
            "java.lang.NullPointerException",
        );
        let string = vm.load_class(&u("java.lang.String"), false).unwrap();
        let text = vm.new_string(&[65, 0xd800, 66]).unwrap();
        host(answer.invoke_virtual(Some(&text), &[]), -9);
        for descriptor in ["()Ljava/lang/Object;", "()Ljava/lang/String;"] {
            let method = vm
                .declared_method(&child, &u("covariant"), &u(descriptor))
                .unwrap();
            assert_eq!(
                vm.string_units(&object(
                    method.invoke_virtual(Some(&child_object), &[]).unwrap()
                ))
                .unwrap(),
                u("child")
            );
        }
        host(
            vm.declared_method(&child, &u("covariant"), &u("()Ljava/lang/CharSequence;")),
            -110,
        );
        let char_method = vm.declared_method(&child, &u("unit"), &u("(C)C")).unwrap();
        assert_eq!(
            char_method
                .invoke_virtual(Some(&child_object), &[A::Char(0xd800)])
                .unwrap()
                .into_char()
                .unwrap(),
            0xd800
        );
        let bool_method = vm.declared_method(&child, &u("flag"), &u("(Z)Z")).unwrap();
        assert!(
            !bool_method
                .invoke_virtual(Some(&child_object), &[A::Boolean(true)])
                .unwrap()
                .into_boolean()
                .unwrap()
        );
        let probe_object = vm
            .declared_constructor(&probe, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        let failure = vm
            .declared_field(&probe, &u("original"), &u("Ljava/lang/Throwable;"))
            .unwrap()
            .get_reference(Some(&probe_object))
            .unwrap()
            .unwrap();
        let fail = vm
            .declared_method(&child, &u("fail"), &u("(Ljava/lang/Throwable;)V"))
            .unwrap();
        let actual = thrown(
            &vm,
            fail.invoke_virtual(Some(&child_object), &[A::Reference(Some(&failure))]),
            "java.lang.IllegalStateException",
        );
        assert!(vm.same(Some(&actual), Some(&failure)).unwrap());
        host(
            fail.invoke_virtual(Some(&child_object), &[A::Reference(Some(&text))]),
            -8,
        );
        let identity = vm
            .declared_method(
                &probe,
                &u("identity"),
                &u("(Ljava/lang/Object;)Ljava/lang/Object;"),
            )
            .unwrap();
        assert!(
            identity
                .invoke_static(&[A::Reference(None)])
                .unwrap()
                .into_reference()
                .unwrap()
                .is_none()
        );
        let alias = object(
            identity
                .invoke_static(&[A::Reference(Some(&text))])
                .unwrap(),
        );
        assert!(vm.same(Some(&alias), Some(&text)).unwrap());
        let system = vm.load_class(&u("java.lang.System"), false).unwrap();
        host(
            vm.declared_method(&system, &u("currentTimeMillis"), &u("()J")),
            -107,
        );
        let character = vm.load_class(&u("java.lang.Character"), false).unwrap();
        let identifier = vm
            .declared_method(&character, &u("isJavaIdentifierPart"), &u("(C)Z"))
            .unwrap();
        let mut actual = String::new();
        for value in [65, 45, 63, 0x301, 0xd800, 0] {
            actual.push(
                if identifier
                    .invoke_static(&[A::Char(value)])
                    .unwrap()
                    .into_boolean()
                    .unwrap()
                {
                    '1'
                } else {
                    '0'
                },
            );
        }
        assert_eq!(
            actual.as_bytes(),
            oracle.stdout.strip_suffix(b"\n").unwrap()
        );
        let length = vm
            .declared_method(&string, &u("length"), &u("()I"))
            .unwrap();
        assert_eq!(
            length
                .invoke_virtual(Some(&text), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            3
        );
        let empty = vm
            .declared_method(&string, &u("isEmpty"), &u("()Z"))
            .unwrap();
        assert!(
            !empty
                .invoke_virtual(Some(&text), &[])
                .unwrap()
                .into_boolean()
                .unwrap()
        );
        let chars = object(
            vm.declared_method(&string, &u("toCharArray"), &u("()[C"))
                .unwrap()
                .invoke_virtual(Some(&text), &[])
                .unwrap(),
        );
        assert_eq!(vm.array_length(Some(&chars)).unwrap(), 3);
        assert_eq!(vm.char_array_get(Some(&chars), 1).unwrap(), 0xd800);
        vm.char_array_set(Some(&chars), 1, 0xdfff).unwrap();
        assert_eq!(vm.char_array_get(Some(&chars), 1).unwrap(), 0xdfff);
        assert_eq!(vm.string_units(&text).unwrap(), [65, 0xd800, 66]);
        thrown(
            &vm,
            vm.char_array_get(None, 0),
            "java.lang.NullPointerException",
        );
        thrown(
            &vm,
            vm.char_array_get(Some(&chars), -1),
            "java.lang.ArrayIndexOutOfBoundsException",
        );
        thrown(
            &vm,
            vm.new_char_array(-1),
            "java.lang.NegativeArraySizeException",
        );
        host(vm.char_array_get(Some(&text), 0), -4);
        let fresh = vm.new_char_array(2).unwrap();
        assert_eq!(vm.char_array_get(Some(&fresh), 0).unwrap(), 0);
        vm.char_array_set(Some(&fresh), 0, 0xd800).unwrap();
        let intern = vm
            .declared_method(&string, &u("intern"), &u("()Ljava/lang/String;"))
            .unwrap();
        let a = object(intern.invoke_virtual(Some(&text), &[]).unwrap());
        let b = object(
            intern
                .invoke_virtual(Some(&vm.new_string(&[65, 0xd800, 66]).unwrap()), &[])
                .unwrap(),
        );
        assert!(vm.same(Some(&a), Some(&b)).unwrap());
        let object_class = vm.load_class(&u("java.lang.Object"), false).unwrap();
        let slots = vm.new_object_array(&object_class, 2, None).unwrap();
        vm.object_array_set(Some(&slots), 0, Some(&text)).unwrap();
        let boxed = object(
            vm.declared_method(&character, &u("valueOf"), &u("(C)Ljava/lang/Character;"))
                .unwrap()
                .invoke_static(&[A::Char(0xd800)])
                .unwrap(),
        );
        vm.object_array_set(Some(&slots), 1, Some(&boxed)).unwrap();
        let array_alias = vm.object_array_get(Some(&slots), 0).unwrap().unwrap();
        assert!(vm.same(Some(&array_alias), Some(&text)).unwrap());
        let format = vm
            .declared_method(
                &string,
                &u("format"),
                &u("(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;"),
            )
            .unwrap();
        let format_text = vm.new_string(&u("%s:%s")).unwrap();
        let formatted = object(
            format
                .invoke_static(&[A::Reference(Some(&format_text)), A::Reference(Some(&slots))])
                .unwrap(),
        );
        assert_eq!(
            vm.string_units(&formatted).unwrap(),
            [65, 0xd800, 66, 58, 0xd800]
        );
        let strings = vm.new_object_array(&string, 1, Some(&text)).unwrap();
        thrown(
            &vm,
            vm.object_array_set(Some(&strings), 0, Some(&child_object)),
            "java.lang.ArrayStoreException",
        );
        thrown(
            &vm,
            vm.object_array_get(Some(&strings), 1),
            "java.lang.ArrayIndexOutOfBoundsException",
        );
        thrown(
            &vm,
            vm.new_object_array(&string, -1, None),
            "java.lang.NegativeArraySizeException",
        );
        host(vm.object_array_get(Some(&chars), 0), -4);
        let iae = vm
            .load_class(&u("java.lang.IllegalArgumentException"), false)
            .unwrap();
        let exception = vm
            .declared_constructor(&iae, &u("(Ljava/lang/String;)V"))
            .unwrap()
            .new_object(&[A::Reference(Some(&formatted))])
            .unwrap();
        let message = vm.throwable_message(&exception).unwrap().unwrap();
        assert!(vm.same(Some(&message), Some(&formatted)).unwrap());
        let list = vm.load_class(&u("java.util.ArrayList"), false).unwrap();
        let actual_list = vm
            .declared_constructor(&list, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        assert_eq!(
            vm.declared_method(&list, &u("size"), &u("()I"))
                .unwrap()
                .invoke_virtual(Some(&actual_list), &[])
                .unwrap()
                .into_int()
                .unwrap(),
            0
        );
        reset.invoke_static(&[]).unwrap().into_void().unwrap();
        let unready = vm.load_class(&u("PlatformProbe$Unready"), false).unwrap();
        let implementor = vm
            .load_class(&u("PlatformProbe$Implementor"), false)
            .unwrap();
        let implementation = vm
            .declared_constructor(&implementor, &u("()V"))
            .unwrap()
            .new_object(&[])
            .unwrap();
        let interface = vm
            .declared_method(&unready, &u("operation"), &u("()I"))
            .unwrap();
        assert_eq!(events(), u(""));
        host(interface.invoke_virtual(Some(&implementation), &[]), -108);
        assert_eq!(events(), u(""));
        assert_eq!(
            vm.declared_method(&probe, &u("ordinaryInterface"), &u("(Ljava/lang/Object;)I"))
                .unwrap()
                .invoke_static(&[A::Reference(Some(&implementation))])
                .unwrap()
                .into_int()
                .unwrap(),
            7
        );
        assert_eq!(events(), u("B"));
        reset.invoke_static(&[]).unwrap().into_void().unwrap();
        let static_owner = vm
            .load_class(&u("PlatformProbe$StaticOnly"), false)
            .unwrap();
        let additional = vm
            .declared_field(&static_owner, &u("ADDITIONAL"), &u("[C"))
            .unwrap();
        assert_eq!(events(), u(""));
        let static_array = object(additional.get_static().unwrap());
        assert_eq!(events(), u("M"));
        vm.char_array_set(Some(&static_array), 0, 33).unwrap();
        let matches = vm
            .declared_method(&static_owner, &u("matches"), &u("(C)Z"))
            .unwrap();
        assert!(
            matches
                .invoke_static(&[A::Char(33)])
                .unwrap()
                .into_boolean()
                .unwrap()
        );
        host(additional.set_static(A::Reference(Some(&fresh))), -7);
        vm.declared_method(&static_owner, &u("mutate"), &u("()V"))
            .unwrap()
            .invoke_static(&[])
            .unwrap()
            .into_void()
            .unwrap();
        assert_eq!(vm.char_array_get(Some(&static_array), 1).unwrap(), 45);
        let mutable = vm.declared_field(&probe, &u("mutable"), &u("I")).unwrap();
        mutable.set_static(A::Int(i32::MIN)).unwrap();
        assert_eq!(mutable.get_static().unwrap().into_int().unwrap(), i32::MIN);
        assert_eq!(
            vm.declared_method(&probe, &u("mutable"), &u("()I"))
                .unwrap()
                .invoke_static(&[])
                .unwrap()
                .into_int()
                .unwrap(),
            i32::MIN
        );
        reset.invoke_static(&[]).unwrap().into_void().unwrap();
        let birth_owner = vm.load_class(&u("PlatformProbe$Birth"), false).unwrap();
        let ctor = vm
            .declared_constructor(&birth_owner, &u("(Ljava/lang/String;Z)V"))
            .unwrap();
        assert_eq!(events(), u(""));
        let token = ctor.begin_birth().unwrap();
        assert_eq!(events(), u("I"));
        let argument = object(
            vm.declared_method(&probe, &u("argument"), &u("()Ljava/lang/String;"))
                .unwrap()
                .invoke_static(&[])
                .unwrap(),
        );
        assert_eq!(events(), u("IA"));
        let value = token
            .finish(&[A::Reference(Some(&argument)), A::Boolean(false)])
            .unwrap();
        assert_eq!(events(), u("IASV0FCZ"));
        vm.declared_method(&probe, &u("verifyBirth"), &u("(Ljava/lang/Object;)V"))
            .unwrap()
            .invoke_static(&[A::Reference(Some(&value))])
            .unwrap()
            .into_void()
            .unwrap();
        let name = vm
            .declared_field(&birth_owner, &u("name"), &u("Ljava/lang/String;"))
            .unwrap();
        assert!(name.is_final());
        assert!(
            vm.same(
                name.get_reference(Some(&value)).unwrap().as_ref(),
                Some(&argument)
            )
            .unwrap()
        );
        let original = object(
            vm.declared_method(&probe, &u("failure"), &u("()Ljava/lang/Throwable;"))
                .unwrap()
                .invoke_static(&[])
                .unwrap(),
        );
        let failure = thrown(
            &vm,
            ctor.begin_birth()
                .unwrap()
                .finish(&[A::Reference(Some(&argument)), A::Boolean(true)]),
            "java.lang.AssertionError",
        );
        assert!(vm.same(Some(&original), Some(&failure)).unwrap());
        let failure = thrown(
            &vm,
            ctor.new_object(&[A::Reference(Some(&argument)), A::Boolean(true)]),
            "java.lang.AssertionError",
        );
        assert!(vm.same(Some(&original), Some(&failure)).unwrap());
        reset.invoke_static(&[]).unwrap().into_void().unwrap();
        let bad_static = vm
            .load_class(&u("PlatformProbe$StaticFail"), false)
            .unwrap();
        let bad_static_field = vm
            .declared_field(&bad_static, &u("value"), &u("I"))
            .unwrap();
        assert_eq!(events(), u(""));
        let actual = thrown(
            &vm,
            bad_static_field.get_static(),
            "java.lang.AssertionError",
        );
        assert!(vm.same(Some(&actual), Some(&original)).unwrap());
        assert_eq!(events(), u("E"));
        thrown(
            &vm,
            bad_static_field.get_static(),
            "java.lang.NoClassDefFoundError",
        );
        // Captured longer-lived member handles accept shorter callback-frame
        // inputs; real constructor outputs retain aliases through JNI reentry.
        let callback = vm
            .define_class(
                &vm.new_definition_loader().unwrap(),
                &std::fs::read(classes.join("PlatformCallback.class")).unwrap(),
            )
            .unwrap();
        let callback_receiver = vm.new_public_zero(callback.class()).unwrap();
        let callback_ctor = vm
            .declared_constructor(&iae, &u("(Ljava/lang/String;)V"))
            .unwrap();
        struct Handler<'a, 'vm> {
            length: &'a Method<'vm>,
            ctor: &'a Constructor<'vm>,
        }
        impl CallbackHandler for Handler<'_, '_> {
            fn invoke<'call>(
                &'call self,
                frame: CallbackFrame<'call>,
            ) -> java2rust_jvm::Result<'call, Option<JavaRef<'call>>> {
                let text = frame.slots.as_ref().unwrap()[0].as_ref().unwrap();
                assert_eq!(self.length.invoke_virtual(Some(text), &[])?.into_int()?, 3);
                let exception = self.ctor.new_object(&[A::Reference(Some(text))])?;
                let message = frame.vm.throwable_message(&exception)?;
                assert!(frame.vm.same(message.as_ref(), Some(text))?);
                Ok(message)
            }
        }
        let handler = Handler {
            length: &length,
            ctor: &callback_ctor,
        };
        vm.with_callbacks(&callback, &handler, |_| {
            vm.call_public_void_zero(&callback_receiver, &u("drive"))
                .unwrap();
        })
        .unwrap();
        println!(
            "JNI_PLATFORM_EVIDENCE exact_descriptors=true overloads=true guarded_arguments=true dispatch=true actual_throwable=true utf16=true jdk_calls=true actual_arrays=true mutable_static_array=true interface_refused_no_init=true opaque_birth_order=true final_alias=true direct_ctor_error_identity=true static_init_error_identity=true callback_frame_reborrow=true"
        );
    }
    vm.close().unwrap();
}
