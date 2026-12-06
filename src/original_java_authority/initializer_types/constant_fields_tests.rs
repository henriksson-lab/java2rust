use super::*;

const SOURCES: &[(&str, &str, OriginalTypeUnitRole)] = &[
    (
        "p/Constants.java",
        "package p; class Constants { static final int C = 3; static final String R = name(); static String name(){return \"UTF-8\";} }",
        OriginalTypeUnitRole::Primary,
    ),
    (
        "p/Empty.java",
        "package p; class Empty {}",
        OriginalTypeUnitRole::Summary,
    ),
];

fn bound_sources(sources:&[(&str,&str,OriginalTypeUnitRole)]) -> (
    Vec<Program>,
    crate::original_string_type_binding::OriginalTypeCensusReceipt,
) {
    let root = std::env::temp_dir().join(format!(
        "constant-current-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let mut paths = Vec::new();
    let mut parsed = Vec::new();
    for (name, source, _) in sources {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, source).unwrap();
        paths.push(path);
        parsed.push(crate::parser::parse_java_source(source));
    }
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: paths.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let selected = paths
        .iter()
        .zip(&parsed)
        .zip(sources)
        .map(|((path, parsed), (_, _, role))| (path.clone(), *role, parsed))
        .collect::<Vec<_>>();
    let context = environment.type_selection_context(&selected).unwrap();
    let identities = paths
        .iter()
        .zip(sources)
        .map(|(path, (_, _, role))| (Some(path.as_path()), *role))
        .collect::<Vec<_>>();
    let mut programs = parsed
        .into_iter()
        .map(|parsed| parsed.program)
        .collect::<Vec<_>>();
    let mut units = programs
        .iter_mut()
        .zip(sources)
        .map(|(program, (_, source, _))| (program, *source))
        .collect::<Vec<_>>();
    let receipt =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut units,
            Some(
                crate::original_string_type_binding::OriginalTypeContextBinding {
                    context: &context,
                    units: &identities,
                },
            ),
        )
        .unwrap();
    (programs, receipt)
}

fn bound() -> (Vec<Program>,crate::original_string_type_binding::OriginalTypeCensusReceipt) {
    bound_sources(SOURCES)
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
fn constant_current_view_joins_explicit_values_through_preparation_merge_and_zero_field_units() {
    let (mut programs, receipt) = bound();
    let raw = receipt.source_constants().unwrap();
    assert_eq!(
        current_source_constants(&programs[1], raw).unwrap().len(),
        0
    );
    for (program, (_, source, _)) in programs.iter_mut().zip(SOURCES) {
        assert!(super::prepare(program, source).is_empty());
    }
    let mut merged = Program::default();
    for program in &programs {
        super::merge(&mut merged, program.clone());
    }
    let prepared = receipt
        .seal_prepared(
            &merged,
            &programs.iter().collect::<Vec<_>>(),
            crate::original_string_type_binding::PreparedNamespaceMerge::Empty,
        )
        .unwrap();
    let current = current_source_constants(&merged, prepared.source_constants().unwrap()).unwrap();
    assert_eq!(current.len(), 2);
    let owner = &merged.types[0];
    assert_eq!(
        current.field(owner, field(owner, "C")).unwrap(),
        &SourceConstantValue::Constant(FieldConstantValue::Int(3))
    );
    assert_eq!(
        current.field(owner, field(owner, "R")).unwrap(),
        &SourceConstantValue::NotConstant
    );
    assert!(current.field(owner, &field(owner, "C").clone()).is_err());
    assert!(current.field(&owner.clone(), field(owner, "C")).is_err());
}

#[test]
fn constant_current_view_rejects_same_id_mutations_and_foreign_owned_execution() {
    let (programs, receipt) = bound();
    let raw = receipt.source_constants().unwrap();
    for mutation in 0..5 {
        let mut changed = programs[0].clone();
        if mutation == 3 {
            changed.types[0].name.push_str("Changed");
        } else {
            let Member::Field(field) = &mut changed.types[0].members[0] else {
                panic!("field");
            };
            assert!(field.original_type_use.is_some());
            match mutation {
                0 => field.initializer = Some(crate::parser::parse_expr("4")),
                1 => field.ty = JavaType::Primitive(PrimitiveType::Long),
                2 => field.modifiers.retain(|flag| *flag != Modifier::Final),
                _ => field.name.push_str("Changed"),
            }
        }
        assert!(
            current_source_constants(&changed, raw).is_err(),
            "mutation {mutation}"
        );
    }
    let (foreign, foreign_receipt) = bound();
    assert!(
        current_source_constants(&programs[0], foreign_receipt.source_constants().unwrap())
            .is_err()
    );
    let mut swapped = programs[0].clone();
    swapped.initializer_type_context = foreign[0].initializer_type_context.clone();
    assert!(current_source_constants(&swapped, raw).is_err());
    let unowned = crate::parser::parse_java_source(SOURCES[0].1);
    assert!(current_source_constants(&unowned.program, raw).is_err());
}


#[test]
fn local_constant_fields_keep_exact_current_pointers_through_capture_publication() {
    const SOURCE:&str=r#"class CaptureHost {
        static int run(int input) {
            final int captured=input;
            class Local { int seen; final int C=7; int read(){return captured+seen;} }
            class Other { int seen; int read(){return captured+seen;} }
            class Explicit { int seen; Explicit() {} }
            Local value=new Local(); value.seen=1; return value.read();
        }
    }"#;
    let sources=[("CaptureHost.java",SOURCE,OriginalTypeUnitRole::Primary)];
    let (mut programs,receipt)=bound_sources(&sources);
    let census=receipt.source_constants().unwrap();
    let original=current_source_constants(&programs[0],census).unwrap();
    assert_eq!(original.len(),4);
    assert_eq!(original.rows.len(),4);
    for (owner,field,_) in &original.rows {
        assert_eq!(original.field(owner,field).unwrap(), if field.name=="C" {
            &SourceConstantValue::Constant(FieldConstantValue::Int(7))
        }else{&SourceConstantValue::NotConstant});
    }
    assert!(super::prepare(&mut programs[0],SOURCE).is_empty());
    let external=crate::stdlib::rust_stdlib_signature_facts();
    let resolved=crate::resolve::resolve_program_with_source_program_and_facts(
        &programs[0],crate::diagnostics::DiagnosticBag::new(),&programs[0],&external);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    assert!(resolved.facts.captures.owners.iter().any(|owner|owner.kind==crate::facts::CaptureOwnerKind::LocalClass));
    let captured=super::capture(resolved.program,&resolved.facts);
    let view=current_source_constants(&captured,census).unwrap();
    assert_eq!(view.len(),4,"declaration census is not multiplied by emitted copies");
    assert_eq!(view.rows.len(),7,"only the actual implicit-constructor capture recipes add pointer membership");
    let explicit=super::super::super::super::source_constants::declared_fields(&captured).into_iter()
        .find_map(|(owner,_,_)|(owner.original_declaration.as_ref().is_some_and(|id|id.original_name()=="Explicit")).then_some(owner)).unwrap();
    assert!(!captured.types.iter().any(|owner|owner.original_declaration.as_ref().is_some_and(|id|id.original_name()=="Explicit")));
    assert!(super::captured_local_emission_type(&captured,&explicit.clone()).unwrap().is_none(),
        "an explicit-constructor clone has no synthetic capture permit; this does not claim its translation");
    let root=captured.types.iter().find(|ty|ty.original_declaration.as_ref().is_some_and(|id|id.original_name()=="Local")).unwrap();
    let copied=root.clone();
    let published=super::captured_local_emission_type(&captured,&copied).unwrap().unwrap();
    assert!(std::ptr::eq(published,root));
    assert!(!std::ptr::eq(published,&copied));
    assert_eq!(view.field(published,field(published,"seen")).unwrap(),&SourceConstantValue::NotConstant);
    assert!(view.field(&copied,field(&copied,"seen")).is_err(),"matching original IDs never authorize a detached pointer");
    let generated=root.members.iter().find_map(|member|match member {
        Member::Field(field) if field.original_type_use.is_none()=>Some(field),_=>None,
    }).expect("actual capture recipe inserted a generated field");
    assert!(view.field(root,generated).is_err(),"generated captures gain no ConstantValue classification");
    let mut edited=copied.clone();
    let Member::Field(changed)=edited.members.iter_mut().find(|member|matches!(member,Member::Field(field)if field.name=="seen")).unwrap()else{unreachable!()};
    changed.name="changed".into();
    assert!(super::captured_local_emission_type(&captured,&edited).is_err());
    let other=captured.types.iter().find(|ty|ty.original_declaration.as_ref().is_some_and(|id|id.original_name()=="Other")).unwrap();
    let mut transplanted=copied.clone();transplanted.original_declaration=other.original_declaration.clone();
    assert!(matches!(super::captured_local_emission_type(&captured,&transplanted),Err(_)|Ok(None)),
        "inconsistent owner metadata may be unrecognized or diagnosed, but never grants a published pointer");
    let mut duplicated=captured.clone();duplicated.types.push(root.clone());
    assert!(current_source_constants(&duplicated,census).is_err(),"arbitrary extra copies invalidate exact current publication");
    assert!(super::captured_local_emission_type(&duplicated,&copied).is_err());
}
