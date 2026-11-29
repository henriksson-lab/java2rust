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
fn completed_native_initializer_retains_parent_interface_and_object_identity() {
    const SOURCE: &str = include_str!(
        "fixtures/native_reflection_completed_parent/NativeReflectionCompletedParentProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeReflectionCompletedParentProbe",
        &[(
            "tests/fixtures/native_reflection_completed_parent/NativeReflectionCompletedParentProbe.java",
            SOURCE,
        )],
    );
    let translated =
        translate_with_original_authority(SOURCE, "NativeReflectionCompletedParentProbe");
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(!translated.rust.contains("java2rust_jvm::"));
    assert!(
        !translated.rust.contains("compile_error!"),
        "{}",
        translated.rust.lines()
            .filter(|line| line.contains("compile_error!"))
            .collect::<Vec<_>>().join("\n")
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_reflection_completed_parent",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod completed_parent_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn completed_birth_uses_one_owner_through_all_source_views() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_completed_parent_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeReflectionCompletedParentProbe::run().value(), 0);
    }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}
