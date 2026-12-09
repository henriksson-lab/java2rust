//! Original METHOD-selected native Throwable text. These logical annotations
//! grant no current-body, owning-header, executable endpoint or backend ABI.
use super::*;
use crate::native_throwable_text_operation::NativeThrowableTextSlot;
use crate::original_java_authority::{
    InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};

pub(crate) fn selected_operation(
    original: &PreparedOriginalMethodSelection,
    facts: &FactSet,
) -> Option<(NativeThrowableTextSlot, bool)> {
    let slot = NativeThrowableTextSlot::from_java_name(original.java_name())?;
    if original.original_site().original_name() != slot.java_name()
        || original.context() != original.original_site().executable_context()
        || original.target_origin() != "CLASS"
        || original.target_module() != "java.base"
        || original.target_binary_owner() != "java.lang.Throwable"
        || original.target_source_declaration().is_some()
        || original.target_source_owner().is_some()
        || original.declared_erasure_descriptor() != "()Ljava/lang/String;"
        || original.instantiated_descriptor() != "()Ljava/lang/String;"
        || original.invocation_result_descriptor() != "Ljava/lang/String;"
        || !original.argument_descriptors().is_empty()
        || original.declared_varargs()
        || !original
            .modifiers()
            .iter()
            .any(|modifier| modifier == "PUBLIC")
        || original
            .modifiers()
            .iter()
            .any(|modifier| matches!(modifier.as_str(), "STATIC" | "ABSTRACT"))
        || !slot.default_native_backend(facts)
    {
        return None;
    }
    let lexical = match (original.invocation_mode(), original.receiver_role()) {
        (InvocationMode::Special, ReceiverRole::Super) if original.receiver_span().is_some() => {
            true
        }
        (InvocationMode::Virtual, ReceiverRole::Expression)
            if original.receiver_span().is_some() =>
        {
            false
        }
        (InvocationMode::Virtual, ReceiverRole::None) if original.receiver_span().is_none() => {
            false
        }
        _ => return None,
    };
    Some((slot, lexical))
}

pub(super) fn resolve(
    origin: &crate::original_java_authority::CallExprOrigin,
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    explicit: &[JavaType],
    lexical: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    let site = origin.original_site()?;
    if site.original_name() != name || !args.is_empty() || !explicit.is_empty() {
        return None;
    }
    let prepared = symbols.original_method_selection_replay.as_ref()?;
    let original = prepared
        .method_selections()?
        .selection_for_call_snapshot(site)
        .ok()??;
    let owner = symbols.current_unique_original_owner(lexical)?;
    use crate::original_java_authority::OriginalExecutableContext;
    let in_owner = match original.context() {
        OriginalExecutableContext::NamedCallable(declaration) => {
            declaration.is_direct_method_of(owner) || declaration.is_direct_constructor_of(owner)
        }
        OriginalExecutableContext::FieldInitializer { field, .. } => {
            field.is_direct_field_of(owner)
        }
        OriginalExecutableContext::InitializerBlock {
            owner: original_owner,
            ..
        } => original_owner == owner,
    };
    if !in_owner {
        return None;
    }
    let (slot, special) = selected_operation(original, facts)?;
    if match original.receiver_role() {
        ReceiverRole::Super => !special || !matches!(receiver, Some(Expr::Super)),
        ReceiverRole::None => receiver.is_some(),
        ReceiverRole::Expression => {
            !matches!(receiver, Some(value) if !matches!(value, Expr::Super))
        }
        ReceiverRole::Type => true,
    } {
        return None;
    }
    let native = MethodSymbol {
        inherited_contract: false,
        original_declaration: None,
        declaring_type: "java.lang.Throwable".into(),
        owner_type_params: vec![],
        owner_type_param_bounds: vec![],
        method_type_params: vec![],
        method_type_param_bounds: vec![],
        java_name: slot.java_name().into(),
        rust_name: slot.rust_name().into(),
        params: vec![],
        return_type: string_type(),
        is_static: false,
        declared_throws: vec![],
    };
    let (_, receipt) = invocation::methods_with_target(
        &[&native],
        &[],
        symbols,
        facts,
        None,
        env,
        explicit,
        Some((args, lexical)),
        None,
    )
    .ok()??;
    Some(ResolvedCall {
        invocation: Some(Box::new(receipt)),
        type_args: vec![],
        declaring_type: native.declaring_type,
        rust_name: native.rust_name,
        kind: CallKind::Instance,
        return_type: native.return_type,
        arg_target_types: vec![],
        arg_coercions: vec![],
    })
}

fn string_type() -> JavaType {
    JavaType::Named {
        name: "java.lang.String".into(),
        args: vec![],
    }
}

/// Conservative planning only: this finite annotation is not current-body or
/// original METHOD authority. Executable lowering must independently rejoin
/// its authenticated original selection and actual emitted owning endpoints.
pub(crate) fn resolved_operation(
    expr: &Expr,
    facts: &FactSet,
) -> Option<(NativeThrowableTextSlot, bool)> {
    let Expr::Call {
        origin,
        receiver,
        name,
        args,
        type_args,
        resolved: Some(call),
        ..
    } = expr
    else {
        return None;
    };
    let slot = NativeThrowableTextSlot::from_java_name(name)?;
    if origin.original_site()?.original_name() != name
        || !args.is_empty()
        || !type_args.is_empty()
        || !call.type_args.is_empty()
        || call.kind != CallKind::Instance
        || call.declaring_type != "java.lang.Throwable"
        || call.rust_name != slot.rust_name()
        || call.return_type != string_type()
        || !call.arg_target_types.is_empty()
        || !call.arg_coercions.is_empty()
        || !call.invocation_is_consistent()
        || !slot.default_native_backend(facts)
    {
        return None;
    }
    let receipt = call.invocation.as_ref()?;
    let declaration = &receipt.declaration;
    if !receipt.structurally_valid()
        || !receipt.pending_poly_arguments.is_empty()
        || declaration.declaring_type != "java.lang.Throwable"
        || declaration.java_name != slot.java_name()
        || declaration.rust_name != slot.rust_name()
        || !declaration.declared_params.is_empty()
        || !declaration.owner_type_params.is_empty()
        || !declaration.type_params.is_empty()
        || !declaration.owner_type_param_bounds.is_empty()
        || !declaration.type_param_bounds.is_empty()
        || !receipt.owner_substitutions.is_empty()
        || !receipt.substitutions.is_empty()
        || !receipt.generic_argument_indices.is_empty()
        || !receipt.inference_witnesses.is_empty()
        || receipt.capture.is_some()
        || !matches!(receipt.layout, crate::java_ir::InvocationLayout::Fixed)
        || receipt.phase != crate::java_ir::InvocationPhase::StrictFixed
        || !receipt.instantiated_params.is_empty()
        || !receipt.argument_targets.is_empty()
    {
        return None;
    }
    Some((slot, matches!(receiver.as_deref(), Some(Expr::Super))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};

    const SOURCE: &str = r#"
        class Base extends Exception { public String getMessage(){return "source";} }
        class P extends Base {
            String lexical(){return super.toString();}
            String source(){return super.getMessage();}
            String implicit(){return getLocalizedMessage();}
            String explicit(){return this.getLocalizedMessage();}
            static String parameter(Throwable value){return value.getMessage();}
        }
    "#;
    fn prepared() -> (std::path::PathBuf, Program, FactSet, SourceSymbols) {
        let root = std::env::temp_dir().join(format!(
            "resolve-native-throwable-text-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("P.java");
        std::fs::write(&path, SOURCE).unwrap();
        let original = Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: std::env::var_os("JAVA_HOME")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            })
            .unwrap(),
        );
        let mut parsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        let context = original
            .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
            .unwrap();
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, SOURCE)], Some(OriginalTypeContextBinding {
                context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            })).unwrap();
        assert!(crate::prepare_program_after_parse(&mut parsed.program, SOURCE).is_empty());
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        normalize_native_optional_units(&mut [&mut parsed.program]);
        let replay = receipt
            .seal_prepared(
                &parsed.program,
                &[&parsed.program],
                PreparedNamespaceMerge::PrimaryInput,
            )
            .unwrap();
        let symbols =
            source_symbols_from_prepared_original_types(replay.namespace(), replay.clone())
                .unwrap();
        let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = resolve_prepared_program_with_source_symbols_and_facts(
            replay.namespace(),
            crate::diagnostics::DiagnosticBag::new(),
            &symbols,
            &facts,
        );
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        (root, resolved.program, facts, symbols)
    }
    fn call<'a>(program: &'a Program, name: &str) -> &'a Expr {
        let p = program.types.iter().find(|ty| ty.name == "P").unwrap();
        let method = p
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("return call")
        };
        expr
    }
    #[test]
    fn original_native_throwable_text_resolution_preserves_lexical_virtual_and_source_selection() {
        let (root, program, facts, symbols) = prepared();
        for (method, slot, lexical) in [
            ("lexical", NativeThrowableTextSlot::ToString, true),
            (
                "implicit",
                NativeThrowableTextSlot::GetLocalizedMessage,
                false,
            ),
            (
                "explicit",
                NativeThrowableTextSlot::GetLocalizedMessage,
                false,
            ),
            ("parameter", NativeThrowableTextSlot::GetMessage, false),
        ] {
            let expr = call(&program, method);
            let Expr::Call {
                origin,
                resolved: Some(resolved),
                ..
            } = expr
            else {
                panic!("resolved {method}")
            };
            let row = symbols
                .prepared_original_types()
                .unwrap()
                .method_selections()
                .unwrap()
                .selection_for_call_snapshot(origin.original_site().unwrap())
                .unwrap()
                .unwrap();
            assert_eq!(
                selected_operation(row, &facts),
                Some((slot, lexical)),
                "{method}"
            );
            assert_eq!(
                resolved_operation(expr, &facts),
                Some((slot, lexical)),
                "{method}: {resolved:?}"
            );
            assert_eq!(resolved.declaring_type, "java.lang.Throwable");
        }
        let source = call(&program, "source");
        let Expr::Call { origin, .. } = source else {
            panic!("source call")
        };
        let row = symbols
            .prepared_original_types()
            .unwrap()
            .method_selections()
            .unwrap()
            .selection_for_call_snapshot(origin.original_site().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(row.target_origin(), "SOURCE_DECLARED");
        assert!(selected_operation(row, &facts).is_none());
        assert!(resolved_operation(source, &facts).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_throwable_text_logical_annotation_requires_origin_exact_receipt_and_backend() {
        let (root, program, facts, _) = prepared();
        let expr = call(&program, "lexical");
        assert!(resolved_operation(expr, &facts).is_some());
        let mut missing = expr.clone();
        let Expr::Call { origin, .. } = &mut missing else {
            unreachable!()
        };
        *origin = Default::default();
        assert!(resolved_operation(&missing, &facts).is_none());
        let mut wrong = expr.clone();
        let Expr::Call {
            resolved: Some(selected),
            ..
        } = &mut wrong
        else {
            unreachable!()
        };
        selected.declaring_type = "java.lang.Object".into();
        assert!(resolved_operation(&wrong, &facts).is_none());
        let mut mapped = facts.clone();
        mapped
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("java.lang.Throwable".into()),
                method_name: "toString".into(),
                arg_count: Some(0),
                returns_result: true,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(resolved_operation(expr, &mapped).is_none());
        // Raw symbol construction cannot acquire an original METHOD lease.
        assert!(
            source_symbols_from_program(&program)
                .symbols
                .original_method_selection_replay
                .is_none()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
