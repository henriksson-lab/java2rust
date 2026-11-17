use super::*;

#[test]
fn selected_retained_list_sort_stages_header_and_checks_after_comparator_creation() {
    let output = crate::translate_source(r#"import java.util.List; import java.util.ArrayList;
        import java.util.Collections; import java.util.Comparator;
        class RetainedSortOwner {
            static List<Integer> values = new ArrayList<Integer>();
            static Comparator<Integer> compare() { return null; }
            static void sorted() { Collections.sort(values, compare()); }
        }"#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let mut bodies = Vec::new();
    let mut rest = output.rust.as_str();
    while let Some(start) = rest.find("impl RetainedSortOwner") {
        rest = &rest[start..];
        let open = rest.find('{').unwrap();
        let mut depth = 1; let mut end = open + 1;
        for (index, byte) in rest.as_bytes().iter().enumerate().skip(open + 1) {
            if *byte == b'{' { depth += 1; } else if *byte == b'}' { depth -= 1; }
            if depth == 0 { end = index; break; }
        }
        let block = &rest[open..end];
        if let Some(method) = block.find("fn sorted(") { bodies.push(block[method..].to_string()); }
        rest = &rest[end + 1..];
    }
    assert_eq!(bodies.len(), 1, "actual SOURCE owner method");
    let body = &bodies[0];
    let capture = body.find("let __java_sort_source").expect(body);
    let compare = body.find("let mut __java_sort_comparator").expect(body);
    let invoke = body.find("java_native_collection_sort_by_result").expect(body);
    assert!(capture < compare && compare < invoke, "{body}");
    assert!(!body[capture..invoke].contains("borrow_mut()"), "no payload guard spans comparator creation: {body}");
}

#[test]
fn actual_constructor_policy_survives_list_aliases_without_runtime_name_guessing() {
    let output = crate::translate_source(r#"import java.util.List; import java.util.ArrayList; import java.util.LinkedList;
        class SortBirthOwner {
            static List<Integer> array = new ArrayList<Integer>();
            static List<Integer> linked = new LinkedList<Integer>();
        }"#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    assert!(output.rust.contains("JavaNativeListSortPolicy::ArrayList"), "{}", output.rust);
    assert!(output.rust.contains("JavaNativeListSortPolicy::DefaultList"), "{}", output.rust);
}

#[test]
fn selected_provider_keeps_its_sort_operation_and_source_utility_body_is_not_rewritten() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.facade_abi_facts.push(crate::facts::FacadeAbiFact {
        key: crate::facts::CallableKey::method("java.util.List", "sort", crate::facts::Staticness::Unknown, 1),
        rust_path: "provider::sort".into(), receiver: crate::facts::ReceiverAbi::BorrowedSelf,
        args: vec![crate::facts::FacadeSlot::Owned], return_slot: crate::facts::FacadeSlot::Owned,
        result: crate::facts::ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    let ctx = super::tests::lower_test_ctx_with_facts(facts);
    let mut env = ShapeEnv::new();
    let mut shape = RustSlotShape::for_storage(JavaType::Named { name: "java.util.List".into(), args: vec![JavaType::Primitive(PrimitiveType::Int)] });
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true,true,false);
    env.insert_local_shape("values", shape);
    let expr = crate::parser::parse_expr("values.sort(null)");
    assert!(lower_planned_call_expr_stmt(&expr, &env, false, ctx).is_none(), "the selected replacement remains an ordinary provider call");
    let output = crate::translate_source(r#"class Collections { static int calls;
        static void sort(int[] values, Object compare) { calls++; } }
        class SourceSortOwner { static void sorted(int[] values) { Collections.sort(values, null); } }"#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let owner = output.rust.split("impl SourceSortOwner").nth(1).expect("actual SOURCE owner");
    assert!(!owner.contains("java_native_collection_sort_by_result("), "{owner}");
    assert!(owner.contains("Collections::sort("), "the SOURCE operation is executed normally: {owner}");
}

#[test]
fn nullable_array_storage_keeps_original_comparator_selection_and_checked_call_abi() {
    let output = crate::translate_source(r#"import java.util.List; import java.util.Arrays;
        class NullableSortOwner {
            static class Item { int value; }
            static int compare(Item left, Item right) { throw new IllegalArgumentException("sentinel"); }
            static void sorted() {
                Item[] array = new Item[] { new Item(), new Item() };
                List<Item> values = Arrays.asList(array);
                values.sort(NullableSortOwner::compare);
            }
        }"#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let mut bodies = Vec::new();
    let mut rest = output.rust.as_str();
    while let Some(start) = rest.find("impl NullableSortOwner") {
        rest = &rest[start..];
        let open = rest.find('{').unwrap(); let mut depth = 1; let mut end = open + 1;
        for (index, byte) in rest.as_bytes().iter().enumerate().skip(open + 1) {
            if *byte == b'{' { depth += 1; } else if *byte == b'}' { depth -= 1; }
            if depth == 0 { end = index; break; }
        }
        let block = &rest[open..end];
        if let Some(method) = block.find("fn sorted(") { bodies.push(block[method..].to_string()); }
        rest = &rest[end + 1..];
    }
    assert_eq!(bodies.len(),1,"actual SOURCE owner method");
    let body=&bodies[0];
    assert!(body.contains("java_native_collection_sort_by_result"),"{body}");
    assert!(body.contains("__java_static_reference_arg_0"),"the actual SOURCE selection must drive ordinary call adaptation: {body}");
    assert!(body.contains("Option<"),"array storage retains its physical null shell: {body}");
    assert!(!body.contains("match NullableSortOwner::compare"),"a raw function pointer would lose argument and checked result contracts: {body}");
    assert!(!body.contains("Ok(__java_callback("),"do not wrap an unknown pointer's Result a second time: {body}");
}

#[test]
fn boxed_sort_copy_uses_original_default_numeric_header_not_payload_or_provider_spelling() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let ctx=super::tests::lower_test_ctx_with_facts(facts.clone());
    let java=crate::parser::parse_type("java.lang.Integer");
    let actual=RustSlotShape::for_storage(java.clone());
    assert_eq!(captured_assignment_numeric_header(&actual,ctx),Some(PrimitiveType::Int));
    let nullable=RustSlotShape::for_storage(JavaType::Nullable(Box::new(java)));
    assert_eq!(captured_assignment_numeric_header(&nullable,ctx),Some(PrimitiveType::Int));
    let mut forged=actual.clone();forged.nominal_java_ty=Some(crate::parser::parse_type("source.Integer"));
    assert!(captured_assignment_numeric_header(&forged,ctx).is_none());
    forged=actual.clone();forged.view=ViewShape::ErasedObjectView;
    assert!(captured_assignment_numeric_header(&forged,ctx).is_none());
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.lang.Integer".into(),rust_type_name:"JavaBoxedInteger".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    let replaced=super::tests::lower_test_ctx_with_facts(facts);
    assert!(captured_assignment_numeric_header(&actual,replaced).is_none(),"same Rust name is not an original header-copy certificate");
}
