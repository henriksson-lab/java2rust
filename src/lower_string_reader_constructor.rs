//! Checked nullable ingress for the selected existing StringReader runtime.
use super::*;

fn reader_owner(name: &str) -> bool { matches!(name, "StringReader" | "java.io.StringReader") }

/// The body-free standard constructor owns this operation. This predicate is
/// shared with unchecked-effect analysis; it is not a StringReader name alias.
pub(crate) fn selected_input<'a>(expr: &'a Expr, types: &crate::types::TypeEnv, facts: &FactSet) -> Option<&'a Expr> {
    let Expr::New { ty, args, resolved, body: None, qualifier: None, .. } = expr else { return None; };
    if !crate::call_plan::new_expression_is_plain(expr) { return None; }
    let [input] = args.as_slice() else { return None; };
    let JavaType::Named { name, args: type_args } = ty else { return None; };
    if !type_args.is_empty() || !reader_owner(name) { return None; }
    let selected = types.static_type_alias(name).unwrap_or(name);
    if !reader_owner(selected) || types.is_type_parameter_name(name)
        || types.is_type_parameter_name(name.split('.').next().unwrap_or(name))
        || types.local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
        || types.scoped_type_prefix_bindings().is_some_and(|scope|
            scope.is_source_owner(name) || scope.is_source_owner(selected)
                || matches!(scope.get(name.split('.').next().unwrap_or(name)), Some(None)))
    { return None; }
    if let Some(call) = resolved {
        let JavaType::Named { name, args } = &call.constructed_type else { return None; };
        if !reader_owner(name) || !args.is_empty() { return None; }
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let authoritative = |provenance| provenance != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(provenance) >= crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel);
    for owner in [name.as_str(), selected, "java.io.StringReader"] {
        if crate::call_plan::java_type_owner_is_parsed_source(owner, types, facts)
            || !effective.allows_platform_hierarchy_fallback(owner) { return None; }
    }
    for owner in [name.as_str(), selected, "StringReader", "java.io.StringReader"] {
        if effective.external_rust_crate_mapping_pack_for_type(owner).is_some()
            || effective.external_crate_rust_type_name_for(owner).is_some()
            || facts.external_crate_constructor_mapping_for(owner, 1).is_some_and(|row| authoritative(row.provenance))
            || facts.external_constructor_for(owner, &[JavaType::String]).is_some_and(|row| authoritative(row.provenance))
            || facts.facade_abi_for_call(&crate::facts::CallableKey::constructor(owner,
                vec![crate::facts::TypePattern::exact("java.lang.String")]), &[JavaType::String])
                .is_some_and(|row| authoritative(row.provenance))
        { return None; }
    }
    // The default constructor consumes the existing native String/text ABI.
    // A replacement String backend owns that ingress even for typed null.
    effective.native_jdk_string_owner(&JavaType::String)?;
    if matches!(input, Expr::Literal(Literal::Null)) { return Some(input); }
    let input_ty = crate::types::infer_expr_type(input, types);
    let required = crate::types::without_nullable(&input_ty);
    effective.native_jdk_string_owner(required)?;
    Some(input)
}

/// Certify the existing text runtime endpoint independently of the logical
/// constructor argument. Rendered Rust spelling alone is not native authority.
fn input_has_text_carrier(actual: &RustSlotShape, ctx: LowerCtx) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if crate::native_jdk_string::slot_owner(actual, &effective).is_none() { return false; }
    if native_string_materialization_has_header(actual, ctx) { return true; }
    let mut owning = actual.clone();
    owning.ownership = OwnershipShape::Owned;
    owning.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    // A whole Option header loan is different from Option<&JavaString>.
    // Owning completion copies the former once before checking Java null.
    if actual.borrow_target == crate::slot_shape::BorrowTarget::Carrier
        && matches!(actual.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow)
        && native_string_materialization_has_header(&owning, ctx)
    {
        let owned_type = rust_type_for_slot_with_facts_and_representations(&owning, ctx.facts, ctx.representations);
        let physical = rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
        if matches!(physical, RustType::Ref { mutable, inner, .. }
            if mutable == (actual.ownership == OwnershipShape::MutableBorrow) && *inner == owned_type)
        { return true; }
    }
    // The legacy native String backend is also an owning text endpoint; a
    // foreign/SOURCE Object mapped to Rust String failed slot_owner above.
    if let Some(inner) = owning.optional_element_type() { owning.java_ty = inner; }
    rust_type_for_slot_with_facts_and_representations(&owning, ctx.facts, ctx.representations)
        == RustType::Named("String".into())
}

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<(RustExpr, RustSlotShape)> {
    let input = selected_input(expr, env.type_env(), ctx.facts)?;
    let Expr::New { ty, resolved, .. } = expr else { return None; };
    let constructed = resolved.as_ref().map(|call|call.constructed_type.clone()).unwrap_or_else(||ty.clone());
    let mut produced = value_shape(constructed);
    produced.ownership = OwnershipShape::Owned;
    if rust_type_for_slot_with_facts_and_representations(&produced,ctx.facts,ctx.representations) != RustType::Named("StringReader".into()) { return None; }
    let actual = physical_call_value_shape(input,env,ctx);
    if !matches!(input, Expr::Literal(Literal::Null)) && !input_has_text_carrier(&actual, ctx) {
        return Some((crate::unsupported::compile_error_expr("selected StringReader input lacks a published native String text carrier"), produced));
    }
    let (value, nullable) = if matches!(input,Expr::Literal(Literal::Null)) {
        let shape = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String));
        (typed_none_for_slot(&Slot::Argument(shape),ctx)?,true)
    } else {
        let mut target = actual.clone();target.ownership=OwnershipShape::Owned;
        let value = lower_argument_for_explicit_slot(input,env,Slot::Argument(target),ctx);
        (value,actual.optional_element_type().is_some())
    };
    let checked = if nullable { unwrap_required_java_value(value,ctx) } else { value };
    let value = function_call_projection(RustExpr::path(["StringReader","new_1"]),vec![checked]);
    let _ = refinements; // Ordinary operand lowering carries its own checked completion.
    Some((RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(produced.clone()),value),produced))
}

#[cfg(test)]
mod contracts {
    use super::*;
    fn facts()->FactSet{let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts}
    #[test]
    fn nullable_reader_stages_text_once_checks_null_and_publishes_required_result() {
        let ctx=super::super::tests::lower_test_ctx_with_facts(facts());
        let mut env=ShapeEnv::new();env.insert_local_shape("text",RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)));
        let expr=crate::parser::parse_expr("new java.io.StringReader(text)");
        let (value,actual)=lower(&expr,&env,LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..ctx},&ExprRefinements::default()).unwrap();
        let rust=emit::emit_expr(&value);
        assert!(rust.contains("StringReader::new_1")&&rust.contains("ok_or_else")&&rust.contains("NullPointerException"),"{rust}");
        assert_eq!(rust.matches("text").count(),1,"input once: {rust}");
        assert!(actual.optional_element_type().is_none());
        assert_eq!(value.recorded_slot_shape(),Some(&actual));
        let null=crate::parser::parse_expr("new StringReader(null)");
        let (value,_)=lower(&null,&env,LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..ctx},&ExprRefinements::default()).unwrap();
        assert!(emit::emit_expr(&value).contains("NullPointerException"));
    }
    #[test]
    fn nullable_whole_header_loan_is_owned_once_before_reader_null_check() {
        let ctx=super::super::tests::lower_test_ctx_with_facts(facts());
        for ownership in [OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
            let mut shape=RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String));
            shape.ownership=ownership;
            shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
            assert!(input_has_text_carrier(&shape,ctx));
            let mut env=ShapeEnv::new();env.insert_local_shape("text",shape);
            let expr=crate::parser::parse_expr("new java.io.StringReader(text)");
            let (value,result)=lower(&expr,&env,LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..ctx},&ExprRefinements::default()).unwrap();
            let rust=emit::emit_expr(&value);
            assert!(rust.contains("StringReader::new_1")&&rust.contains("ok_or_else")&&rust.contains("NullPointerException"),"{rust}");
            assert!(!rust.contains("compile_error"),"{rust}");
            assert_eq!(rust.matches("text").count(),1,"one input evaluation: {rust}");
            assert!(rust.contains("clone"),"own one reference header before checked consumption: {rust}");
            assert!(result.optional_element_type().is_none());
            assert_eq!(value.recorded_slot_shape(),Some(&result));
        }
    }
    #[test]
    fn matching_rust_text_spelling_does_not_prove_native_string_identity() {
        let mut facts=facts();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"foreign.Text".into(),rust_type_name:"String".into(),reference_identity_method:None,
            provenance:crate::facts::FactProvenance::UserOverride,
        });
        let ctx=super::super::tests::lower_test_ctx_with_facts(facts);
        let shape=RustSlotShape::for_storage(JavaType::Named{name:"foreign.Text".into(),args:vec![]});
        assert!(!input_has_text_carrier(&shape,ctx),"a selected foreign backend cannot publish a native String constructor endpoint");
        let mut contradictory=RustSlotShape::for_storage(JavaType::String);
        contradictory.nominal_java_ty=Some(JavaType::Named{name:"foreign.Text".into(),args:vec![]});
        assert!(!input_has_text_carrier(&contradictory,ctx),"preserved SOURCE/foreign nominal owner is not native String");
    }
    #[test]
    fn standalone_source_reader_wrapper_publishes_unchecked_null_effect() {
        let output=crate::translate_source("import java.io.StringReader; class ReaderConstructorEffects { static StringReader wrap(String text){return new StringReader(text);} static int run(){try{wrap(null);return 1;}catch(NullPointerException expected){return 0;}} }");
        assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
        let owner=output.rust.split("impl ReaderConstructorEffects {").nth(1).expect(&output.rust);
        let start=owner.find("fn wrap").expect(owner);
        let wrapper=&owner[start..];
        let end=wrapper[3..].find("fn ").map_or(wrapper.len(),|offset|offset+3);
        let wrapper=&wrapper[..end];
        assert!(wrapper.contains("Result<")&&wrapper.contains("StringReader::new_1")&&wrapper.contains("ok_or_else"),"{wrapper}");
        assert!(wrapper.contains("NullPointerException")&&!wrapper.contains("expect(\"Java null receiver\")"),"{wrapper}");
    }
    #[test]
    fn source_binder_foreign_and_selected_reader_providers_keep_their_constructor() {
        let expr=crate::parser::parse_expr("new StringReader(\"x\")");let types=crate::types::TypeEnv::new();
        assert!(selected_input(&expr,&types,&facts()).is_some());
        let mut binder=types.clone();binder.insert_type_param_declaration("StringReader",None);
        assert!(selected_input(&expr,&binder,&facts()).is_none());
        let mut foreign=types.clone();foreign.insert_static_type_alias("StringReader","other.StringReader");
        assert!(selected_input(&expr,&foreign,&facts()).is_none());
        let parsed=crate::parser::parse_java_source("class StringReader {StringReader(String value){}}");
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&parsed.program);
        let mut source=types.clone();source.set_source_emission(std::sync::Arc::new(emission));
        assert!(selected_input(&expr,&source,&facts()).is_none());
        let mut mapped=facts();mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.io.StringReader".into(),rust_type_name:"CustomReader".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
        assert!(selected_input(&expr,&types,&mapped).is_none());
        let mut mapped_constructor=facts();mapped_constructor.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact{pack_name:None,type_name:"java.io.StringReader".into(),arg_count:1,rust_type_name:None,rust_name:"selected_constructor".into(),provenance:crate::facts::FactProvenance::UserOverride});
        assert!(selected_input(&expr,&types,&mapped_constructor).is_none());
        let mut provider=facts();provider.facade_abi_facts.push(crate::facts::FacadeAbiFact{key:crate::facts::CallableKey::constructor("java.io.StringReader",vec![crate::facts::TypePattern::exact("java.lang.String")]),rust_path:"provider::reader".into(),receiver:crate::facts::ReceiverAbi::AssociatedFunction,args:vec![crate::facts::FacadeSlot::Owned],return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance:crate::facts::FactProvenance::UserOverride});
        assert!(selected_input(&expr,&types,&provider).is_none());
    }
}
