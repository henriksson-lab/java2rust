#[path = "common/mod.rs"]
mod common;

fn facts() -> new_java2rust::facts::FactSet {
    let mut facts = new_java2rust::facts::FactSet::default();
    facts.native_process_launch_profile =
        Some(new_java2rust::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
    facts.native_executable_class_profile =
        Some(new_java2rust::facts::NativeExecutableClassProfile::CompiledSourceClasspath);
    facts
}

fn translate_with_original_authority(source: &str, owner: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let directory = std::env::temp_dir().join(format!(
        "native-reflection-original-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join(format!("{owner}.java"));
    std::fs::write(&file, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    // JDK attribution is a preparation receipt, never an execution backend for
    // the delivered Rust artifact (whose test runs without a Java executable).
    let environment = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![file.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: directory.join("owned"),
        })
        .unwrap(),
    );
    let units = [(file.clone(), &parsed)];
    let mut facts = facts();
    facts.original_object_equals_context = Some(environment.object_equals_context(&units).unwrap());
    facts.original_object_hash_context = Some(environment.object_hash_context(&units).unwrap());
    facts.original_raw_collection_context =
        Some(environment.raw_collection_context(&units).unwrap());
    let context = environment
        .type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
    let result = new_java2rust::translate_source_with_facts_and_original_type_context(
        source,
        &facts,
        new_java2rust::OriginalTypeSelectionBinding {
            context: &context,
            units: &identities,
        },
    );
    std::fs::remove_dir_all(directory).unwrap();
    result
}

#[test]
fn expression_callbacks_retain_original_class_literals_and_constructor_lookup() {
    const SOURCE: &str = include_str!("fixtures/native_reflection/NativeLambdaTypeProbe.java");
    common::verify_java_sources_zero_contract("NativeLambdaTypeProbe", &[
        ("tests/fixtures/native_reflection/NativeLambdaTypeProbe.java", SOURCE),
    ]);
    let translated = translate_with_original_authority(SOURCE, "NativeLambdaTypeProbe");
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("compile_error!"));
    assert!(!translated.rust.contains("java2rust_jvm::"));
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_lambda_type",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod lambda_type_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn expression_and_block_callbacks_use_actual_native_classes() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_lambda_no_jvm__");
        }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        assert_eq!(NativeLambdaTypeProbe::run().code(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}

#[test]
fn concrete_interface_alias_keeps_inherited_abstract_owner_state() {
    let source = include_str!("fixtures/native_reflection/NativeAbstractCounterProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeAbstractCounterOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeAbstractCounterProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeAbstractCounterOracle.java",
                include_str!("fixtures/native_reflection/NativeAbstractCounterOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeAbstractCounterProbe");
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("java2rust_jvm::"));
    // This exercises the concrete child's actual interface endpoint. It does
    // not claim the separate Base-typed-to-Counter conversion is implemented.
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_abstract_counter",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod abstract_counter_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn concrete_child_interface_alias_shares_counter() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_abstract_counter_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        assert_eq!(NativeAbstractCounterProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}

#[test]
fn compiled_class_converter_retains_initialization_allocation_and_dynamic_type() {
    let source = include_str!("fixtures/native_reflection/NativeReflectionEntryProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeReflectionEntryOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeReflectionEntryProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeReflectionEntryOracle.java",
                include_str!("fixtures/native_reflection/NativeReflectionEntryOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeReflectionEntryProbe");
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(!translated.rust.contains("java2rust_jvm::"));
    assert!(
        translated
            .rust
            .contains("fn java_native_executable_class_lookup(")
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_reflection_production",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod reflection_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn source_converter_uses_real_native_constructor_and_original_owner() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_reflection_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        assert_eq!(NativeReflectionEntryProbe::run().value(), 0);
    }
}

"#,
        }],
        "2024",
        &[],
        1,
    );
}

#[test]
fn other_reflection_descriptors_require_explicit_native_contracts() {
    for source in [
        "import java.lang.reflect.Constructor; class Probe { static Constructor<?> find(Class<?> owner, Class<?> argument) throws Exception { return owner.getConstructor(argument); } }",
        "import java.lang.reflect.Constructor; class Probe { static Object create(Constructor<?> constructor, Object argument) throws Exception { return constructor.newInstance(argument); } }",
        "interface Loader { Class<?> load(String name, boolean initialize, ClassLoader loader) throws ClassNotFoundException; } class Probe { static Loader factory() { return Class::forName; } }",
    ] {
        let translated = new_java2rust::translate_source_with_facts(source, &facts());
        assert!(
            translated
                .diagnostics
                .has_code("native_class_loading_requires_executable_registry"),
            "descriptor lacks an explicit unsupported diagnostic: {source}"
        );
        assert!(
            translated.rust.contains("compile_error!"),
            "unsupported descriptor remained executable"
        );
        assert!(
            translated.rust.contains("requires an additional native")
                || translated
                    .rust
                    .contains("requires its own native invocation contract"),
            "missing explicit finite native boundary: {:?}\n{}",
            translated.diagnostics,
            translated.rust
        );
    }
}

#[test]
fn reflection_uses_ordinary_failed_initialization_and_retains_body_causes() {
    let source = include_str!("fixtures/native_reflection/NativeReflectionFailuresProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeReflectionFailuresOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeReflectionFailuresProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeReflectionFailuresOracle.java",
                include_str!("fixtures/native_reflection/NativeReflectionFailuresOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeReflectionFailuresProbe");
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_reflection_failures",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod reflection_failure_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn reflection_and_ordinary_new_share_failure_state_and_original_causes() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_reflection_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeReflectionFailuresProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}

#[test]
fn native_process_clock_uses_wall_time_without_date_or_reflection() {
    let source = include_str!("fixtures/native_reflection/NativeProcessClockProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeProcessClockOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeProcessClockProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeProcessClockOracle.java",
                include_str!("fixtures/native_reflection/NativeProcessClockOracle.java"),
            ),
        ],
    );
    let mut process = facts();
    process.native_executable_class_profile = None;
    let translated = new_java2rust::translate_source_with_facts(source, &process);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(
        translated
            .rust
            .contains("java_native_process_current_time_millis")
    );
    assert!(!translated.rust.contains("fn java_date_process("));
    assert!(
        !translated
            .rust
            .contains("fn java_native_executable_class_lookup(")
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_process_clock",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod clock_probe {
    use super::*;
    trait LongExit { fn millis(self) -> i64; }
    impl LongExit for i64 { fn millis(self) -> i64 { self } }
    impl<E: std::fmt::Debug> LongExit for Result<i64,E> { fn millis(self) -> i64 { self.unwrap() } }
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    #[test]
    fn source_clock_calls_use_the_native_epoch_clock() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_clock_no_jvm__"); }
        java_native_process_install_classpath_properties(vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        let observed = [NativeProcessClockProbe::imported().millis(), NativeProcessClockProbe::direct().millis(),
            NativeProcessClockProbe::qualified().millis(), NativeProcessClockProbe::callback().millis()];
        let after = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        for value in observed { assert!(value >= before && value <= after, "clock outside actual host wall-time bounds: {value} [{before},{after}]"); }
        assert_eq!(NativeProcessClockProbe::run().code(), 0);
        use std::time::{Duration, UNIX_EPOCH};
        for (nanos,millis) in [(0,0),(1,1),(999_999,1),(1_000_000,1),(1_000_001,2),(999_999_999,1000),(1_000_000_000,1000)] {
            assert_eq!(java_native_process_clock_millis_at(UNIX_EPOCH-Duration::from_nanos(nanos)), -millis);
            assert_eq!(java_native_process_clock_millis_at(UNIX_EPOCH+Duration::from_nanos(nanos)), (nanos/1_000_000) as i64);
        }
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}

#[test]
fn constructor_locals_preserve_repeated_borrows_rebinding_and_null() {
    let source = include_str!("fixtures/native_reflection/NativeConstructorStorageProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeConstructorStorageOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeConstructorStorageProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeConstructorStorageOracle.java",
                include_str!("fixtures/native_reflection/NativeConstructorStorageOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeConstructorStorageProbe");
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_constructor_storage",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod storage_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn original_constructor_local_keeps_reference_and_null_channels() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_constructor_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeConstructorStorageProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        // The translated fixture includes seven tests in shared Native
        // support in addition to the constructor-local assertions above.
        8,
    );
}

#[test]
fn owned_class_literals_retain_contextual_type_identity_and_initialization_semantics() {
    let source = include_str!("fixtures/native_reflection/NativeClassLiteralProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeClassLiteralOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeClassLiteralProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeClassLiteralOracle.java",
                include_str!("fixtures/native_reflection/NativeClassLiteralOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeClassLiteralProbe");
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_class_literal_contexts",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod literal_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn original_source_literals_keep_type_namespace_and_pooled_class_identity() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_literals_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeClassLiteralProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}

fn own_method(rust: &str, owner: &str, method: &str) -> String {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(rust, None).unwrap();
    assert!(!tree.root_node().has_error());
    let mut root_cursor = tree.root_node().walk();
    let mut found = Vec::new();
    for item in tree.root_node().named_children(&mut root_cursor) {
        if item.kind() != "impl_item" || item.child_by_field_name("trait").is_some() {
            continue;
        }
        let Some(mut owner_type) = item.child_by_field_name("type") else {
            continue;
        };
        if owner_type.kind() == "generic_type" {
            owner_type = owner_type.child_by_field_name("type").unwrap();
        }
        if owner_type.utf8_text(rust.as_bytes()).ok() != Some(owner) {
            continue;
        }
        let Some(body) = item.child_by_field_name("body") else {
            continue;
        };
        let mut cursor = body.walk();
        for callable in body.named_children(&mut cursor) {
            if callable.kind() == "function_item"
                && callable
                    .child_by_field_name("name")
                    .and_then(|name| name.utf8_text(rust.as_bytes()).ok())
                    == Some(method)
            {
                found.push(callable.utf8_text(rust.as_bytes()).unwrap().to_owned());
            }
        }
    }
    assert_eq!(found.len(), 1, "one source {owner}.{method} required");
    found.pop().unwrap()
}

#[test]
fn native_constructor_and_clock_do_not_capture_source_or_binder_owners() {
    let genuine = "static java.lang.reflect.Constructor<?> genuine(Class<?> owner) throws Exception { return owner.getConstructor(); }";
    for (declaration, method) in [
        (
            "class Constructor {} class Probe { static Constructor make() { return new Constructor(); } GENUINE }",
            "make",
        ),
        (
            "class Probe { static <Constructor> Constructor identity(Constructor value) { Constructor alias = value; return alias; } GENUINE }",
            "identity",
        ),
        (
            "class Probe<Constructor> { Constructor identity(Constructor value) { Constructor alias = value; return alias; } GENUINE }",
            "identity",
        ),
        (
            "class Probe { <Constructor> Probe(Constructor value) { Constructor alias = value; } GENUINE }",
            "new",
        ),
        (
            "class Probe { static <Constructor> Constructor[] identity(Constructor[] value) { Constructor[] alias = value; return alias; } GENUINE }",
            "identity",
        ),
        (
            "class Probe { static <Constructor> java.util.List<Constructor[]> identity(java.util.List<Constructor[]> value) { java.util.List<Constructor[]> alias = value; return alias; } GENUINE }",
            "identity",
        ),
    ] {
        let source = declaration.replace("GENUINE", genuine);
        let translated = new_java2rust::translate_source_with_facts(&source, &facts());
        assert!(
            !translated.diagnostics.has_errors(),
            "{:?}",
            translated.diagnostics
        );
        assert!(
            !own_method(&translated.rust, "Probe", method).contains("JavaNativeConstructor"),
            "SOURCE/binder owner was replaced: {source}"
        );
        assert!(
            own_method(&translated.rust, "Probe", "genuine").contains("JavaNativeConstructor"),
            "genuine FQN Constructor was captured by a SOURCE/binder owner: {source}"
        );
    }
    let source = "class System { static long currentTimeMillis() { return 47L; } } class Probe { static long source() { return System.currentTimeMillis(); } static long genuine() { return java.lang.System.currentTimeMillis(); } }";
    let mut process = facts();
    process.native_executable_class_profile = None;
    let translated = new_java2rust::translate_source_with_facts(source, &process);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(
        !own_method(&translated.rust, "Probe", "source")
            .contains("java_native_process_current_time_millis")
    );
    assert!(
        own_method(&translated.rust, "Probe", "genuine")
            .contains("java_native_process_current_time_millis")
    );
}

#[test]
fn late_empty_source_constructor_shares_inherited_state_through_parent_and_object_aliases() {
    let source = include_str!("fixtures/native_reflection/NativeLateEmptyHeaderProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeLateEmptyHeaderOracle",
        &[
            (
                "tests/fixtures/native_reflection/NativeLateEmptyHeaderProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_reflection/NativeLateEmptyHeaderOracle.java",
                include_str!("fixtures/native_reflection/NativeLateEmptyHeaderOracle.java"),
            ),
        ],
    );
    let translated = translate_with_original_authority(source, "NativeLateEmptyHeaderProbe");
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("java2rust_jvm::"));
    assert!(translated.rust.contains("fn java_native_executable_class_lookup("));
    // All allocation, casting, alias and state checks remain in the original
    // Java algorithm. This Rust caller only launches that translated algorithm.
    // Base-to-interface conversion is deliberately absent: it is a separate,
    // known unfinished endpoint and this test does not claim its coverage.
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_late_empty_header",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod late_empty_header_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn empty_chain_ordinary_and_reflective_births_keep_one_owner_per_allocation() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_late_empty_header_no_jvm__"); }
        java_native_process_install_classpath_builtin_url_properties(vec![], vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeLateEmptyHeaderProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}
