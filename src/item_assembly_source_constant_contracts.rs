use super::*;
use crate::original_java_authority::{
    OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
    VerifiedOriginalEnvironment,
};
use crate::source_constant_plan::SourceConstantViews;

fn bound() -> (
    Program,
    crate::original_string_type_binding::OriginalTypeCensusReceipt,
) {
    let source = r#"class Constants {
        static final int ALIAS=Runtime.CONSTANT;
        static final int RUNTIME_ALIAS=Runtime.mutable;
        static final Integer BOXED=3;
        static final float ZERO=-0.0f;
        static final double DOUBLE_ZERO=-0.0d;
        static final char UNIT='\ud800';
        static final String RAW="\ud800", GOOD="a"+(1+2);
        final int INSTANCE=7;
    }
    class Runtime { static final int CONSTANT=19; static int mutable=23; }"#;
    let root = std::env::temp_dir().join(format!(
        "constant-emitter-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Constants.java");
    std::fs::write(&path, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = std::sync::Arc::new(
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
    let mut program = parsed.program;
    let receipt =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut program, source)],
            Some(
                crate::original_string_type_binding::OriginalTypeContextBinding {
                    context: &context,
                    units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
                },
            ),
        )
        .unwrap();
    (program, receipt)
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
fn owned_metadata_controls_materialization_without_initializer_guesses() {
    let (program, receipt) = bound();
    let before = program.clone();
    let census = receipt.source_constants().unwrap();
    let constants = SourceConstantViews::from_census(Some(census), &[&program]);
    constants.validate().unwrap();
    let owner = &program.types[0];
    for name in ["RUNTIME_ALIAS", "BOXED", "INSTANCE"] {
        assert_eq!(
            static_field_materialization(owner, field(owner, name), &constants).unwrap(),
            StaticFieldMaterialization::RuntimeStorage,
            "{name}"
        );
    }
    assert_eq!(
        static_field_materialization(owner, field(owner, "RAW"), &constants).unwrap(),
        StaticFieldMaterialization::InternedString(vec![0xd800])
    );
    assert!(
        !static_final_field_has_associated_const_with_constants(
            owner,
            field(owner, "RAW"),
            &constants
        )
        .unwrap()
    );
    let mut overrides = std::collections::BTreeMap::new();
    overrides.insert("ALIAS".into(), RustExpr::Literal("999i32".into()));
    overrides.insert("RUNTIME_ALIAS".into(), RustExpr::Literal("888i32".into()));
    let associated =
        associated_consts_for_type_with_constants(owner, &overrides, &program, &constants).unwrap();
    for (name, expected_type, value) in [
        ("ALIAS", "i32", "19i32"),
        ("ZERO", "f32", "f32::from_bits(0x80000000u32)"),
        (
            "DOUBLE_ZERO",
            "f64",
            "f64::from_bits(0x8000000000000000u64)",
        ),
        ("UNIT", "JavaCodeUnit", "JavaCodeUnit(55296u16)"),
        ("GOOD", "&'static str", "\"a3\""),
    ] {
        let constant = associated
            .iter()
            .find(|constant| constant.name == name)
            .unwrap_or_else(|| panic!("missing {name}: {associated:?}"));
        assert_eq!(crate::emit::emit_type(&constant.ty), expected_type);
        assert_eq!(crate::emit::emit_expr(&constant.value), value);
    }
    assert_eq!(associated.len(), 5, "{associated:?}");
    assert_eq!(
        program, before,
        "metadata emission must not rewrite source initializers"
    );
    let detached = owner.clone();
    assert!(
        static_field_materialization(&detached, field(&detached, "ALIAS"), &constants).is_err()
    );
}

#[test]
fn explicit_unowned_compatibility_keeps_legacy_overrides() {
    let program = crate::parser::parse_java_source("class C { static final int VALUE=3; }").program;
    let constants = SourceConstantViews::from_census(None, &[&program]);
    let mut overrides = std::collections::BTreeMap::new();
    overrides.insert("VALUE".into(), RustExpr::Literal("4i32".into()));
    assert_eq!(
        associated_consts_for_type_with_constants(
            &program.types[0],
            &overrides,
            &program,
            &constants
        )
        .unwrap(),
        associated_consts_for_type(&program.types[0], &overrides, &program)
    );
}
