use super::*;
use crate::emit::emit_expr;

const SOURCE: &str = r#"
package probe;
import java.util.function.IntUnaryOperator;
class P {
    IntUnaryOperator action;
    int reads;
    P(IntUnaryOperator action){this.action=action;}
    IntUnaryOperator getOperator() throws Exception { reads++;return action; }
    static class Worker {
        int entries;
        int invoke(IntUnaryOperator f,int n) throws Exception {
            entries++;int out=0;for(int i=0;i<n;i++){out+=f.applyAsInt(i+1);}return out;
        }
        int variadic(IntUnaryOperator f,int... values) throws Exception {
            entries++;return f.applyAsInt(values.length);
        }
    }
    int run(Worker worker,int n) throws Exception {return worker.invoke(getOperator(),n);}
    int runVarargs(Worker worker) throws Exception {return worker.variadic(getOperator(),11,22);}
    static int entry(IntUnaryOperator action) throws Exception {
        P p=new P(action);Worker worker=new Worker();return p.run(worker,2);
    }
}
"#;

fn expression(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual original return invocation")
    };
    expr
}

#[test]
fn original_self_getter_staging_preserves_selected_inline_callback_argument_contract() {
    let batch =
        native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "probe.P", "run");
    let Expr::Call {
        receiver,
        name,
        args,
        resolved: Some(call),
        ..
    } = expression(method)
    else {
        panic!("selected original SOURCE call")
    };
    assert!(call.invocation_is_consistent());
    let keys = source_callback_argument_keys(Some(call), args.len(), ctx);
    let key = keys[0]
        .as_ref()
        .expect("selected actual SOURCE callback parameter");
    assert!(
        !ctx.signatures
            .source_callback_plan()
            .uses_value_carrier(key),
        "invoking-only formal remains inline"
    );
    let target = crate::call_plan::plan_call_target_with_external_index_and_args(
        receiver.as_deref(),
        name,
        args,
        Some(call),
        ctx.facts,
        ctx.external_index,
        env.type_env(),
    );
    let abi = callback_argument_abi_for_call_target(&target, args.len(), &env, ctx);
    assert!(abi == CallbackArgumentAbi::SourceContract);
    let plan = shared_outer_handle_companion_argument_plan(
        &target,
        receiver.as_deref(),
        Some(call),
        args,
        &env,
        ctx,
    )
    .or_else(|| emitted_source_call_argument_plan(&target, Some(call), args.len(), ctx))
    .expect("actual emitted SOURCE parameter slots");
    let ArgumentLoweringPlan::Shaped(shapes) = &plan else {
        panic!("actual SOURCE shaped arguments")
    };
    let before = lower_args_for_call_target(
        &target,
        receiver.as_deref(),
        args,
        &env,
        plan.clone(),
        Some(call),
        ctx,
        None,
    );
    assert!(
        emit_expr(&before[0]).contains("__java_inline_sam_receiver"),
        "incoming argument already carries checked adapter: {}",
        emit_expr(&before[0])
    );
    let staged = introduce_mutating_self_argument_temporaries(
        &target,
        receiver.as_deref(),
        args,
        shapes,
        before,
        Some(call),
        &keys,
        abi,
        &env,
        ctx,
    );
    assert!(
        !staged.temporaries.is_empty(),
        "real self-getter path must exercise restaging"
    );
    let argument = emit_expr(&staged.args[0]);
    assert!(
        argument.contains("__java_inline_sam_receiver"),
        "completed carrier must reenter same inline callback ABI: {argument}"
    );
    assert!(
        argument.contains("&mut"),
        "callee borrows the callback: {argument}"
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "probe.P").unwrap();
    let text = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    });
    assert_eq!(
        text.matches("get_operator(").count(),
        1,
        "getter evaluated once before callee invocation: {text}"
    );
    assert!(
        text.contains("__java_self_field_arg_0") && text.contains("__java_inline_sam_receiver"),
        "{text}"
    );
    assert!(!text.contains("??"), "{text}");
}

#[test]
fn staged_callback_keys_preserve_fixed_varargs_position_and_refuse_stale_or_foreign_selection() {
    let batch =
        native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "probe.P", "run_varargs");
    let Expr::Call {
        args,
        resolved: Some(call),
        ..
    } = expression(method)
    else {
        panic!("original expanded invocation")
    };
    let keys = source_callback_argument_keys(Some(call), args.len(), ctx);
    assert_eq!(keys.len(), 3);
    assert!(
        keys[0].is_some() && keys[1..].iter().all(Option::is_none),
        "only exact fixed callback slot carries an invocation contract"
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "probe.P").unwrap();
    let text = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    });
    assert_eq!(text.matches("get_operator(").count(), 1, "{text}");
    assert!(
        text.contains("__java_inline_sam_receiver"),
        "packed varargs must not erase fixed callback ABI: {text}"
    );
    let mut foreign = call.clone();
    foreign.declaring_type = "foreign.Worker".into();
    assert!(
        source_callback_argument_keys(Some(&foreign), args.len(), ctx)
            .iter()
            .all(Option::is_none)
    );
    let mut stale = call.clone();
    stale.rust_name = "missing_original_method".into();
    assert!(
        source_callback_argument_keys(Some(&stale), args.len(), ctx)
            .iter()
            .all(Option::is_none)
    );
    assert!(
        source_callback_argument_keys(None, args.len(), ctx)
            .iter()
            .all(Option::is_none)
    );
}

#[test]
fn stored_callback_adapter_keeps_native_backend_authority_and_noninvoked_null_policy() {
    let batch =
        native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "probe.P", "run");
    let Expr::Call {
        args,
        resolved: Some(call),
        ..
    } = expression(method)
    else {
        panic!("original SOURCE invocation")
    };
    let ArgumentLoweringPlan::Shaped(shapes) =
        emitted_source_resolved_call_argument_plan(Some(call), args.len(), ctx).unwrap()
    else {
        panic!("original shapes")
    };
    let mut callback = shapes[0].clone();
    callback.java_ty = callback.optional_element_type().unwrap_or(callback.java_ty);
    callback.ownership = OwnershipShape::Owned;
    let value =
        lower_native_functional_value_as_callback(&args[0], &callback, true, true, &env, ctx, None)
            .expect("actual stored native callback");
    let text = emit_expr(&value);
    assert!(
        text.contains("__java_null_callback_receiver") && text.contains("move |"),
        "None is represented by an invocation-time error callback: {text}"
    );
    assert!(
        !text.contains("ok_or_else"),
        "adapter creation must not dereference null: {text}"
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.util.function.IntUnaryOperator".into(),
            rust_type_name: "IntUnaryOperator".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        lower_native_functional_value_as_callback(
            &args[0],
            &callback,
            true,
            true,
            &env,
            LowerCtx {
                facts: &facts,
                ..ctx
            },
            None
        )
        .is_none(),
        "same Rust name is not native SAM authority"
    );
    let mut constructor_facts = ctx.facts.clone();
    constructor_facts
        .external_crate_constructor_mapping_facts
        .push(crate::facts::ExternalCrateConstructorMappingFact {
            pack_name: None,
            type_name: "IntUnaryOperator".into(),
            arg_count: 0,
            rust_type_name: Some("IntUnaryOperator".into()),
            rust_name: "new".into(),
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        lower_native_functional_value_as_callback(
            &args[0],
            &callback,
            true,
            true,
            &env,
            LowerCtx {
                facts: &constructor_facts,
                ..ctx
            },
            None
        )
        .is_none(),
        "same-name constructor backend does not authorize native SAM construction"
    );

    let mut source_facts = ctx.facts.clone();
    let mut source = source_facts
        .type_capability_overrides
        .iter()
        .find(|row| row.provenance == crate::facts::FactProvenance::ParsedSource)
        .expect("actual prepared SOURCE capability")
        .clone();
    source.type_name = "java.util.function.IntUnaryOperator".into();
    source_facts.type_capability_overrides.push(source);
    assert!(
        lower_native_functional_value_as_callback(
            &args[0],
            &callback,
            true,
            true,
            &env,
            LowerCtx {
                facts: &source_facts,
                ..ctx
            },
            None
        )
        .is_none(),
        "SOURCE owner veto remains authoritative"
    );

    let mut short_callback = callback.clone();
    short_callback.java_ty = crate::parser::parse_hierarchy_type("IntUnaryOperator");
    short_callback.nominal_java_ty = None;
    let mut binder = env.clone();
    binder.insert_type_param_declaration("IntUnaryOperator", None);
    assert!(
        lower_native_functional_value_as_callback(
            &args[0],
            &short_callback,
            true,
            true,
            &binder,
            ctx,
            None
        )
        .is_none(),
        "lexical SAM-named binder is not the default facade"
    );

    let mut analysis_facts = ctx.facts.clone();
    analysis_facts
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: "java.util.function.IntUnaryOperator".into(),
            strategy: crate::facts::HierarchyStrategy::ErasedObject,
            provenance: crate::facts::FactProvenance::CorpusAnalysis,
        });
    assert!(
        lower_native_functional_value_as_callback(
            &args[0],
            &callback,
            true,
            true,
            &env,
            LowerCtx {
                facts: &analysis_facts,
                ..ctx
            },
            None
        )
        .is_some(),
        "analysis-only erasure demand does not replace the selected native backend"
    );
}
