use super::*;

fn setup(value: JavaType) -> (ShapeEnv, FactSet) {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let mut env = ShapeEnv::new();
    let mut map = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.Map".into(), args: vec![JavaType::String, value.clone()],
    });
    map.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    env.insert_local_shape("values", map);
    env.insert_local_shape("key", RustSlotShape::for_storage(JavaType::String));
    env.insert_local_shape("fallback", RustSlotShape::for_storage(value));
    (env, facts)
}

#[test]
fn eager_default_is_staged_before_lookup_and_present_null_is_not_flattened() {
    let (env, facts) = setup(crate::types::nullable_java_type(JavaType::String));
    let expr = crate::parser::parse_expr("values.getOrDefault(key, fallback)");
    let ctx = tests::lower_test_ctx_with_facts(facts);
    let (value, actual) = lower_map_get_or_default_with_actual(&expr, &env, ctx, &ExprRefinements::default()).expect("selected native map reader");
    let rust = emit::emit_expr(&value);
    assert!(rust.find("fallback").expect(&rust) < rust.find(".get_query(").expect(&rust), "{rust}");
    assert!(rust.contains(".map(|__java_map_stored|") && rust.contains(".unwrap_or("), "{rust}");
    assert!(!rust.contains(".flatten(") && !rust.contains(".cloned("), "{rust}");
    assert!(actual.optional_element_type().is_some());
    assert_eq!(value.recorded_slot_shape(), Some(&actual));
}

#[test]
fn nullable_receiver_header_outlives_lookup_guard_after_eager_default() {
    let (mut env, facts) = setup(crate::types::nullable_java_type(JavaType::String));
    let mut receiver = env.local_shape("values").unwrap().clone();
    receiver.java_ty = crate::types::nullable_java_type(receiver.java_ty);
    env.insert_local_shape("values", receiver);
    let expr = crate::parser::parse_expr("values.getOrDefault(key, fallback)");
    let ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..tests::lower_test_ctx_with_facts(facts) };
    let (value, _) = lower_map_get_or_default_with_actual(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
    let rust = emit::emit_expr(&value);
    let fallback = rust.find("fallback").expect(&rust);
    let checked_owner = rust.find("let __java_map_checked_owner").expect(&rust);
    let guard = rust.find("let __java_map_guard").expect(&rust);
    assert!(fallback < checked_owner && checked_owner < guard, "Java default precedes NPE; owning header precedes guard: {rust}");
    assert!(rust.contains("NullPointerException"), "{rust}");
    assert!(!rust.contains("?.borrow(") && !rust.contains("?.lock("), "guard must borrow a named owner: {rust}");
}

#[test]
fn class_query_projects_token_without_payload_clone_bounds() {
    let (mut env, facts) = setup(JavaType::String);
    let key = crate::parser::parse_hierarchy_type("java.lang.Class<?>");
    let mut map = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.Map".into(), args: vec![key, JavaType::String],
    });
    map.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    env.insert_local_shape("values", map);
    env.insert_local_shape("type", RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.lang.Class<String>")));
    let expr = crate::parser::parse_expr("values.getOrDefault(type, fallback)");
    let (value, _) = lower_map_get_or_default_with_actual(&expr, &env, tests::lower_test_ctx_with_facts(facts), &ExprRefinements::default()).expect("selected Class query");
    let rust = emit::emit_expr(&value);
    assert!(rust.contains("from_token") && rust.contains(".get_query("), "{rust}");
    assert!(!rust.contains("compile_error!") && !rust.contains("try_downcast_clone"), "{rust}");
}

#[test]
fn missing_source_header_copy_proof_is_explicitly_unsupported() {
    let (env, facts) = setup(JavaType::Named { name: "UnprovenSource".into(), args: vec![] });
    let expr = crate::parser::parse_expr("values.getOrDefault(key, fallback)");
    let (value, _) = lower_map_get_or_default_with_actual(&expr, &env, tests::lower_test_ctx_with_facts(facts), &ExprRefinements::default()).unwrap();
    let rust = emit::emit_expr(&value);
    assert!(rust.contains("compile_error!") && rust.contains("original owning header-copy"), "{rust}");
    assert!(!rust.contains("clone_box") && !rust.contains(".cloned("), "{rust}");
}

#[test]
fn foreign_map_and_selected_backend_keep_their_operations() {
    let (env, facts) = setup(JavaType::String);
    let ctx = tests::lower_test_ctx_with_facts(facts.clone());
    assert!(!map_default_receiver_is_default(&JavaType::Named { name: "foreign.Map".into(), args: vec![] }, &env, ctx));
    let mut facts = facts;
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.util.Map".into(), rust_type_name: "CustomMap".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(!map_default_receiver_is_default(&JavaType::Named { name: "java.util.Map".into(), args: vec![] }, &env, tests::lower_test_ctx_with_facts(facts)));
}

#[test]
fn physical_publication_and_emission_share_stored_and_default_nullability() {
    for (stored, fallback) in [
        (crate::types::nullable_java_type(JavaType::String), JavaType::String),
        (JavaType::String, crate::types::nullable_java_type(JavaType::String)),
    ] {
        let (mut env, facts) = setup(stored);
        env.insert_local_shape("fallback", RustSlotShape::for_storage(fallback));
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let expr = crate::parser::parse_expr("values.getOrDefault(key, fallback)");
        let published = physical_call_value_shape(&expr, &env, ctx);
        let (value, actual) = lower_map_get_or_default_with_actual(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
        assert!(published.optional_element_type().is_some());
        assert_eq!(published, actual, "identity and slot consumers must see the same physical reader result");
        assert_eq!(value.recorded_slot_shape(), Some(&published));
        assert!(!emit::emit_expr(&value).contains(".flatten("));
    }
}

fn source_method<'a>(rust: &'a str, name: &str) -> &'a str {
    let owner = rust.split("impl MapResultConsumer {").nth(1).expect(rust);
    let start = owner.find(&format!("fn {name}")).expect(owner);
    let body = &owner[start..];
    let end = body[3..].find("fn ").map_or(body.len(), |index| index + 3);
    &body[..end]
}

#[test]
fn nullable_map_default_result_reaches_actual_source_identity_consumer() {
    let output = crate::translate_source("import java.util.*; class MapResultToken {int value; MapResultToken(int value){this.value=value;}} class MapResultConsumer {static Map<String,MapResultToken> values=new HashMap<>(); static MapResultToken fallback=new MapResultToken(7); static boolean same(){values.put(\"nil\",null);return values.getOrDefault(\"key\",fallback)==fallback;}}");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let body = source_method(&output.rust, "same");
    assert!(body.contains(".get_query(") && body.contains(".as_ref()"), "identity consumer must inspect the actual nullable header: {body}");
    assert!(!body.contains("ptr_eq(&{ let __java_map_default_receiver"), "an Option header cannot enter the required-header pointer operation: {body}");
}

#[test]
fn nullable_class_map_insert_retags_original_token_before_optional_wrapping() {
    let output = crate::translate_source("import java.util.*; class MapResultConsumer {static Map<Class<?>,String> values=new HashMap<>(); static void insert(){values.put(String.class,\"value\");values.put(null,\"nil\");}}");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let body = source_method(&output.rust, "insert");
    assert!(body.contains("JavaClass::<()>::from_token"), "actual Class<?> storage owns its marker even under a null shell: {body}");
    assert!(body.contains("Some(") && body.contains("None"), "preserve stored nullable Class key: {body}");
    assert!(!body.contains("Some(Some("), "retagging may not create another null shell: {body}");
}

#[test]
fn source_getter_map_default_result_reaches_nullable_identity_consumer() {
    let output = crate::translate_source("import java.util.*; class MapResultToken {int value; MapResultToken(int value){this.value=value;}} class MapResultConsumer {static Map<String,MapResultToken> values=new HashMap<>(); static MapResultToken fallback=new MapResultToken(7); static Map<String,MapResultToken> receiver(){return values;} static boolean same(){values.put(\"nil\",null);return receiver().getOrDefault(\"key\",fallback)==fallback;} }");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let body = source_method(&output.rust, "same");
    assert!(body.contains("::receiver()") && body.contains(".get_query("), "actual SOURCE getter must reach the native reader: {body}");
    assert!(body.contains(".as_ref()"), "identity must inspect the nullable stored header, including getter receivers: {body}");
    assert!(!body.contains("ptr_eq(&{ let __java_map_default_receiver"), "the emitted Option cannot enter a required Arc identity operation: {body}");
}
