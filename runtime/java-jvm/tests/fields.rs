use java2rust_jvm::{Error, FieldKind, JavaRef, Jvm};
use std::{
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
fn host<T: std::fmt::Debug>(result: java2rust_jvm::Result<'_, T>, code: i32) {
    match result {
        Err(Error::Host(error)) => assert_eq!(error.code, code),
        other => panic!("expected host refusal {code}, got {other:?}"),
    }
}
fn thrown<'vm, T: std::fmt::Debug>(
    vm: &'vm Jvm,
    result: java2rust_jvm::Result<'vm, T>,
    class: &str,
) -> JavaRef<'vm> {
    let Err(Error::Java(throwable)) = result else {
        panic!("expected original Java {class}: {result:?}")
    };
    assert_eq!(
        vm.class_name(&vm.class_of(&throwable).unwrap()).unwrap(),
        units(class)
    );
    throwable
}

// One process owns one JVM. Keep the cases in one test rather than creating a
// new JVM for each assertion or relying on libtest scheduling.
#[test]
fn actual_jvm_fields_references_and_scoped_threads() {
    let jdk = PathBuf::from(env!("JAVA2RUST_JVM_BUILD_JDK"));
    let root = std::env::temp_dir().join(format!(
        "java2rust-jvm-fields-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let classes = root.join("classes");
    std::fs::create_dir_all(&classes).unwrap();
    let mut javac = Command::new(jdk.join("bin/javac"));
    for name in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        javac.env_remove(name);
    }
    let status = javac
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
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/FieldProbe.java"))
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java/DefinitionProbe.java"))
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(status.success());
    let mut vm = Jvm::start(classes.to_str().unwrap(), true).unwrap();
    {
        let class = vm.load_class(&units("FieldProbe"), true).unwrap();
        let bytes = std::fs::read(classes.join("DefinitionProbe.class")).unwrap();
        let first_loader = vm.new_definition_loader().unwrap();
        let second_loader = vm.new_definition_loader().unwrap();
        let first_definition = vm.define_class(&first_loader, &bytes).unwrap();
        let second_definition = vm.define_class(&second_loader, &bytes).unwrap();
        assert_eq!(first_definition.bytes(), bytes);
        assert!(
            vm.same(
                Some(first_definition.loader().as_reference()),
                Some(first_loader.as_reference())
            )
            .unwrap()
        );
        assert!(
            !vm.same(
                Some(first_definition.class().as_reference()),
                Some(second_definition.class().as_reference())
            )
            .unwrap()
        );
        let first_defined_object = vm.new_public_zero(first_definition.class()).unwrap();
        let second_defined_object = vm.new_public_zero(second_definition.class()).unwrap();
        vm.check_receiver(first_definition.class(), Some(&first_defined_object))
            .unwrap();
        host(
            vm.check_receiver(first_definition.class(), Some(&second_defined_object)),
            -9,
        );
        thrown(
            &vm,
            vm.check_receiver(first_definition.class(), None),
            "java.lang.NullPointerException",
        );
        let first_value = vm
            .declared_field(first_definition.class(), &units("value"), &units("I"))
            .unwrap();
        first_value
            .set_int(Some(&first_defined_object), 41)
            .unwrap();
        assert_eq!(
            first_value.get_int(Some(&first_defined_object)).unwrap(),
            41
        );
        host(first_value.get_int(Some(&second_defined_object)), -9);
        thrown(
            &vm,
            vm.define_class(&first_loader, &bytes),
            "java.lang.LinkageError",
        );
        thrown(
            &vm,
            vm.define_class(&second_loader, &[]),
            "java.lang.ClassFormatError",
        );
        println!(
            "JNI_DEFINITION_EVIDENCE submitted_bytes=true distinct_loaders=true duplicate_error=true malformed_error=true receiver_check=true"
        );
        let parent = vm.load_class(&units("FieldParent"), false).unwrap();
        let first = vm.new_public_zero(&class).unwrap();
        let second = vm.new_public_zero(&class).unwrap();
        assert!(!vm.same(Some(&first), Some(&second)).unwrap());
        let copied = first.clone();
        let duplicate = first.try_duplicate_global().unwrap();
        assert!(vm.same(Some(&first), Some(&copied)).unwrap());
        assert!(vm.same(Some(&first), Some(&duplicate)).unwrap());

        let count = vm
            .declared_field(&class, &units("argCount"), &units("I"))
            .unwrap();
        let base_count = vm
            .declared_field(&parent, &units("argCount"), &units("I"))
            .unwrap();
        let parent_only = vm
            .declared_field(&parent, &units("parentOnly"), &units("I"))
            .unwrap();
        assert_eq!(count.kind(), FieldKind::Int);
        assert!(
            vm.same(
                Some(count.declaring_class().as_reference()),
                Some(class.as_reference())
            )
            .unwrap()
        );
        assert!(
            vm.same(
                Some(base_count.declaring_class().as_reference()),
                Some(parent.as_reference())
            )
            .unwrap()
        );
        assert_eq!(count.get_int(Some(&first)).unwrap(), -1);
        assert_eq!(base_count.get_int(Some(&first)).unwrap(), 101);
        assert_eq!(parent_only.get_int(Some(&first)).unwrap(), 313);
        let thread = vm
            .declared_field(&class, &units("thread"), &units("Ljava/lang/Thread;"))
            .unwrap();
        thrown(
            &vm,
            vm.declared_field(&class, &units("parentOnly"), &units("I")),
            "java.lang.NoSuchFieldException",
        );
        host(
            vm.declared_field(&class, &units("argCount"), &units("J")),
            -5,
        );

        let flag = vm
            .declared_field(&class, &units("optionalArg"), &units("Z"))
            .unwrap();
        let separator = vm
            .declared_field(&class, &units("valueSeparator"), &units("C"))
            .unwrap();
        assert!(!flag.get_boolean(Some(&first)).unwrap());
        assert_eq!(separator.get_char(Some(&first)).unwrap(), 0xd800);
        count.set_int(Some(&first), i32::MIN).unwrap();
        base_count.set_int(Some(&first), i32::MAX).unwrap();
        flag.set_boolean(Some(&first), true).unwrap();
        separator.set_char(Some(&first), 0xdfff).unwrap();
        assert_eq!(count.get_int(Some(&copied)).unwrap(), i32::MIN);
        assert_eq!(base_count.get_int(Some(&first)).unwrap(), i32::MAX);
        assert_eq!(count.get_int(Some(&second)).unwrap(), -1);
        assert!(flag.get_boolean(Some(&first)).unwrap());
        assert_eq!(separator.get_char(Some(&first)).unwrap(), 0xdfff);
        host(flag.get_int(Some(&first)), -10);

        let description = vm
            .declared_field(&class, &units("description"), &units("Ljava/lang/String;"))
            .unwrap();
        let base_description = vm
            .declared_field(&parent, &units("description"), &units("Ljava/lang/String;"))
            .unwrap();
        let alias = vm
            .declared_field(&class, &units("alias"), &units("Ljava/lang/String;"))
            .unwrap();
        let option = vm
            .declared_field(&class, &units("option"), &units("Ljava/lang/String;"))
            .unwrap();
        let retained = option.get_reference(Some(&first)).unwrap().unwrap();
        let initial = description.get_reference(Some(&first)).unwrap().unwrap();
        assert!(option.is_final());
        assert_eq!(vm.string_units(&initial).unwrap(), [65, 0xd800, 66]);
        assert!(vm.same(Some(&retained), Some(&initial)).unwrap());
        assert!(
            vm.same(
                Some(&retained),
                alias.get_reference(Some(&first)).unwrap().as_ref()
            )
            .unwrap()
        );
        let parent_text = base_description
            .get_reference(Some(&first))
            .unwrap()
            .unwrap();
        assert_eq!(vm.string_units(&parent_text).unwrap(), [80, 0xdfff, 81]);
        assert!(!vm.same(Some(&parent_text), Some(&initial)).unwrap());
        let replacement = vm.new_string(&[0xd800, 0, 0xdfff]).unwrap();
        description
            .set_reference(Some(&first), Some(&replacement))
            .unwrap();
        assert!(
            vm.same(
                Some(&replacement),
                description
                    .get_reference(Some(&duplicate))
                    .unwrap()
                    .as_ref()
            )
            .unwrap()
        );
        assert!(
            vm.same(
                Some(&retained),
                option.get_reference(Some(&first)).unwrap().as_ref()
            )
            .unwrap()
        );
        host(option.set_reference(Some(&first), Some(&replacement)), -7);
        assert!(
            vm.same(
                Some(&retained),
                option.get_reference(Some(&first)).unwrap().as_ref()
            )
            .unwrap()
        );
        description.set_reference(Some(&first), None).unwrap();
        assert!(description.get_reference(Some(&first)).unwrap().is_none());
        description
            .set_reference(Some(&first), Some(&retained))
            .unwrap();

        let plain = vm
            .declared_field(&class, &units("plain"), &units("Ljava/lang/Object;"))
            .unwrap()
            .get_reference(Some(&first))
            .unwrap()
            .unwrap();
        host(vm.string_units(&plain), -4);
        host(vm.throwable_message(&plain), -4);
        for (name, descriptor) in [
            ("description", "Ljava/lang/String;"),
            ("type", "Ljava/lang/Class;"),
            ("values", "Ljava/util/List;"),
            ("converter", "LFieldProbe$Converter;"),
        ] {
            let field = vm
                .declared_field(&class, &units(name), &units(descriptor))
                .unwrap();
            let before = field.get_reference(Some(&first)).unwrap().unwrap();
            host(field.set_reference(Some(&first), Some(&plain)), -8);
            assert!(
                vm.same(
                    Some(&before),
                    field.get_reference(Some(&first)).unwrap().as_ref()
                )
                .unwrap()
            );
            field.set_reference(Some(&first), None).unwrap();
            assert!(field.get_reference(Some(&first)).unwrap().is_none());
            field.set_reference(Some(&first), Some(&before)).unwrap();
        }
        host(count.get_int(Some(&replacement)), -9);
        let npe = thrown(&vm, count.get_int(None), "java.lang.NullPointerException");
        assert!(
            vm.same(Some(&npe), Some(&npe.try_duplicate_global().unwrap()))
                .unwrap()
        );
        let _original_message = vm.throwable_message(&npe).unwrap();
        thrown(
            &vm,
            description.set_reference(None, Some(&retained)),
            "java.lang.NullPointerException",
        );
        assert_eq!(
            count.get_int(Some(&first)).unwrap(),
            i32::MIN,
            "pending exception must have been cleared"
        );
        let system = vm.load_class(&units("java.lang.System"), false).unwrap();
        let out = vm
            .declared_field(&system, &units("out"), &units("Ljava/io/PrintStream;"))
            .unwrap();
        assert!(out.is_static());
        host(out.get_reference(Some(&first)), -6);

        // Metadata lookup must not initialize the field's owner. This catches
        // acquiring a JNI field ID during metadata lookup rather than access.
        let metadata = vm
            .load_class(&units("FieldProbe$MetadataOnly"), false)
            .unwrap();
        // Class.forName's array lookup spelling uses a dotted component
        // binary name. Resolving the array Class must not initialize it.
        let metadata_array_name = "[LFieldProbe$MetadataOnly;";
        let metadata_array = vm.load_class(&units(metadata_array_name), false).unwrap();
        let metadata_matrix_name = "[[LFieldProbe$MetadataOnly;";
        let metadata_matrix = vm.load_class(&units(metadata_matrix_name), false).unwrap();
        assert_eq!(
            vm.class_name(&metadata_array).unwrap(),
            units(metadata_array_name)
        );
        assert_eq!(
            vm.class_name(&metadata_matrix).unwrap(),
            units(metadata_matrix_name)
        );
        let repeated_array = vm.load_class(&units(metadata_array_name), false).unwrap();
        assert!(vm
            .same(
                Some(metadata_array.as_reference()),
                Some(repeated_array.as_reference())
            )
            .unwrap());
        let class_class = vm.load_class(&units("java.lang.Class"), false).unwrap();
        let component = vm
            .declared_method(
                &class_class,
                &units("getComponentType"),
                &units("()Ljava/lang/Class;"),
            )
            .unwrap();
        let array_component = component
            .invoke_virtual(Some(metadata_array.as_reference()), &[])
            .unwrap()
            .into_reference()
            .unwrap()
            .unwrap();
        let matrix_component = component
            .invoke_virtual(Some(metadata_matrix.as_reference()), &[])
            .unwrap()
            .into_reference()
            .unwrap()
            .unwrap();
        assert!(vm
            .same(Some(&array_component), Some(metadata.as_reference()))
            .unwrap());
        assert!(vm
            .same(Some(&matrix_component), Some(metadata_array.as_reference()))
            .unwrap());
        vm.call_public_void_zero(&first, &units("assertMetadataUninitialized"))
            .unwrap();
        let metadata_field = vm
            .declared_field(&metadata, &units("count"), &units("I"))
            .unwrap();
        thrown(
            &vm,
            metadata_field.get_int(None),
            "java.lang.NullPointerException",
        );
        host(metadata_field.get_int(Some(&first)), -9);
        if let Err(error) = vm.call_public_void_zero(&first, &units("assertMetadataUninitialized"))
        {
            if let Error::Java(throwable) = &error {
                eprintln!(
                    "METADATA_FAILURE class={:?} message={:?}",
                    vm.class_name(&vm.class_of(throwable).unwrap()).unwrap(),
                    vm.throwable_message(throwable)
                        .unwrap()
                        .map(|text| vm.string_units(&text).unwrap())
                );
            }
            panic!("metadata initialization boundary: {error:?}");
        }
        let _initialized = vm.new_public_zero(&metadata).unwrap();
        vm.call_public_void_zero(&first, &units("assertMetadataInitialized"))
            .unwrap();

        vm.call_public_void_zero(&first, &units("mutateFromJava"))
            .unwrap();
        assert_eq!(count.get_int(Some(&first)).unwrap(), 37);
        assert_eq!(base_count.get_int(Some(&first)).unwrap(), 73);
        assert!(flag.get_boolean(Some(&first)).unwrap());
        assert_eq!(separator.get_char(Some(&first)).unwrap(), 0xdfff);
        let mutated = description.get_reference(Some(&first)).unwrap().unwrap();
        assert_eq!(vm.string_units(&mutated).unwrap(), [88, 0xdfff, 89]);
        assert!(
            vm.same(
                Some(&mutated),
                alias.get_reference(Some(&first)).unwrap().as_ref()
            )
            .unwrap()
        );
        assert!(
            vm.same(
                Some(&retained),
                option.get_reference(Some(&first)).unwrap().as_ref()
            )
            .unwrap()
        );
        assert_eq!(
            vm.string_units(
                &base_description
                    .get_reference(Some(&first))
                    .unwrap()
                    .unwrap()
            )
            .unwrap(),
            [82, 0xd800, 83]
        );

        let survivor = {
            let temporary = vm.new_public_zero(&class).unwrap();
            let temporary_field = vm
                .declared_field(&class, &units("description"), &units("Ljava/lang/String;"))
                .unwrap();
            temporary_field
                .get_reference(Some(&temporary))
                .unwrap()
                .unwrap()
        };
        assert_eq!(vm.string_units(&survivor).unwrap(), [65, 0xd800, 66]);
        std::thread::scope(|scope| {
            scope.spawn(move || drop(survivor)).join().unwrap();
        });

        // Globals and immutable field metadata cross scoped Rust workers; each
        // worker allocates a separate JVM receiver and drops refs while detached.
        std::thread::scope(|scope| {
            let mut workers = Vec::new();
            for index in 0..4 {
                let vm = &vm;
                let class = &class;
                let count = &count;
                let description = &description;
                let thread = &thread;
                workers.push(scope.spawn(move || {
                    let outer = vm.attach_thread().unwrap();
                    let inner = vm.attach_thread().unwrap();
                    let receiver = vm.new_public_zero(class).unwrap();
                    let java_thread = thread.get_reference(Some(&receiver)).unwrap().unwrap();
                    drop(outer);
                    let another = vm.new_public_zero(class).unwrap();
                    assert!(
                        vm.same(
                            Some(&java_thread),
                            thread.get_reference(Some(&another)).unwrap().as_ref()
                        )
                        .unwrap()
                    );
                    drop(inner);
                    count.set_int(Some(&receiver), index * 17).unwrap();
                    let text = vm.new_string(&[index as u16, 0xd800, 0xdfff]).unwrap();
                    description
                        .set_reference(Some(&receiver), Some(&text))
                        .unwrap();
                    drop(text.try_duplicate_global().unwrap());
                    assert_eq!(count.get_int(Some(&receiver)).unwrap(), index * 17);
                    (receiver, text)
                }));
            }
            for (index, worker) in workers.into_iter().enumerate() {
                let (receiver, text) = worker.join().unwrap();
                assert_eq!(count.get_int(Some(&receiver)).unwrap(), index as i32 * 17);
                assert!(
                    vm.same(
                        Some(&text),
                        description.get_reference(Some(&receiver)).unwrap().as_ref()
                    )
                    .unwrap()
                );
                assert!(!vm.same(Some(&receiver), Some(&first)).unwrap());
            }
        });
        println!(
            "JNI_FIELD_EVIDENCE declared=true hidden=true utf16=true aliases=true final_refused=true null_throwable=true java_mutation=true metadata_no_init=true scoped_workers=4 thread_identity=true"
        );
    }
    // Automatic Rust scope joining can finish before native TLS destructors.
    // The C attachment lease, independently of guard Drop, must protect close.
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let vm = &vm;
            scope.spawn(move || std::mem::forget(vm.attach_thread().unwrap()));
        }
    });
    vm.close().unwrap();
    println!("JNI_SCOPE_EVIDENCE forgotten_guards=8 creator_shutdown=true");
    host(vm.new_string(&[65]), -101);
    vm.close().unwrap();
    assert!(matches!(Jvm::start("", true), Err(error) if error.code == -100));
}
