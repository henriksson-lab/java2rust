use super::*;
fn resolved(source: &str) -> ResolvedProgram {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let result = resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    result
}
#[test]
fn selected_super_uses_original_uppercase_parameter_type_and_strict_receipt() {
    let result = resolved(
        "class Parent {Parent(int n){}} class Child extends Parent {Child(int VALUE){super(VALUE);}}",
    );
    let child = result
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Child")
        .unwrap();
    let ctor = child
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .unwrap();
    assert_eq!(ctor.params[0].source_name, "VALUE");
    let Stmt::ConstructorInvocation {
        resolved: Some(call),
        ..
    } = &ctor.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual selected super constructor")
    };
    let receipt = call
        .invocation
        .as_ref()
        .expect("selection proof, not permissive legacy fallback");
    assert_eq!(receipt.phase, crate::java_ir::InvocationPhase::StrictFixed);
    assert_eq!(
        receipt.argument_targets,
        vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Int)]
    );
}
#[test]
fn resolver_parameter_aliases_preserve_source_collisions_for_super_and_method() {
    let result = resolved(
        "class Parent {Parent(int a,long b){}} class Child extends Parent {Child(int read_pos,long ReadPos){super(read_pos,ReadPos);} static int take(int a,long b){return a;} static int run(int read_pos,long ReadPos){return take(read_pos,ReadPos);}}",
    );
    let child = result
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Child")
        .unwrap();
    let ctor = child
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .unwrap();
    let Stmt::ConstructorInvocation {
        resolved: Some(call),
        ..
    } = &ctor.body.as_ref().unwrap().statements[0]
    else {
        panic!("selected super")
    };
    let expected = vec![
        JavaType::Primitive(crate::java_ir::PrimitiveType::Int),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Long),
    ];
    assert_eq!(call.invocation.as_ref().unwrap().argument_targets, expected);
    let run = child
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::Call {
        resolved: Some(call),
        ..
    })) = &run.body.as_ref().unwrap().statements[0]
    else {
        panic!("selected ordinary method")
    };
    assert_eq!(
        call.invocation.as_ref().unwrap().phase,
        crate::java_ir::InvocationPhase::StrictFixed
    );
    assert_eq!(call.invocation.as_ref().unwrap().argument_targets, expected);
}
#[test]
fn resolver_compatibility_parameter_alias_never_steals_field_or_import_scope() {
    let parsed = crate::parser::parse_java_source("class C { C(long ReadPos){} }");
    let ctor = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .unwrap();
    let int = JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
    let long = JavaType::Primitive(crate::java_ir::PrimitiveType::Long);
    let mut env = TypeEnv::new();
    env.insert_field("read_pos", int.clone());
    insert_resolver_parameter_types(&mut env, &ctor.params);
    assert_eq!(env.local_type("ReadPos"), Some(&long));
    assert!(env.local_type("read_pos").is_none());
    assert_eq!(env.field_type_exact("read_pos"), Some(&int));
}
