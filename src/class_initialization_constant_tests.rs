//! Owned ConstantValue classification through the actual javac/current-view bridge.
use super::*;
use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};

#[test]
fn owned_runtime_alias_is_initialized_and_failed_frame_does_not_partially_materialize() {
    let source = "class A { static final String R = B.R; static final int C = 3; static { observe(); } static void observe(){} } class B { static final String R = name(); static String name(){return \"UTF-8\";} }";
    let root = std::env::temp_dir().join(format!("class-init-owned-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path=root.join("A.java");
    std::fs::write(&path,source).unwrap();
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],
        encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
    }).unwrap());
    let parsed=crate::parser::parse_java_source(source);
    let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let identities=[(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut program=parsed.program;
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program,source)],
        Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context:&context,units:&identities,
        }),
    ).unwrap();
    let census=receipt.source_constants().unwrap();
    let constants=crate::source_constant_plan::SourceConstantViews::from_census(Some(census),&[&program]);
    let layout=InitializationLayout::capture_with_constants(&program.types[0],&constants).unwrap();
    let catalog=InitializationLayoutCatalog::capture(&program,&constants).unwrap();
    assert!(catalog.for_type(&program.types[0]).is_ok());
    assert!(catalog.for_type(&program.types[1]).is_ok());
    assert!(catalog.for_type(&program.types[0].clone()).is_err());
    // Same IDs with changed declarations must not acquire or partly use authority.
    let mut stale=program.clone();
    let Member::Field(field)=&mut stale.types[1].members[0] else { panic!() };
    field.modifiers.clear();
    let before=stale.clone();
    assert!(materialize_with_census(&mut stale,Some(census)).is_err());
    assert_eq!(stale,before);
    drop(constants);
    materialize_with_census(&mut program,Some(census)).unwrap();
    let body=initializer(&program.types[0]).unwrap().body.as_ref().unwrap();
    assert_eq!(body.statements.len(),2);
    assert!(matches!(&body.statements[0],Stmt::Assign { target:Expr::Var(name,_),.. } if name=="R"));
    assert!(matches!(&body.statements[1],Stmt::Block(_)));
    assert_eq!(initializer(&program.types[1]).unwrap().body.as_ref().unwrap().statements.len(),1);
    assert!(FieldInitializerCopies::capture_from_layout(&program.types[0],layout).is_some());
    std::fs::remove_dir_all(root).unwrap();
}
