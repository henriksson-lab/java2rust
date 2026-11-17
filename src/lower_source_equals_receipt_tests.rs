use super::*;
use super::source_enum_query_contracts::context_for_source;

fn actual_emission() -> (LowerCtx<'static>, Vec<SourceObjectEqualsEmission>) {
    let ctx = context_for_source(
        "enum EmittedReceiptEnum { ONE, TWO } enum ContextOnlyReceiptEnum { ONE }");
    assert!(ctx.program.types.iter().all(|ty| ty.original_declaration.as_ref()
        .is_some_and(|id| id.matches_type_declaration(ty))), "actual current original owners");
    let mut file = RustFile::default();
    let mut diagnostics = DiagnosticBag::default();
    let mut cases = Vec::new();
    lower_type(ctx.program, &ctx.program.types[0], &mut file, &mut diagnostics, ctx, &HashSet::new(), &mut cases);
    assert!(!diagnostics.has_errors(), "{diagnostics:?}");
    assert!(cases.iter().any(|case| case.enum_protocol && case.emitted), "actual enum producer must publish the positive case");
    (ctx, cases)
}
fn registry(program: &Program, ctx: LowerCtx, cases: &[SourceObjectEqualsEmission]) -> String {
    crate::stdlib::source_erased_object_equals_downcasts(&[program], ctx.facts, Some(ctx.representations), Some(cases))
}

#[test]
fn same_owner_stale_snapshot_and_header_remain_pending_while_context_only_owner_is_omitted() {
    let (ctx, cases) = actual_emission();
    let current = &ctx.program.types[0];
    let header = crate::java_naming::rust_name_for_java_named_type(&current.name);
    let live = registry(ctx.program, ctx, &cases);
    assert!(live.contains(&format!("left.downcast_ref::<{header}>()")) && live.contains("JavaObjectEquals::"), "{live}");
    assert!(!live.contains("ContextOnlyReceiptEnum"), "no context-only Pending may shadow another primary's real operation: {live}");
    let mut changed = ctx.program.clone();
    changed.types[0].modifiers.push(Modifier::Public);
    let stale = registry(&changed, ctx, &cases);
    assert!(stale.contains(&format!("left.is::<{header}>()")) && stale.contains("PendingReceiverOperation"), "{stale}");
    assert!(!stale.contains("JavaObjectEquals::"), "stale evidence cannot invoke the previously emitted operation: {stale}");
    let mut wrong_header = cases.clone();
    wrong_header[0].header_template = "unrelated::Header".into();
    let pending = registry(ctx.program, ctx, &wrong_header);
    assert!(pending.contains("PendingReceiverOperation") && !pending.contains("JavaObjectEquals::"), "{pending}");
    let mut wrong_domain = cases.clone();
    wrong_domain[0].placement = crate::storage_strategy::StoragePlacement::new(true, false, true);
    assert!(registry(ctx.program, ctx, &wrong_domain).contains("PendingReceiverOperation"));
}

#[test]
fn conflicting_same_owner_receipts_cannot_resurrect_a_positive_operation_by_order() {
    let (ctx, cases) = actual_emission();
    let mut stale = cases[0].clone();
    stale.header_template = "wrong::Header".into();
    for mixed in [vec![cases[0].clone(), stale.clone()], vec![stale, cases[0].clone()]] {
        let output = registry(ctx.program, ctx, &mixed);
        assert!(output.contains("PendingReceiverOperation") && !output.contains("JavaObjectEquals::"), "{output}");
    }
}
