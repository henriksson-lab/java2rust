#[path = "common/mod.rs"]
mod common;

fn owned_translation(class: &str, source: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let root = std::env::temp_dir().join(format!(
        "java2rust-self-interface-header-owned-{}-{}-{}",
        class,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join(format!("{class}.java"));
    std::fs::write(&path, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap(),
    );
    let context = environment
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let output = new_java2rust::translate_source_with_facts_and_original_type_context(
        source,
        &new_java2rust::facts::FactSet::default(),
        new_java2rust::OriginalTypeSelectionBinding {
            context: &context,
            units: &identities,
        },
    );
    std::fs::remove_dir_all(root).unwrap();
    output
}



#[test]
fn actual_hierarchy_interface_headers_preserve_aliases_and_reentrant_argument_order() {
    const SOURCE: &str = include_str!("fixtures/SelfInterfaceHeaderProbe.java");
    const ORACLE: &str = include_str!("fixtures/SelfInterfaceHeaderOracle.java");
    common::verify_java_sources_zero_contract("SelfInterfaceHeaderOracle", &[
        ("tests/fixtures/SelfInterfaceHeaderProbe.java", SOURCE),
        ("tests/fixtures/SelfInterfaceHeaderOracle.java", ORACLE),
    ]);
    // Construction lives only in the independent Java oracle and this thin
    // Rust ABI observer. Translating the probe therefore cannot accidentally
    // exercise the separate fresh-root-local allocation/conversion failure.
    let output = owned_translation("SelfInterfaceHeaderProbe", SOURCE);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    assert!(!output.rust.contains("compile_error!"), "{}", output.rust);
    for edition in ["2021", "2024"] {
        common::cargo_verify_generated_modules_with_edition(
            &format!("self_interface_header_{edition}"),
            vec![common::GeneratedCrateModule {
                name: "fixture", rust: output.rust.clone(),
                tests: r#"
mod self_interface_observer {
    use super::*;
    // These adapters only expose the actual emitted nullable/fallible ABI;
    // all Java operations and their order execute generated source methods.
    trait ViewValue { fn required(self) -> Box<dyn SelfInterfaceHeaderView>; }
    impl ViewValue for Box<dyn SelfInterfaceHeaderView> { fn required(self) -> Box<dyn SelfInterfaceHeaderView> { self } }
    impl ViewValue for Option<Box<dyn SelfInterfaceHeaderView>> { fn required(self) -> Box<dyn SelfInterfaceHeaderView> { self.expect("nonnull Java this") } }
    impl<T: ViewValue, E: std::fmt::Debug> ViewValue for Result<T, E> { fn required(self) -> Box<dyn SelfInterfaceHeaderView> { self.unwrap().required() } }
    trait IntValue { fn number(self) -> i32; }
    impl IntValue for i32 { fn number(self) -> i32 { self } }
    impl<T: IntValue, E: std::fmt::Debug> IntValue for Result<T, E> { fn number(self) -> i32 { self.unwrap().number() } }
    trait UnitValue { fn complete(self); }
    impl UnitValue for () { fn complete(self) {} }
    impl<T: UnitValue, E: std::fmt::Debug> UnitValue for Result<T, E> { fn complete(self) { self.unwrap().complete() } }
    trait RootValue { fn root(self) -> SelfInterfaceHeaderBaseValue; }
    impl RootValue for SelfInterfaceHeaderBaseValue { fn root(self) -> SelfInterfaceHeaderBaseValue { self } }
    impl RootValue for Option<SelfInterfaceHeaderBaseValue> { fn root(self) -> SelfInterfaceHeaderBaseValue { self.expect("nonnull Java this") } }
    impl<T: RootValue, E: std::fmt::Debug> RootValue for Result<T, E> { fn root(self) -> SelfInterfaceHeaderBaseValue { self.unwrap().root() } }
    #[test]
    fn actual_canonical_header_alias_and_reentry_contract() {
        let raw = std::rc::Rc::new(std::cell::RefCell::new(SelfInterfaceHeaderDerived::new(1)));
        let identity = std::rc::Rc::as_ptr(&raw) as *const ();
        let mut direct = SelfInterfaceHeaderDerived::view_with_outer(std::rc::Rc::clone(&raw)).required();
        assert_eq!(direct.__java_reference_identity(), identity);
        direct.set(7).complete();
        assert_eq!(SelfInterfaceHeaderDerived::get_with_outer(std::rc::Rc::clone(&raw)).number(), 7);
        let mut passed = SelfInterfaceHeaderDerived::passed_with_outer(std::rc::Rc::clone(&raw)).required();
        assert_eq!(passed.__java_reference_identity(), identity);
        assert!(std::rc::Rc::strong_count(&raw) >= 3, "returned/retained interfaces own copies of the same canonical header");
        let mut remembered = SelfInterfaceHeaderDerived::remembered_with_outer(std::rc::Rc::clone(&raw)).required();
        assert_eq!(remembered.__java_reference_identity(), identity);
        remembered.set(11).complete();
        assert_eq!(direct.get().number(), 11);
        assert_eq!(direct.touch().number(), 2);
        assert_eq!(passed.touch().number(), 3);
        assert_eq!(SelfInterfaceHeaderDerived::probe_with_outer(std::rc::Rc::clone(&raw)).number(), 23);
        assert_eq!(direct.get().number(), 23);
        let mut base = SelfInterfaceHeaderDerived::same_with_outer(std::rc::Rc::clone(&raw)).root();
        base.set_base(31).complete();
        assert_eq!(direct.get().number(), 31);
        // Literal !Clone of the generated source payload is not asserted:
        // source payloads may derive Clone. Actual pointer identity, mutable
        // state and retained array payload prove these operations copy only
        // the original Java header, not a fresh Java object or payload state.
    }
}
"#,
            }], "test", edition,
        );
    }
}
