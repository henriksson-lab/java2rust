use super::*;
use crate::facts::{FactProvenance, FactSet};

const PATTERN: &str = "EEE MMM dd HH:mm:ss zzz yyyy";
fn ty(name: &str) -> JavaType {
    crate::parser::parse_hierarchy_type(name)
}
fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
fn context(facts: FactSet) -> LowerCtx<'static> {
    LowerCtx {
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..super::super::tests::lower_test_ctx_with_facts(facts)
    }
}
fn environment() -> ShapeEnv {
    let mut env = ShapeEnv::new();
    env.insert_local_shape(
        "argument",
        RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)),
    );
    env.insert_local_shape("pattern", RustSlotShape::for_storage(JavaType::String));
    env
}
fn expression(owner: &str) -> Expr {
    crate::parser::parse_expr(&format!("new {owner}(\"{PATTERN}\").parse(argument)"))
}

#[test]
fn fixed_date_literal_constructs_before_single_nullable_argument_evaluation() {
    let ctx = context(facts());
    let mut env = environment();
    for name in ["__java_fixed_date_formatter", "__java_fixed_date_input"] {
        env.insert_local_shape(name, RustSlotShape::for_storage(JavaType::String));
    }
    let expr = expression("java.text.SimpleDateFormat");
    let (value, shape) = lower_parse(&expr, &env, ctx).expect("selected native fixed parse");
    assert!(selected_date(&shape.java_ty, &env, ctx));
    let RustExpr::Block {
        stmts,
        tail: Some(tail),
    } = value.unshaped()
    else {
        panic!("ordered block");
    };
    assert_eq!(stmts.len(), 2);
    let RustStmt::Let {
        name: formatter,
        value: Some(birth),
        ..
    } = &stmts[0]
    else {
        panic!("constructor first");
    };
    let RustStmt::Let {
        name: argument,
        value: Some(input),
        ..
    } = &stmts[1]
    else {
        panic!("input second");
    };
    assert_ne!(formatter, "__java_fixed_date_formatter");
    assert_ne!(argument, "__java_fixed_date_input");
    assert_ne!(formatter, argument);
    assert_eq!(
        emit::emit_expr(birth),
        "JavaSimpleDateFormat::new_cli_fixed()"
    );
    let input_text = emit::emit_expr(input);
    assert_eq!(input_text.matches("argument").count(), 1, "{input_text}");
    let completion = emit::emit_expr(tail);
    assert!(
        completion.contains(formatter) && completion.contains(argument),
        "{completion}"
    );
    assert!(completion.contains("parse_result"), "{completion}");
    assert!(
        !input_text.contains("Java null receiver"),
        "parse receives its original null input"
    );
    let all = emit::emit_expr(&value);
    assert_eq!(all.matches("new_cli_fixed").count(), 1);
    assert_eq!(all.matches("parse_result").count(), 1);
    assert!(
        !all.contains("Default"),
        "native Date result is not a fabricated default"
    );
    assert!(
        parse_shape(
            &crate::parser::parse_expr(&format!("new SimpleDateFormat(\"{PATTERN}\").parse(null)")),
            &env,
            ctx
        )
        .is_some()
    );
}

#[test]
fn fixed_date_declines_dynamic_patterns_foreign_owners_source_and_binders() {
    let ctx = context(facts());
    let env = environment();
    for java in [
        "new SimpleDateFormat(pattern).parse(argument)".to_owned(),
        "new SimpleDateFormat(\"yyyy\").parse(argument)".to_owned(),
        format!("new q.SimpleDateFormat(\"{PATTERN}\").parse(argument)"),
        format!("new SimpleDateFormat(\"{PATTERN}\", Locale.US).parse(argument)"),
        "formatter.parse(argument)".to_owned(),
    ] {
        assert!(
            parse_shape(&crate::parser::parse_expr(&java), &env, ctx).is_none(),
            "{java}"
        );
    }
    let mut alias = environment();
    alias.insert_static_type_alias("SimpleDateFormat", "q.SimpleDateFormat");
    assert!(parse_shape(&expression("SimpleDateFormat"), &alias, ctx).is_none());
    for binder in ["SimpleDateFormat", "java"] {
        let mut bound = environment();
        bound.insert_type_param_declaration(binder, None);
        let owner = if binder == "java" {
            "java.text.SimpleDateFormat"
        } else {
            "SimpleDateFormat"
        };
        assert!(
            parse_shape(&expression(owner), &bound, ctx).is_none(),
            "binder {binder}"
        );
    }
    let parsed = crate::parser::parse_java_source(
        "class SimpleDateFormat { SimpleDateFormat(String p){} Object parse(String s){return null;} }",
    );
    let mut source = facts();
    source.extend_from(crate::resolve::declaration_facts_from_program(
        &parsed.program,
    ));
    let mut source_ctx = context(source);
    source_ctx.program = Box::leak(Box::new(parsed.program));
    assert!(parse_shape(&expression("SimpleDateFormat"), &env, source_ctx).is_none());
}

fn replacement(facts: &mut FactSet, owner: &str, axis: usize) {
    use crate::facts::*;
    let p = FactProvenance::UserOverride;
    match axis {
        0 => facts.external_crate_constructor_mapping_facts.push(
            ExternalCrateConstructorMappingFact {
                pack_name: None,
                type_name: owner.into(),
                arg_count: 1,
                rust_type_name: Some("Replacement".into()),
                rust_name: "new_format".into(),
                provenance: p,
            },
        ),
        1 => facts
            .external_constructor_rust_result_facts
            .push(ExternalConstructorRustResultFact {
                type_name: owner.into(),
                arg_count: 1,
                returns_result: true,
                provenance: p,
            }),
        2 => facts.external_constructor_argument_effect_facts.push(
            ExternalConstructorArgumentEffectFact {
                type_name: owner.into(),
                arg_count: 1,
                parameter_index: 0,
                parameter_type: Some(JavaType::String),
                parameter_nullability: NullabilityState::MaybeNull,
                argument_mutability: ReceiverMutabilityFact::ReadOnly,
                alias_policy: ExternalArgumentAliasPolicy::Borrowed,
                provenance: p,
            },
        ),
        3 => facts
            .external_crate_api_mapping_facts
            .push(ExternalCrateApiMappingFact {
                receiver_type: owner.into(),
                method_name: "parse".into(),
                arg_count: Some(1),
                rust_name: "replacement_parse".into(),
                provenance: p,
            }),
        4 => facts
            .external_rust_result_facts
            .push(ExternalRustResultFact {
                receiver_type: Some(owner.into()),
                method_name: "parse".into(),
                arg_count: Some(1),
                returns_result: false,
                provenance: p,
            }),
        5 => facts
            .external_rust_return_type_facts
            .push(ExternalRustReturnTypeFact {
                receiver_type: Some(owner.into()),
                method_name: "parse".into(),
                arg_count: Some(1),
                rust_type_name: "ReplacementDate".into(),
                return_slot: FacadeSlot::Owned,
                borrowed_return_recovery: None,
                provenance: p,
            }),
        6 => facts
            .external_api_argument_effect_facts
            .push(ExternalApiArgumentEffectFact {
                null_message_function: None,
                method_name: "parse".into(),
                receiver_type: Some(owner.into()),
                arg_count: Some(1),
                parameter_index: 0,
                parameter_type: Some(JavaType::String),
                parameter_nullability: NullabilityState::MaybeNull,
                argument_mutability: ReceiverMutabilityFact::ReadOnly,
                alias_policy: ExternalArgumentAliasPolicy::Escapes,
                provenance: p,
            }),
        _ => {
            let mut row = facts
                .facade_abi_facts
                .iter()
                .find(|r| {
                    r.key.owner_type() == "java.text.SimpleDateFormat"
                        && r.key.member_name() == "parse"
                })
                .expect("production native ABI")
                .clone();
            row.key = CallableKey::method_with_params(
                owner,
                "parse",
                Staticness::Instance,
                vec![TypePattern::exact("String")],
            );
            row.rust_path = "Replacement::parse".into();
            row.provenance = p;
            facts.facade_abi_facts.push(row);
        }
    }
}

#[test]
fn fixed_date_replays_every_selected_constructor_and_parse_replacement_axis() {
    for owner in [
        "SimpleDateFormat",
        "java.text.SimpleDateFormat",
        "DateFormat",
        "java.text.DateFormat",
    ] {
        for axis in 0..8 {
            let mut changed = facts();
            replacement(&mut changed, owner, axis);
            assert!(
                parse_shape(
                    &expression("java.text.SimpleDateFormat"),
                    &environment(),
                    context(changed)
                )
                .is_none(),
                "selected {owner} replacement axis {axis}"
            );
        }
    }
}

#[test]
fn unrelated_foreign_formatter_rows_do_not_revoke_exact_native_fixed_expression() {
    for owner in [
        "q.SimpleDateFormat",
        "q.DateFormat",
        "Outer.SimpleDateFormat",
    ] {
        for axis in 0..8 {
            let mut enriched = facts();
            replacement(&mut enriched, owner, axis);
            assert!(
                parse_shape(
                    &expression("java.text.SimpleDateFormat"),
                    &environment(),
                    context(enriched)
                )
                .is_some(),
                "unrelated {owner} replacement axis {axis}"
            );
        }
    }
}

#[test]
fn fixed_date_requires_consistent_native_constructor_and_parse_descriptors() {
    let ctx = context(facts());
    let env = environment();
    for wrong_return in [ty("q.Date"), JavaType::String] {
        let mut expr = expression("java.text.SimpleDateFormat");
        let Expr::Call { resolved, .. } = &mut expr else {
            panic!("call");
        };
        *resolved = Some(crate::java_ir::ResolvedCall {
            invocation: None,
            declaring_type: "java.text.DateFormat".into(),
            rust_name: "parse".into(),
            kind: crate::java_ir::CallKind::Instance,
            type_args: vec![],
            return_type: wrong_return,
            arg_target_types: vec![JavaType::String],
            arg_coercions: vec![],
        });
        assert!(
            parse_shape(&expr, &env, ctx).is_none(),
            "foreign return descriptor"
        );
    }
    let mut expr = expression("java.text.SimpleDateFormat");
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = &mut expr
    else {
        panic!("call");
    };
    let Expr::New { resolved, .. } = receiver.as_mut() else {
        panic!("constructor");
    };
    *resolved = Some(crate::java_ir::ResolvedConstructor {
        invocation: None,
        declaring_type: "java.text.SimpleDateFormat".into(),
        rust_name: "new".into(),
        constructed_type: ty("q.SimpleDateFormat"),
        params: vec![crate::java_ir::Param {
            name: "pattern".into(),
            source_name: "pattern".into(),
            ty: JavaType::String,
            is_varargs: false,
            binding: None,
        }],
        arg_coercions: vec![],
    });
    assert!(
        parse_shape(&expr, &env, ctx).is_none(),
        "foreign constructed owner descriptor"
    );
}

#[test]
fn native_date_births_are_real_clock_or_long_owners_only() {
    let ctx = context(facts());
    let mut env = environment();
    env.insert_local_shape(
        "millis",
        RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long)),
    );
    let now = lower_constructor(
        &crate::parser::parse_expr("new java.util.Date()"),
        &env,
        ctx,
    )
    .expect("clock birth");
    assert!(emit::emit_expr(&now).contains("JavaUtilDate::new_now()"));
    let timed = lower_constructor(
        &crate::parser::parse_expr("new java.util.Date(millis)"),
        &env,
        ctx,
    )
    .expect("millis birth");
    assert!(emit::emit_expr(&timed).contains("JavaUtilDate::new("));
    assert_eq!(emit::emit_expr(&timed).matches("millis").count(), 1);
    for java in [
        "new q.Date()",
        "new java.util.Date(argument)",
        "new java.util.Date(true)",
    ] {
        assert!(
            constructor_kind(&crate::parser::parse_expr(java), &env, ctx).is_none(),
            "{java}"
        );
    }
    env.insert_type_param_declaration("Date", None);
    assert!(constructor_kind(&crate::parser::parse_expr("new Date()"), &env, ctx).is_none());
}

#[test]
fn unsupported_native_formatter_births_fail_closed_instead_of_fabricating_parse_failures() {
    let ctx = context(facts());
    let env = environment();
    for java in [
        "new java.text.SimpleDateFormat(pattern)",
        "new java.text.SimpleDateFormat(\"yyyy\")",
    ] {
        let value = lower_constructor(&crate::parser::parse_expr(java), &env, ctx)
            .expect("explicit unsupported native birth");
        assert!(emit::emit_expr(&value).contains("compile_error!"));
    }
    assert!(
        lower_constructor(
            &crate::parser::parse_expr("new q.SimpleDateFormat(pattern)"),
            &env,
            ctx
        )
        .is_none()
    );
}

#[test]
fn fixed_date_accepts_owned_jdk_string_descriptor_spelling_and_nullable_annotation() {
    let ctx = context(facts());
    let env = environment();
    for parameter in [
        ty("java.lang.String"),
        crate::types::nullable_java_type(ty("java.lang.String")),
    ] {
        let mut expr = expression("java.text.SimpleDateFormat");
        let Expr::Call { resolved, .. } = &mut expr else {
            panic!("call");
        };
        *resolved = Some(crate::java_ir::ResolvedCall {
            invocation: None,
            declaring_type: "java.text.DateFormat".into(),
            rust_name: "parse".into(),
            kind: crate::java_ir::CallKind::Instance,
            type_args: vec![],
            return_type: ty("java.util.Date"),
            arg_target_types: vec![parameter],
            arg_coercions: vec![],
        });
        assert!(parse_shape(&expr, &env, ctx).is_some());
    }
    let mut expr = expression("java.text.SimpleDateFormat");
    let Expr::Call { resolved, .. } = &mut expr else {
        panic!("call");
    };
    *resolved = Some(crate::java_ir::ResolvedCall {
        invocation: None,
        declaring_type: "java.text.DateFormat".into(),
        rust_name: "parse".into(),
        kind: crate::java_ir::CallKind::Instance,
        type_args: vec![],
        return_type: ty("java.util.Date"),
        arg_target_types: vec![ty("q.String")],
        arg_coercions: vec![],
    });
    assert!(parse_shape(&expr, &env, ctx).is_none());
}

#[test]
fn source_erased_return_shortcut_replays_the_complete_fixed_date_producer() {
    let ctx = context(facts());
    let env = environment();
    let expr = expression("java.text.SimpleDateFormat");
    let target =
        RustSlotShape::for_storage(crate::types::nullable_java_type(ty("java.lang.Object")));
    let value = super::super::lower_external_call_return_for_erased_slot(
        &expr,
        &env,
        &Slot::Return(target),
        ctx,
        &ExprRefinements::default(),
    )
    .expect("authenticated native owner before nominal external-call facade");
    let rust = emit::emit_expr(&value);
    assert!(
        rust.contains("JavaSimpleDateFormat::new_cli_fixed"),
        "{rust}"
    );
    assert!(rust.contains("parse_result"), "{rust}");
    assert!(rust.contains("__java_provider_"), "{rust}");
    assert!(!rust.contains("compile_error!"), "{rust}");
}

#[test]
fn native_clone_keeps_object_descriptor_and_produces_fresh_date_header() {
    let ctx=context(facts());
    let mut env=ShapeEnv::new();
    env.insert_local_shape("date",RustSlotShape::for_storage(date_type()));
    let expr=crate::parser::parse_expr("date.clone()");
    let (value,actual)=lower_getter(&expr,&env,ctx).expect("current Date clone producer");
    let text=emit::emit_expr(&value);
    assert!(text.contains(".java_clone()"),"{text}");
    assert_eq!(actual.java_ty,date_type());
    assert_eq!(actual.nominal_java_type(),&ty("java.lang.Object"));
    assert!(actual.optional_element_type().is_none(),"completed clone is non-null");
    for owner in ["Date","java.util.Date"] {
        let logical=ctx.facts.external_api_effect_for_call(Some(owner),"clone",&[]).unwrap();
        assert_eq!(logical.return_type,Some(ty("java.lang.Object")),"Java overload descriptor");
    }
    let target=RustSlotShape::for_storage(ty("Object"));
    let erased=lower_expr_for_slot(&expr,&env,Slot::Assignment(target),ctx);
    let text=emit::emit_expr(&erased);
    assert!(text.contains("java_clone()") && text.contains("java_original_reference()"),"fresh owner then Object transport: {text}");
}
#[test]
fn native_clone_null_receiver_checks_at_invocation_and_rejects_source_or_replaced_owner() {
    let base=facts();let ctx=context(base.clone());
    let mut env=ShapeEnv::new();
    env.insert_local_shape("date",RustSlotShape::for_storage(crate::types::nullable_java_type(date_type())));
    let expr=crate::parser::parse_expr("date.clone()");
    let (value,actual)=lower_getter(&expr,&env,ctx).unwrap();
    let text=emit::emit_expr(&value);
    assert!(text.contains("NullPointerException") && text.contains("java_clone()"),"{text}");
    assert!(actual.optional_element_type().is_none());
    let mut mapped=base.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {type_name:"java.util.Date".into(),rust_type_name:"JavaUtilDate".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(lower_getter(&expr,&env,context(mapped)).is_none());
    let mut shadow=base.clone();
    let parsed=crate::parser::parse_java_source("class Date { public Object clone(){ return this; } }");
    shadow.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    env.insert_local_shape("date",RustSlotShape::for_storage(ty("Date")));
    assert!(lower_getter(&expr,&env,context(shadow)).is_none());
    let mut generic=ShapeEnv::new();generic.insert_local_shape("date",RustSlotShape::for_storage(ty("Date")));
    generic.insert_type_param_declaration("Date",None);
    assert!(lower_getter(&expr,&generic,ctx).is_none());
}

#[test]
fn shaped_call_argument_erases_clone_physical_owner_under_object_descriptor() {
    let ctx=context(facts());
    let mut env=ShapeEnv::new();
    env.insert_local_shape("date",RustSlotShape::for_storage(date_type()));
    let expr=crate::parser::parse_expr("date.clone()");
    for canonical in [false,true] {
        let mut target=RustSlotShape::for_storage(ty("Object"));
        if canonical {target.erased_reference_storage.require_canonical_at(&[]);}
        let args=lower_args_with_plan(&[expr.clone()],&env,
            ArgumentLoweringPlan::Shaped(vec![target.clone()]),ctx);
        assert_eq!(args.len(),1);
        let text=emit::emit_expr(&args[0]);
        assert_eq!(text.matches(".java_clone()").count(),1,"source evaluated once: {text}");
        assert!(text.contains("java_original_reference()"),"retain fresh physical owner before Object call boundary: {text}");
        assert!(text.contains("__java_provider_6a6176612e7574696c2e44617465_local"),"{text}");
        if !canonical {assert!(text.contains("Box::new("),"legacy Object carrier: {text}");}
    }
}

#[test]
fn explicit_and_constructor_arguments_complete_fresh_clone_object_transport() {
    let ctx=context(facts());
    let mut env=ShapeEnv::new();
    env.insert_local_shape("date",RustSlotShape::for_storage(date_type()));
    let expr=crate::parser::parse_expr("date.clone()");
    for canonical in [false,true] {
        let mut target=RustSlotShape::for_storage(ty("Object"));
        if canonical {target.erased_reference_storage.require_canonical_at(&[]);}
        let explicit=lower_argument_for_explicit_slot(&expr,&env,argument_slot(target.clone()),ctx);
        let shaped=lower_constructor_args_with_plan(&[expr.clone()],&env,
            ArgumentLoweringPlan::Shaped(vec![target.clone()]),ctx);
        let slotted=lower_constructor_args_with_plan(&[expr.clone()],&env,
            ArgumentLoweringPlan::Slotted(vec![argument_slot(target.clone())]),ctx);
        assert_eq!(shaped.len(),1);assert_eq!(slotted.len(),1);
        for (route,value) in [("explicit",&explicit),("constructor-shaped",&shaped[0]),("constructor-slotted",&slotted[0])] {
            let text=emit::emit_expr(value);
            assert_eq!(text.matches(".java_clone()").count(),1,"{route} evaluates producer once: {text}");
            assert!(text.contains("java_original_reference()"),"{route} retains fresh owner: {text}");
            assert!(text.contains("__java_provider_6a6176612e7574696c2e44617465_local"),"{route}: {text}");
            if !canonical {assert!(text.contains("Box::new("),"{route}: {text}");}
        }
    }
}

#[test]
fn ordinary_date_return_completes_whole_selected_formatter_before_facade_receiver() {
    let base=context(facts());let env=environment();let expr=expression("java.text.SimpleDateFormat");
    let target=Box::leak(Box::new(RustSlotShape::for_storage(date_type())));
    let ctx=LowerCtx {current_return_shape:Some(target),..base};
    let returned=lower_return_stmt(Some(&expr),&env,true,ctx);
    let text=emit::emit_expr(&RustExpr::Block {stmts:vec![returned],tail:None});
    assert_eq!(text.matches("JavaSimpleDateFormat::new_cli_fixed()").count(),1,"{text}");
    assert_eq!(text.matches(".parse_result(").count(),1,"{text}");
    assert!(!text.contains("compile_error!") && !text.contains("Default"),"whole producer, not independent SDF birth: {text}");
    assert!(text.contains("return Ok("),"checked return completion: {text}");
}
#[test]
fn fixed_parse_slot_completion_preserves_native_nullable_and_object_destinations() {
    let ctx=context(facts());let env=environment();let expr=expression("java.text.SimpleDateFormat");
    for (kind,slot) in [
        ("assignment",Slot::Assignment(RustSlotShape::for_storage(date_type()))),
        ("argument",Slot::Argument(RustSlotShape::for_storage(date_type()))),
        ("nullable-return",Slot::Return(RustSlotShape::for_storage(crate::types::nullable_java_type(date_type())))),
        ("object-return",Slot::Return(RustSlotShape::for_storage(ty("Object")))),
        ("object-assignment",Slot::Assignment(RustSlotShape::for_storage(ty("Object")))),
    ] {
        let value=lower_expr_for_slot(&expr,&env,slot,ctx);let text=emit::emit_expr(&value);
        assert_eq!(text.matches("new_cli_fixed()").count(),1,"{kind}: {text}");
        assert_eq!(text.matches(".parse_result(").count(),1,"{kind}: {text}");
        assert!(!text.contains("compile_error!"),"{kind}: {text}");
        if kind.starts_with("object-") {
            assert!(text.contains("java_original_reference()"),"{kind} retains original Date: {text}");
        }
        if kind=="nullable-return" {assert!(text.contains("Some("),"{kind}: {text}");}
    }
}
