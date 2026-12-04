//! Focused active-use decisions with actual owned declaration ConstantValues.
use super::*;
use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};

#[test]
fn owned_constant_graph_runtime_alias_triggers_and_true_constant_does_not() {
    let source="class A { static final String R=B.R; static final int C=B.C; String readR(){return R;} int readC(){return C;} } class B { static final String R=name(); static final int C=3; static String name(){return \"UTF-8\";} } class ConstantsOnly { static final int C=7; }";
    let root=std::env::temp_dir().join(format!("usage-owned-constants-{}-{}",std::process::id(),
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
    let identities=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
    let mut program=parsed.program;
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program,source)],Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context:&context,units:&identities,
        }),
    ).unwrap();
    let census=receipt.source_constants().unwrap();
    let constants=crate::source_constant_plan::SourceConstantViews::from_census(Some(census),&[&program]);
    let facts=FactSet::default();
    let mut graph=CallGraph::default();
    graph.initialization=InitializationEffects::build(&program,&facts,&constants);
    assert!(graph.initialization.unresolved.is_empty(),"{:?}",graph.initialization.unresolved);
    assert!(graph.class_initialization_required("A"));
    assert!(graph.class_initialization_required("B"));
    assert!(!graph.class_initialization_required("ConstantsOnly"));
    let symbols=crate::resolve::source_symbols_from_program(&program);
    let owners=crate::constructor_targets::OwnerIndex::new(&program);
    let owner=&program.types[0];
    let method=|name:&str|owner.members.iter().find_map(|member|match member {
        Member::Method(method) if method.name==name=>Some(method),_=>None,
    }).unwrap();
    let read_r=CallableKey::source_method_for_type(owner,method("readR"));
    let read_c=CallableKey::source_method_for_type(owner,method("readC"));
    let context=CallGraphBuildContext::new(owner.name.clone(),HashSet::new(),read_r.clone(),
        &program,&symbols,&owners,&constants,TypeEnv::default());
    record_expression(&Expr::Var("R".into(),Default::default()),&mut graph,&context,&facts);
    let context=context.child_for(read_c.clone());
    record_expression(&Expr::Var("C".into(),Default::default()),&mut graph,&context,&facts);
    let ensure=ensure_key(owner);
    assert!(graph.edges.iter().any(|edge|edge.caller()==&read_r && edge.callee()==&ensure));
    assert!(!graph.edges.iter().any(|edge|edge.caller()==&read_c && edge.callee()==&ensure));

    // Owned failure is pending for every owner, including a constant-only one.
    let mut stale=program.clone();
    let Member::Field(field)=&mut stale.types[2].members[0] else { panic!() };
    field.modifiers.clear();
    let stale_constants=crate::source_constant_plan::SourceConstantViews::from_census(Some(census),&[&stale]);
    let rejected=InitializationEffects::build(&stale,&facts,&stale_constants);
    assert!(rejected.unresolved.contains_key("<constant-frame>"));
    assert!(rejected.unresolved.contains_key("ConstantsOnly"));
    assert!(rejected.required("ConstantsOnly"));
    std::fs::remove_dir_all(root).unwrap();
}
