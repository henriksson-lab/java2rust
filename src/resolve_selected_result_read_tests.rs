//! Actual SOURCE invocation selection and value-read publication, not a type
//! helper mirror. Argument contracts remain the original selected contracts.
use super::*;
fn prepared(source: &str) -> (ResolvedProgram, SourceSymbols) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program, source)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    normalize_native_optional_units(&mut [&mut parsed.program]);
    let receipt = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = source_symbols_from_prepared_original_types(&parsed.program, receipt).unwrap();
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let resolved = resolve_prepared_program_with_source_symbols_and_facts(&parsed.program, parsed.diagnostics, &symbols, &facts);
    (resolved, symbols)
}
fn selected_calls(resolved: &ResolvedProgram, name: &str) -> Vec<ResolvedCall> {
    let mut out = vec![];
    for ty in &resolved.program.types {
        for member in &ty.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if let Expr::Call { name: actual, resolved: Some(call), .. } = expr {
                        if actual == name { out.push(call.clone()); }
                    }
                });
            }
        }
    }
    out
}
fn native(ty: &JavaType, name: &str) -> bool {
    matches!(ty, JavaType::Named { name: actual, args } if args.is_empty()
        && (actual == name || actual == &format!("java.lang.{name}")))
}
#[test]
fn wildcard_receiver_result_read_is_object_and_preserves_selected_input_receipt() {
    let (resolved, symbols) = prepared("interface F<T>{T get();void put(T value);} class P{java.lang.Object read(F<?> value){return value.get();}} ");
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let calls = selected_calls(&resolved, "get"); assert_eq!(calls.len(), 1);
    let call = &calls[0]; assert!(native(&call.return_type, "Object"), "{call:?}");
    assert!(call.invocation_is_consistent());
    let receipt = call.invocation.as_ref().unwrap(); assert!(receipt.structurally_valid());
    assert!(receipt.owner_substitutions.iter().any(|(_, ty)| matches!(ty, JavaType::Wildcard(None))));
    assert!(receipt.capture.is_none(), "a receiver read must not fabricate argument capture rows");
    let selected = symbols.symbols.methods_by_type[&call.declaring_type].iter().find(|m| m.rust_name == call.rust_name).unwrap();
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::new();
    let refreshed = refresh_call(receipt, &HashMap::new(), &symbols.symbols, &facts).unwrap();
    assert_eq!(refreshed.owner_substitutions, receipt.owner_substitutions);
    assert_eq!(refreshed.argument_coercions, receipt.argument_coercions);
    assert_eq!(refreshed.substitutions, receipt.substitutions);
    assert_eq!(selected_result_read_type(&refreshed, &selected.return_type), call.return_type);
    let targeted = refresh_call_result_target(receipt, &selected.return_type, &crate::parser::parse_type("java.lang.Object"),
        &[], (&[], "P"), &env, &symbols.symbols, &facts).unwrap();
    assert_eq!(targeted.owner_substitutions, receipt.owner_substitutions);
    assert_eq!(targeted.argument_targets, receipt.argument_targets);
    assert!(targeted.structurally_valid());
    let mut replay_call = call.clone(); replay_call.invocation = Some(Box::new(targeted));
    assert!(replay_call.invocation_is_consistent());
}
#[test]
fn wildcard_result_read_respects_extends_super_and_declared_upper_bound() {
    for (owner, wildcard, result, expected) in [
        ("T", "?", "java.lang.Object", "Object"),
        ("T", "? extends java.lang.Number", "java.lang.Number", "Number"),
        ("T", "? super java.lang.Integer", "java.lang.Object", "Object"),
        ("T extends java.lang.Number", "? super java.lang.Integer", "java.lang.Number", "Number"),
    ] {
        let source = format!("interface F<{owner}>{{T get();}} class P{{{result} read(F<{wildcard}> value){{return value.get();}}}}");
        let (resolved, _) = prepared(&source);
        assert!(!resolved.diagnostics.has_errors(), "{source}: {:?}", resolved.diagnostics);
        let calls = selected_calls(&resolved, "get"); assert_eq!(calls.len(), 1);
        assert!(native(&calls[0].return_type, expected), "{source}: {:?}", calls[0]);
        assert!(calls[0].invocation_is_consistent());
    }
}
#[test]
fn wildcard_result_projection_does_not_narrow_reads_or_widen_unknown_writes() {
    for source in [
        "interface F<T>{T get();}class P{String read(F<?> value){return value.get();}}",
        "interface F<T>{T get();}class P{java.lang.Integer read(F<? extends java.lang.Number> value){return value.get();}}",
        "interface F<T>{T get();}class P{java.lang.Integer read(F<? super java.lang.Integer> value){return value.get();}}",
        "interface F<T extends java.lang.Number>{T get();}class P{java.lang.Integer read(F<? super java.lang.Integer> value){return value.get();}}",
        "interface F<T>{void put(T x);}class P{void write(F<?> value){value.put(\"x\");}}",
        "interface F<T>{void put(T x);}class P{void write(F<?> value){value.put(new java.lang.Object());}}",
        "class Object{}interface F<T>{T get();}class P{Object read(F<?> value){return value.get();}}",
    ] {
        let (resolved, _) = prepared(source);
        assert!(resolved.diagnostics.has_errors(), "unproved input/read target must stay rejected: {source}");
    }
}
#[test]
fn nested_invariance_and_method_binder_shadow_survive_result_publication() {
    let (resolved, _) = prepared("interface F<T>{java.util.List<T> get();}class P{java.util.List<?> read(F<?> value){return value.get();}}");
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let calls = selected_calls(&resolved, "get");
    assert!(matches!(&calls[0].return_type, JavaType::Named { args, .. } if args == &[JavaType::Wildcard(None)]));
    let (bad, _) = prepared("interface F<T>{java.util.List<T> get();}class P{java.util.List<java.lang.Object> read(F<?> value){return value.get();}}");
    assert!(bad.diagnostics.has_errors(), "invariant nested wildcard cannot become Object child");
    let (shadow, _) = prepared("class F<T>{<T>T same(T value){return value;}}class P{String read(F<?> value){return value.same(\"x\");}}");
    assert!(!shadow.diagnostics.has_errors(), "{:?}", shadow.diagnostics);
    let calls = selected_calls(&shadow, "same"); assert_eq!(calls[0].return_type, JavaType::String);
    let receipt = calls[0].invocation.as_ref().unwrap();
    assert!(receipt.declaration.type_params.iter().any(|name| receipt.substitutions.iter().any(|(key, ty)| key == name && *ty == JavaType::String)));
    assert!(calls[0].invocation_is_consistent());
    let owner = shadow.program.types.iter().find(|ty| ty.name == calls[0].declaring_type).unwrap();
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "same" => Some(method), _ => None,
    }).unwrap();
    let before = receipt.as_ref().clone();
    let inverse = resolved_method_type_substitutions(&owner.type_params, method, &calls[0]);
    assert_eq!(inverse, receipt.substitutions.iter().cloned().collect(),
        "independent method/owner binders retain certified evidence");
    assert_eq!(receipt.as_ref(), &before);
}
#[test]
fn unchanged_default_header_fixture_resolves_all_its_source_calls() {
    let (resolved, _) = prepared(include_str!("../tests/fixtures/DefaultHeaderProbe.java"));
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let calls = selected_calls(&resolved, "apply"); assert_eq!(calls.len(), 3);
    for call in calls { assert!(call.invocation_is_consistent(), "{call:?}"); assert!(native(&call.return_type, "Object"), "{call:?}"); }
}
#[test]
fn source_producer_object_read_does_not_inverse_infer_owner_input_from_upper_view() {
    let source = "interface SourceProducer<T,E extends Throwable>{T apply(String text)throws E;}class P{Object read(SourceProducer<?,?> original)throws Throwable{return original.apply(\"x\");}}";
    let (resolved, symbols) = prepared(source);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let calls = selected_calls(&resolved, "apply"); assert_eq!(calls.len(), 1);
    let call = &calls[0]; assert!(native(&call.return_type, "Object"));
    let owner = resolved.program.types.iter().find(|ty| ty.name == call.declaring_type).unwrap();
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "apply" => Some(method), _ => None,
    }).unwrap();
    let JavaType::Named { name: result_binder, args } = &method.return_type else { panic!("original owner result binder"); };
    assert!(args.is_empty());
    let receipt = call.invocation.as_ref().unwrap();
    let before = receipt.as_ref().clone();
    let bindings = resolved_method_type_substitutions(&owner.type_params, method, call);
    assert_eq!(bindings.get(result_binder), Some(&JavaType::Wildcard(None)),
        "public Object read is not an Object input substitution: {bindings:?}");
    assert_eq!(receipt.as_ref(), &before);
    assert!(call.invocation_is_consistent());
    assert_eq!(call.arg_target_types, vec![JavaType::String]);
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let refreshed = refresh_call(receipt, &HashMap::new(), &symbols.symbols, &facts).unwrap();
    assert_eq!(refreshed.owner_substitutions, before.owner_substitutions);
    assert_eq!(refreshed.argument_targets, before.argument_targets);
    assert_eq!(refreshed.argument_coercions, before.argument_coercions);
    assert_eq!(refreshed.substitutions, before.substitutions);
    let targeted = refresh_call_result_target(&refreshed, &method.return_type, &crate::parser::parse_type("java.lang.Object"),
        &[], (&[Expr::Literal(crate::java_ir::Literal::String("x".into()))], "P"),
        &TypeEnv::new(), &symbols.symbols, &facts).unwrap();
    let mut updated = call.clone();
    updated.return_type = selected_result_read_type(&targeted, &method.return_type);
    updated.invocation = Some(Box::new(targeted));
    assert!(updated.invocation_is_consistent());
    let bindings = resolved_method_type_substitutions(&owner.type_params, method, &updated);
    assert_eq!(bindings.get(result_binder), Some(&JavaType::Wildcard(None)));
    assert_eq!(updated.arg_target_types, before.argument_targets);
    assert_eq!(updated.arg_coercions, before.argument_coercions);
}
