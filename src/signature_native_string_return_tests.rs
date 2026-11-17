use super::*;

fn prepared_plan(source: &str, extra: &FactSet) -> (Program, FactSet, RepresentationPlan, SignaturePlan) {
    prepared_plan_with_owned_type_context(source, extra, None)
}
fn prepared_plan_with_owned_type_context(source: &str, extra: &FactSet, owned_file: Option<&str>) -> (Program, FactSet, RepresentationPlan, SignaturePlan) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let mut owned_directory = None;
    let census = if let Some(filename) = owned_file {
        use crate::original_java_authority::{OwnedOriginalAnalysisRequest, OriginalEncoding, OriginalTypeUnitRole, VerifiedOriginalEnvironment};
        use crate::original_string_type_binding::OriginalTypeContextBinding;
        let root = std::env::temp_dir().join(format!("native-string-return-owned-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join(filename);
        std::fs::write(&path, source).unwrap();
        // This analyzer's actual JDK19 execution supplies the open-import TYPE
        // authority. No simulated metadata or extra imports alter the fixture.
        let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).expect("actual owned JDK19 TYPE analysis");
        let context = std::sync::Arc::new(environment).type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
        let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)], Some(OriginalTypeContextBinding {context: &context, units: &identities}),
        ).expect("owned original declaration TYPE census");
        owned_directory = Some(root);
        receipt
    } else {
        crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)],
        ).expect("closed original declaration TYPE census")
    };
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts.extend_from(extra.clone());
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
    let reps = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let plan = solve_signatures_with_facts(&resolved.program, &reps, &semantic.usage, &semantic.facts);
    if let Some(root) = owned_directory { std::fs::remove_dir_all(root).unwrap(); }
    (resolved.program, semantic.facts, reps, plan)
}
fn source_method<'a>(program: &'a Program, owner: &str, name: &str) -> (&'a TypeDecl, &'a MethodDecl) {
    let owner = program.types.iter().find(|ty| ty.name == owner).expect("source owner");
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method), _ => None,
    }).expect("source method");
    (owner, method)
}

#[test]
fn original_declared_string_returns_keep_nullable_and_literal_header_abis() {
    let source = "import java.lang.String; class ReturnStrings {static String absent(){return null;} static String later(){return \"later\";} static java.lang.String qualified(){return null;} static String pass(String text){return text;} static Object erased(){return later();}}";
    let (program, facts, reps, plan) = prepared_plan(source, &FactSet::default());
    for (name, nullable) in [("absent", true), ("later", false), ("qualified", true)] {
        let (owner, method) = source_method(&program, "ReturnStrings", name);
        assert!(method.original_type_context.as_ref().and_then(|index| index.return_at(method.span)).is_some(), "own original return TYPE identity: {name}");
        assert!(native_jdk_string_return_type(&method.return_type, &facts));
        let shape = plan.required_method_signature(owner, method).return_shape().unwrap();
        assert_eq!(shape.nominal_java_type(), &method.return_type, "original declared descriptor retained");
        assert!(crate::native_jdk_string::slot_owner(shape, &EffectiveFacts::new(&facts)).is_some(), "{name}: {shape:?}");
        assert_eq!(shape.dispatch, DispatchShape::Concrete, "{name}: {shape:?}");
        assert_eq!(shape.view, ViewShape::Native, "{name}: {shape:?}");
        assert_eq!(shape.ownership, OwnershipShape::Owned, "{name}: {shape:?}");
        assert_eq!(shape.optional_element_type().is_some(), nullable, "{name}: {shape:?}");
        let rust = crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, &facts, &reps));
        assert_eq!(rust, if nullable { "Option<JavaString>" } else { "JavaString" }, "{name}");
    }
    let (owner, method) = source_method(&program, "ReturnStrings", "erased");
    let shape = plan.required_method_signature(owner, method).return_shape().unwrap();
    assert!(EffectiveFacts::new(&facts).native_erased_object_carrier(crate::types::without_nullable(shape.nominal_java_type())), "an actual Object declaration remains Object");
}

#[test]
fn reader_fixture_original_string_returns_match_their_declared_native_parameters() {
    let (program, facts, reps, plan) = prepared_plan_with_owned_type_context(include_str!("../tests/fixtures/CheckedStringReaderProbe.java"), &FactSet::default(), Some("CheckedStringReaderProbe.java"));
    for (name, expected) in [("absent", "Option<JavaString>"), ("later", "JavaString")] {
        let (owner, method) = source_method(&program, "CheckedStringReaderProbe", name);
        let shape = plan.required_method_signature(owner, method).return_shape().unwrap();
        assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, &facts, &reps)), expected, "{name}: {shape:?}");
    }
    let (owner, method) = source_method(&program, "CheckedStringReaderProbe", "wrap");
    let param = &plan.required_method_signature(owner, method).params()[0].shape;
    assert!(crate::native_jdk_string::slot_owner(param, &EffectiveFacts::new(&facts)).is_some());
}

#[test]
fn source_binders_foreign_and_replacement_backends_cannot_acquire_native_return_policy() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    for ty in [JavaType::Named {name:"String".into(), args:vec![]},
        JavaType::Named {name:"java$lang$String".into(), args:vec![]},
        JavaType::Named {name:"foreign.String".into(), args:vec![]},
        JavaType::Nullable(Box::new(JavaType::Nullable(Box::new(JavaType::String))))] {
        assert!(!native_jdk_string_return_type(&ty, &facts), "{ty:?}");
    }
    let native = JavaType::Named {name:"java.lang.String".into(), args:vec![]};
    assert!(native_jdk_string_return_type(&native, &facts));
    for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
        facts.external_crate_type_mapping_facts = vec![crate::facts::ExternalCrateTypeMappingFact {
            type_name:"java.lang.String".into(), rust_type_name:"ProviderString".into(),
            reference_identity_method:None, provenance,
        }];
        assert!(!native_jdk_string_return_type(&native, &facts));
        assert!(!native_jdk_string_return_type(&JavaType::Nullable(Box::new(native.clone())), &facts));
    }
    let source = "class java {static class lang {static class String {}}} class ShadowString {static java.lang.String value(java.lang.String input){return input;}}";
    let (program, facts, _, _) = prepared_plan(source, &FactSet::default());
    let (_, method) = source_method(&program, "ShadowString", "value");
    assert!(!native_jdk_string_return_type(&method.return_type, &facts));
    assert!(method.original_type_context.as_ref().and_then(|index| index.return_at(method.span)).is_some());
}
