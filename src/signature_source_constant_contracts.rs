use super::*;

fn owned() -> (Program, PreparedOriginalTypeReplay) {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let source = r#"class Constants {
        static final String CONST="constant", RAW="\ud800";
        static final String RUNTIME=Other.TEXT;
        static final Integer BOXED=3;
        static String readRuntime(){return RUNTIME;}
        static String readRaw(){return RAW;}
    }
    class Other { static final String TEXT=new String("runtime"); }"#;
    let root = std::env::temp_dir().join(format!(
        "signature-constants-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Constants.java");
    std::fs::write(&path, source).unwrap();
    let mut parsed = crate::parser::parse_java_source(source);
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let context = environment
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let census =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)],
            Some(
                crate::original_string_type_binding::OriginalTypeContextBinding {
                    context: &context,
                    units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
                },
            ),
        )
        .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    (parsed.program, prepared)
}

fn solve(program: &Program, prepared: &PreparedOriginalTypeReplay) -> SignaturePlan {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let semantic = crate::semantic_analysis::analyze_program(program, &facts, &FactSet::default());
    let reps = crate::representation::plan_representations(program, &semantic.facts);
    solve_signatures_with_source_protocol_context(
        program,
        &reps,
        &semantic.usage,
        &semantic.facts,
        program,
        None,
        None,
        None,
        Some(prepared),
    )
    .into_parts()
    .0
}

fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a FieldDecl {
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == name => Some(field),
            _ => None,
        })
        .unwrap()
}

#[test]
fn owned_constant_contracts_drive_storage_nullability_and_shape_environment() {
    let (program, prepared) = owned();
    let plan = solve(&program, &prepared);
    assert!(
        !plan
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == "source_constant_materialization_pending"),
        "{:?}",
        plan.diagnostics()
    );
    let owner = &program.types[0];
    for (name, nullable) in [
        ("CONST", false),
        ("RAW", false),
        ("RUNTIME", true),
        ("BOXED", true),
    ] {
        let field = field(owner, name);
        assert_eq!(
            plan.required_declared_field_shape(owner, field)
                .optional_element_type()
                .is_some(),
            nullable,
            "{name}"
        );
        assert!(matches!(
            plan.field_materialization(owner, field),
            Ok(SignatureFieldMaterialization::Owned { .. })
        ));
    }
    assert!(matches!(
        plan.field_materialization(owner, field(owner, "RAW")),
        Ok(SignatureFieldMaterialization::Owned {
            materialization: crate::item_assembly::StaticFieldMaterialization::InternedString(_),
            ..
        })
    ));
    let env = crate::expr_shape::shape_env_for_type(owner, &plan);
    assert!(env.field_materialization_errors().is_empty());
    for name in ["RUNTIME", "BOXED"] {
        assert!(
            env.static_storage_field_semantic_name(name).is_some(),
            "{name}"
        );
    }
    for name in ["CONST", "RAW"] {
        assert!(
            env.static_storage_field_semantic_name(name).is_none(),
            "{name}"
        );
    }
    for (name, nullable) in [("readRuntime", true), ("readRaw", false)] {
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            plan.required_method_signature(owner, method)
                .return_shape()
                .unwrap()
                .optional_element_type()
                .is_some(),
            nullable,
            "{name}"
        );
    }
    let mut drifted = owner.clone();
    let Member::Field(changed) = &mut drifted.members[0] else {
        panic!("original field");
    };
    changed.initializer = Some(Expr::Literal(Literal::String("different".into())));
    assert!(
        plan.field_materialization(&drifted, field(&drifted, "CONST"))
            .is_err()
    );
    assert!(
        !crate::expr_shape::shape_env_for_type(&drifted, &plan)
            .field_materialization_errors()
            .is_empty()
    );
}

#[test]
fn owned_constant_pending_is_a_signature_diagnostic() {
    let (mut program, prepared) = owned();
    let Member::Field(changed) = &mut program.types[0].members[0] else {
        panic!("original field");
    };
    changed.initializer = Some(Expr::Literal(Literal::String("drift".into())));
    let plan = solve(&program, &prepared);
    assert!(
        plan.diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == "source_constant_materialization_pending"),
        "{:?}",
        plan.diagnostics()
    );
    assert!(
        plan.field_materialization(&program.types[0], field(&program.types[0], "CONST"))
            .is_err()
    );
}
