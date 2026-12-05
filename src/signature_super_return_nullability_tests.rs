use super::*;

#[test]
fn lexical_super_return_does_not_borrow_current_override_nullability() {
    let parsed = crate::parser::parse_java_source(
        "class Parent {String value(){return \"parent\";}} class Child extends Parent {String value(){return null;} String read(){return super.value();}}",
    );
    let owner = &parsed.program.types[1];
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "read" => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("return call");
    };
    assert_eq!(
        same_type_source_call_nullability_state(owner, method, call, &FactSet::default()),
        None,
        "super selects the parent body, not the current class's null-returning override"
    );
    let mut this_call = call.clone();
    let Expr::Call { receiver, .. } = &mut this_call else {
        unreachable!()
    };
    *receiver = Some(Box::new(Expr::This));
    assert_eq!(
        same_type_source_call_nullability_state(owner, method, &this_call, &FactSet::default()),
        Some(NullabilityState::DefinitelyNull)
    );
}
