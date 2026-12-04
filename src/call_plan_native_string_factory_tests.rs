use super::*;

#[test]
fn native_string_byte_factories_publish_header_results_for_both_original_overloads() {
    let receiver = Expr::Var("text".into(), Default::default());
    let mut types = TypeEnv::new();
    types.insert_local("text", crate::parser::parse_type("java.lang.String"));
    types.insert_local(
        "charset",
        crate::parser::parse_type("java.nio.charset.Charset"),
    );
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for args in [
        vec![],
        vec![Expr::Var("charset".into(), Default::default())],
    ] {
        let CallExprPlan::Target(target @ CallTargetPlan::NativeJavaInstance { .. }) =
            plan_call_expr(Some(&receiver), "getBytes", &args, None, &facts, &types)
        else {
            panic!("the qualified original native producer must own this call");
        };
        let shape = native_java_call_lowered_type(&target)
            .unwrap()
            .into_slot_shape();
        assert_eq!(
            shape.java_ty,
            JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte)))
        );
        assert_eq!(
            shape.native_allocation,
            crate::storage_strategy::StoragePlacement::new(true, true, true)
        );
        assert_eq!(
            intrinsic_call_result_abi(&target),
            Some(if args.is_empty() {
                ResultAbi::Plain
            } else {
                ResultAbi::ResultWrapped
            })
        );
        let rendered = crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(
            &shape, &facts,
        ));
        assert_eq!(rendered, "std::sync::Arc<std::sync::Mutex<Vec<i8>>>");
    }
}

#[test]
fn qualified_string_factory_contracts_are_exact_and_do_not_escape_to_source_or_mapped_owners() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for owner in ["String", "java.lang.String"] {
        for spelling in ["getBytes", "get_bytes"] {
            for arity in [0, 1] {
                let contract = facts
                    .native_return_allocation_for(owner, spelling, arity)
                    .expect("the exact qualified ABI must seed native producer layout");
                assert_eq!(
                    contract.allocations,
                    vec![(
                        vec![],
                        crate::storage_strategy::StoragePlacement::new(true, true, true)
                    )]
                );
            }
        }
    }
    assert!(
        facts
            .native_return_allocation_for("foreign.String", "getBytes", 1)
            .is_none()
    );
    let mut source = facts.clone();
    source
        .type_capability_overrides
        .push(crate::facts::TypeCapabilityOverride {
            type_name: "java.lang.String".into(),
            copy: None,
            clone: None,
            string_like: None,
            sequence_like: None,
            implements: vec![],
            extends: None,
            final_type: None,
            object_safe_trait: None,
            provenance: crate::facts::FactProvenance::ParsedSource,
        });
    assert!(
        source
            .native_return_allocation_for("java.lang.String", "getBytes", 1)
            .is_none()
    );
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut backend = facts.clone();
        backend.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.String".into(),
                rust_type_name: "ForeignString".into(),
                reference_identity_method: None,
                provenance,
            },
        );
        for owner in ["String", "java.lang.String"] {
            for arity in [0, 1] {
                assert!(backend.native_return_allocation_for(owner, "getBytes", arity).is_none());
            }
        }
    }
    let mut mapped = facts;
    let mut replacement = mapped
        .facade_abi_for_external_method("java.lang.String", "getBytes", 1)
        .unwrap()
        .clone();
    replacement.provenance = crate::facts::FactProvenance::UserOverride;
    replacement.rust_path = "ForeignString::get_bytes".into();
    mapped.facade_abi_facts.push(replacement);
    assert!(
        mapped
            .native_return_allocation_for("java.lang.String", "getBytes", 1)
            .is_none()
    );
}
