use super::*;

fn selection(owner: &str, member: &str, types: &TypeEnv, facts: &FactSet) -> Option<NativeJavaInstanceMethod> {
    let receiver = crate::parser::parse_expr("value");
    let mut types = types.clone();
    types.insert_local("value", crate::parser::parse_hierarchy_type(owner));
    match plan_native_java_receiver_call(&receiver, member, 0, None, &types, facts) {
        Some(CallTargetPlan::NativeJavaInstance { method, .. }) => Some(method),
        _ => None,
    }
}

#[test]
fn standard_stream_iterator_and_has_next_use_checked_channels() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let types = TypeEnv::new();
    for (owner, member, method) in [
        ("Stream<String>", "iterator", NativeJavaInstanceMethod::StreamIterator),
        ("java.util.stream.Stream<String>", "iterator", NativeJavaInstanceMethod::StreamIterator),
        ("Iterator<String>", "hasNext", NativeJavaInstanceMethod::IteratorHasNext),
        ("java.util.Iterator<String>", "hasNext", NativeJavaInstanceMethod::IteratorHasNext),
    ] {
        assert_eq!(selection(owner, member, &types, &facts), Some(method), "{owner}");
        let receiver = crate::parser::parse_expr("value");
        assert_eq!(intrinsic_call_result_abi(&CallTargetPlan::NativeJavaInstance { receiver: &receiver, method }), Some(ResultAbi::ResultWrapped));
    }
}

#[test]
fn iterator_adapters_do_not_acquire_foreign_source_binder_or_provider_authority() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let types = TypeEnv::new();
    for (owner, member) in [("foreign.Stream<String>", "iterator"), ("foreign.Iterator<String>", "hasNext"), ("IntStream", "iterator")] {
        assert!(selection(owner, member, &types, &facts).is_none(), "{owner}");
    }
    let mut foreign = types.clone();
    foreign.insert_static_type_alias("Stream", "foreign.Stream");
    foreign.insert_static_type_alias("Iterator", "foreign.Iterator");
    assert!(selection("Stream<String>", "iterator", &foreign, &facts).is_none());
    assert!(selection("Iterator<String>", "hasNext", &foreign, &facts).is_none());
    let local = crate::parser::parse_java_source("class java {}");
    let mut blocked = types.clone();
    blocked.note_local_type_prefix(&local.program.types[0]);
    assert!(selection("java.util.stream.Stream<String>", "iterator", &blocked, &facts).is_none());
    let mut binder = types.clone();
    binder.insert_type_param_declaration("Stream", None);
    assert!(selection("Stream", "iterator", &binder, &facts).is_none());
    assert_eq!(selection("java.util.stream.Stream<String>", "iterator", &binder, &facts), Some(NativeJavaInstanceMethod::StreamIterator));
    let parsed = crate::parser::parse_java_source("interface Stream<T> {} interface Iterator<T> {}");
    let mut source = facts.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(selection("Stream<String>", "iterator", &types, &source).is_none());
    assert!(selection("Iterator<String>", "hasNext", &types, &source).is_none());
    for (owner, member, receiver) in [("java.util.stream.Stream", "iterator", "Stream<String>"), ("java.util.stream.BaseStream", "iterator", "Stream<String>"), ("java.util.Iterator", "hasNext", "Iterator<String>")] {
        let mut custom = facts.clone();
        let mut abi = crate::stdlib::rust_stdlib_signature_facts().facade_abi_facts.into_iter().find(|row| row.key.member_name() == "hasNext").unwrap();
        abi.key = crate::facts::CallableKey::method(owner, member, crate::facts::Staticness::Instance, 0);
        abi.provenance = crate::facts::FactProvenance::UserOverride;
        custom.facade_abi_facts.push(abi);
        assert!(selection(receiver, member, &types, &custom).is_none(), "{owner}.{member}");
    }
}
