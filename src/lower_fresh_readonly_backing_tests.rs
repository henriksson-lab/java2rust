use super::*;

fn shape(name: &str, shared: bool, sync: bool) -> RustSlotShape {
    let mut shape = RustSlotShape::for_storage(crate::parser::parse_type(name));
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(shared, true, sync);
    shape
}

#[test]
fn fresh_selected_native_constructor_gets_backing_birth_without_promoting_existing_values() {
    let ctx = super::tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let env = ShapeEnv::new();
    let source = crate::parser::parse_expr("new java.util.ArrayList<java.lang.Integer>()");
    let actual = shape("java.util.ArrayList<java.lang.Integer>", false, false);
    let target = shape("java.util.List<java.lang.Integer>", true, false);
    let birth = fresh_unmodifiable_native_backing_shape(&source, &actual, &target, &env, ctx)
        .expect("selected original constructor can establish its own backing before birth");
    assert_eq!(birth.native_allocation, target.native_allocation);
    assert_eq!(native_collection_child_result_shape(&birth, 0, ctx), native_collection_child_result_shape(&target, 0, ctx));
    assert_eq!(birth.nominal_java_type(), &crate::parser::parse_type("java.util.ArrayList<java.lang.Integer>"));
    assert!(fresh_unmodifiable_native_backing_shape(&crate::parser::parse_expr("existing"), &actual, &target, &env, ctx).is_none());
    let local = shape("java.util.ArrayList<java.lang.Integer>", true, false);
    let sync = shape("java.util.List<java.lang.Integer>", true, true);
    assert!(fresh_unmodifiable_native_backing_shape(&source, &local, &sync, &env, ctx).is_none(), "no existing Local-to-Sync upgrade");
}

#[test]
fn source_or_provider_constructor_never_receives_native_backing_birth_from_rust_spelling() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.util.ArrayList".into(), rust_type_name: "JavaNativeCollection".into(), reference_identity_method: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    let ctx = super::tests::lower_test_ctx_with_facts(facts);
    let env = ShapeEnv::new();
    let actual = shape("java.util.ArrayList<java.lang.Integer>", false, false);
    let target = shape("java.util.List<java.lang.Integer>", true, false);
    assert!(fresh_unmodifiable_native_backing_shape(&crate::parser::parse_expr("new java.util.ArrayList<java.lang.Integer>()"), &actual, &target, &env, ctx).is_none());
    let default = super::tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    assert!(fresh_unmodifiable_native_backing_shape(&crate::parser::parse_expr("new source.ArrayList<java.lang.Integer>()"), &actual, &target, &env, default).is_none());
    assert!(fresh_unmodifiable_native_backing_shape(&crate::parser::parse_expr("new java.util.ArrayList<java.lang.Integer>() {}"), &actual, &target, &env, default).is_none());
}

// Locate the actual SOURCE inherent owner before inspecting its method. The
// method may carry generics/lifetimes and does not have to be public.
fn owner_method<'a>(rust: &'a str, owner: &str, method: &str) -> &'a str {
    let marker = format!("impl {owner}");
    let mut remaining = rust;
    let mut found = Vec::new();
    while let Some(start) = remaining.find(&marker) {
        let block = &remaining[start..];
        let open = block.find('{').unwrap();
        let mut depth = 1;
        let mut end = open + 1;
        for (index, byte) in block.bytes().enumerate().skip(open + 1) {
            if byte == b'{' { depth += 1; } else if byte == b'}' { depth -= 1; }
            if depth == 0 { end = index; break; }
        }
        let content = &block[open..end];
        let marker = format!("fn {method}");
        if let Some(at) = content.find(&marker) {
            let suffix = &content[at + marker.len()..];
            if suffix.starts_with('(') || suffix.starts_with('<') { found.push(&content[at..]); }
        }
        remaining = &block[end + 1..];
    }
    assert_eq!(found.len(), 1, "exact SOURCE owner/method {owner}.{method}");
    found[0]
}

#[test]
fn inline_readonly_factory_keeps_real_wrapper_and_constructor_effect_once() {
    for constructor in ["new ArrayList<Integer>(capacity())", "new ArrayList<Integer>()"] {
        let source = format!(r#"import java.util.List; import java.util.ArrayList; import java.util.Collections;
            class FreshReadonlyOwner {{
                static int calls;
                static int capacity() {{ calls++; return 0; }}
                static void check() {{
                    List<Integer> readonly = Collections.unmodifiableList({constructor});
                    readonly.sort((left, right) -> {{ throw new IllegalStateException("must not run"); }});
                }}
            }}"#);
        let output = crate::translate_source(&source);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let body = owner_method(&output.rust, "FreshReadonlyOwner", "check");
        assert!(body.contains("unmodifiable_from_local_collection"), "real readonly wrapper must survive: {body}");
        assert!(body.contains("JavaNativeListSortPolicy::ArrayList"), "backing has its own constructor policy: {body}");
        assert!(body.contains("java_native_collection_sort_by_result"), "readonly operation uses policy-aware kernel: {body}");
        if constructor.contains("capacity") { assert_eq!(body.matches("::capacity(").count(), 1, "constructor argument evaluated once: {body}"); }
    }
}

#[test]
fn unproved_widening_is_explicit_instead_of_erasing_readonly_policy() {
    let output = crate::translate_source(r#"import java.util.List; import java.util.ArrayList; import java.util.Collections;
        class WidenedReadonlyOwner { static List<Object> values = Collections.unmodifiableList(new ArrayList<String>()); }"#);
    assert!(output.rust.contains("selected retained readonly collection requires a proven original backing domain and exact child representation"), "{}", output.rust);
}
