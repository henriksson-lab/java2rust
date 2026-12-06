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


#[test]
fn native_string_charset_constructor_plans_select_exact_short_and_qualified_provider() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let owner = crate::parser::parse_type("java.lang.String");
    for charset in ["Charset", "java.nio.charset.Charset"] {
        for nullable in [false, true] {
            let mut types = TypeEnv::new();
            types.insert_local("bytes", crate::parser::parse_type("byte[]"));
            let ty = crate::parser::parse_type(charset);
            types.insert_local("codec", if nullable { crate::types::nullable_java_type(ty) } else { ty });
            for (args, expected) in [
                (vec![crate::parser::parse_expr("bytes"), crate::parser::parse_expr("codec")], NativeStringNewTarget::FromBytesWithCharset),
                (vec![crate::parser::parse_expr("bytes"), crate::parser::parse_expr("0"), crate::parser::parse_expr("1"), crate::parser::parse_expr("codec")], NativeStringNewTarget::FromByteRangeWithCharset),
            ] {
                assert_eq!(plan_native_string_constructor(&owner, args.len(), Some((&args, &types)), &facts), Some(expected));
            }
        }
    }
}

#[test]
fn native_string_charset_constructor_plans_reject_foreign_source_binder_and_replacement_backends() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let owner = crate::parser::parse_type("java.lang.String");
    let args = vec![crate::parser::parse_expr("bytes"), crate::parser::parse_expr("codec")];
    let mut native = TypeEnv::new();
    native.insert_local("bytes", crate::parser::parse_type("byte[]"));
    native.insert_local("codec", crate::parser::parse_type("Charset"));
    let selected = |types: &TypeEnv, facts: &FactSet| plan_native_string_constructor(&owner, 2, Some((&args, types)), facts).is_some();
    assert!(selected(&native, &facts));
    for ty in [crate::parser::parse_type("foreign.Charset"), JavaType::Unknown("Charset".into()), crate::parser::parse_type("Charset<Object>")] {
        let mut types = native.clone(); types.insert_local("codec", ty);
        assert!(!selected(&types, &facts));
    }
    let mut binder = native.clone(); binder.insert_type_param_declaration("Charset", None);
    assert!(!selected(&binder, &facts));
    let mut alias = native.clone(); alias.insert_static_type_alias("Charset", "foreign.Charset");
    assert!(!selected(&alias, &facts));
    let parsed = crate::parser::parse_java_source("class Charset {} class Known extends Charset {}");
    let mut source = facts.clone(); source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!selected(&native, &source));
    let mut known = native.clone(); known.insert_local("codec", crate::parser::parse_type("Known"));
    assert!(!selected(&known, &source));
    for mapped_owner in ["Charset", "java.nio.charset.Charset"] {
        let mut mapped = facts.clone();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: mapped_owner.into(), rust_type_name: "JavaNioCharsetCharset".into(),
            reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(!selected(&native, &mapped), "same physical Rust spelling: {mapped_owner}");
    }
    let mut qualified = native.clone(); qualified.insert_local("codec", crate::parser::parse_type("java.nio.charset.Charset"));
    let mut prefix = qualified.clone(); prefix.insert_local("java", crate::parser::parse_type("Object"));
    // A VALUE local does not change codec's independently selected TYPE.
    assert!(selected(&prefix, &facts));
    let mut type_prefix = qualified.clone(); type_prefix.insert_type_param_declaration("java", None);
    assert!(!selected(&type_prefix, &facts), "an unresolved qualified TYPE prefix cannot borrow the native provider");
    assert!(selected(&qualified, &facts));
    let mut replaced_string = facts.clone();
    replaced_string.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.String".into(), rust_type_name: "JavaString".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(!selected(&qualified, &replaced_string));
    let mut wrong_array = qualified; wrong_array.insert_local("bytes", crate::parser::parse_type("int[]"));
    assert!(!selected(&wrong_array, &facts));
}

#[test]
fn owned_resolved_charset_getter_keeps_native_string_array_constructor_and_retained_array() {
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let source = r#"
        import java.nio.charset.*;
        public class QualifiedCharsetStringCtorProbe {
            Charset selected;
            Charset getCharset() { return selected; }
            String direct(byte[] bytes) {
                Object retained = bytes;
                String text = new String(bytes, getCharset());
                if (retained != bytes) throw new IllegalStateException();
                return text;
            }
            String range(byte[] bytes) { return new String(bytes, 0, bytes.length, getCharset()); }
        }
    "#;
    let root = std::env::temp_dir().join(format!("qualified-charset-string-ctor-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let _cleanup = Cleanup(root.clone());
    let path = root.join("QualifiedCharsetStringCtorProbe.java");
    std::fs::write(&path, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME").map(Into::into).unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut prepared = parsed.program.clone();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut prepared, source)], Some(OriginalTypeContextBinding { context: &context, units: &identities }),
    ).unwrap();
    assert!(crate::prepare_program_after_parse(&mut prepared, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut prepared]);
    crate::resolve::normalize_native_optional_units(&mut [&mut prepared]);
    let replay = receipt.seal_prepared(&prepared, &[&prepared], PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&prepared, replay).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &prepared, crate::diagnostics::DiagnosticBag::new(), &symbols, &facts,
    );
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let mut getters = 0;
    crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
        if let Expr::Call { name, resolved: Some(call), .. } = expr {
            if name == "getCharset" || name == "get_charset" {
                assert_eq!(crate::types::without_nullable(&call.return_type), &crate::parser::parse_type("java.nio.charset.Charset"));
                getters += 1;
            }
        }
    });
    assert_eq!(getters, 2, "actual resolver getter result supplies the qualified CLASS type");
    let translated = crate::translate_source_with_facts_and_original_type_context(source, &facts,
        crate::OriginalTypeSelectionBinding { context: &context, units: &identities });
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = &translated.rust[translated.rust.find("impl QualifiedCharsetStringCtorProbe {").expect("actual SOURCE owner")..];
    for (name, helper) in [("direct", "java_string_from_byte_array_with_charset_result"), ("range", "java_string_from_byte_array_range_with_charset_result")] {
        let method = &owner[owner.find(&format!("fn {name}(")).expect("actual SOURCE method")..];
        let start = method.find('{').unwrap(); let mut depth = 1; let mut end = None;
        for (i,c) in method[start+1..].char_indices() {
            if c == '{' { depth += 1; } if c == '}' { depth -= 1; }
            if depth == 0 { end = Some(start+i+2); break; }
        }
        let body = &method[..end.unwrap()];
        assert!(body.contains(helper) && body.contains("__java_string_array"), "{body}");
        assert!(!body.contains("JavaLangString::") && !body.contains("compile_error!"), "{body}");
        if name == "direct" {
            let stage = &body[body.find("let __java_string_array").expect("ordered array staging")..];
            let initializer = stage.split(';').next().unwrap();
            assert!(initializer.contains("Clone>::clone") || initializer.contains("Clone::clone"), "retain existing array root in its own constructor staging: {initializer}");
        }
    }
    environment.validate_unchanged().unwrap();
}
