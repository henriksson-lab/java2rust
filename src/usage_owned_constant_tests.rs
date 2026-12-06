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
    let replay=receipt.seal_prepared(&program,&[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let census=replay.source_constants().unwrap();
    let constants=crate::source_constant_plan::SourceConstantViews::from_census(Some(census),&[&program]);
    let facts=FactSet::default();
    let mut graph=CallGraph::default();
    graph.initialization=InitializationEffects::build(&program,&facts,&constants,Some(&replay));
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
    let rejected=InitializationEffects::build(&stale,&facts,&stale_constants,Some(&replay));
    assert!(rejected.unresolved.contains_key("<constant-frame>"));
    assert!(rejected.unresolved.contains_key("ConstantsOnly"));
    assert!(rejected.required("ConstantsOnly"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn owned_camel_case_active_uses_keep_selected_declaration_key_and_reject_storage_collision() {
    let source = "class Target { static Object staticDate = new Object(); } class Collision { static Object staticDate = new Object(); static Object static_date = new Object(); } class Reader { Object qualified(){return Target.staticDate;} Object throughValue(Target target){return target.staticDate;} Object collision(){return Collision.staticDate;} }";
    let root = std::env::temp_dir().join(format!("usage-owned-field-identity-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Target.java");
    std::fs::write(&path, source).unwrap();
    let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
        encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let selection = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut program = parsed.program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program, source)], Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context: &selection, units: &identities,
        }),
    ).unwrap();
    let replay = receipt.seal_prepared(&program, &[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let constants = crate::source_constant_plan::SourceConstantViews::from_census(
        Some(replay.source_constants().unwrap()), &[&program]);
    constants.validate().unwrap();
    let symbols = crate::resolve::source_symbols_from_program(&program);
    let owners = crate::constructor_targets::OwnerIndex::new(&program);
    let facts = FactSet::default();
    let mut graph = CallGraph::default();
    graph.initialization = InitializationEffects::build(&program, &facts, &constants, Some(&replay));
    assert!(graph.initialization.unresolved.is_empty(), "{:?}", graph.initialization.unresolved);
    let target = &program.types[0];
    let Member::Field(field) = &target.members[0] else { panic!("production field") };
    assert_eq!(field.name, "static_date", "parser declaration storage key differs from field access spelling");
    let reader = &program.types[2];
    for (name, selected_owner) in [("qualified", target), ("throughValue", target), ("collision", &program.types[1])] {
        let method = reader.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method), _ => None,
        }).unwrap();
        let Stmt::Return(Some(expression)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual field read") };
        let key = CallableKey::source_method_for_type(reader, method);
        let mut env = TypeEnv::default();
        for param in &method.params { env.insert_local(&param.name, param.ty.clone()); }
        let context = CallGraphBuildContext::new(reader.name.clone(), HashSet::new(), key.clone(),
            &program, &symbols, &owners, &constants, env);
        assert_eq!(field_owner(expression, &context), Some((selected_owner.name.clone(), "static_date".into())));
        record_expression(expression, &mut graph, &context, &facts);
        assert!(graph.edges.iter().any(|edge| edge.caller() == &key && edge.callee() == &ensure_key(selected_owner)));
        if name != "collision" {
            assert!(graph.initialization.unresolved.is_empty(), "{:?}", graph.initialization.unresolved);
        }
    }
    assert_eq!(graph.initialization.unresolved.get("Collision").map(String::as_str),
        Some("ambiguous SOURCE field initialization trigger static_date"),
        "two original declarations sharing a Rust storage spelling must remain rejected, never first-match aliases");
    std::fs::remove_dir_all(root).unwrap();
}
