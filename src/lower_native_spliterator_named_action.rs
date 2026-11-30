//! A named typed Consumer entering the erased public Spliterator READ ABI.
//! The facade adaptation owns headers, never a borrow of the cursor or Item.
use super::*;

#[cfg(test)]
struct NamedActionTrace {
    scope: &'static str,
    stage: &'static str,
    accepted: bool,
}
#[cfg(test)]
impl NamedActionTrace {
    fn new(scope: &'static str) -> Self {
        Self {
            scope,
            stage: "start",
            accepted: false,
        }
    }
    fn detail(&self, label: &str, value: &impl std::fmt::Debug) {
        eprintln!(
            "NAMED_ACTION_TRACE scope={} stage={} {label}={}",
            self.scope,
            self.stage,
            format!("{value:?}").chars().take(2800).collect::<String>()
        );
    }
}
#[cfg(test)]
impl Drop for NamedActionTrace {
    fn drop(&mut self) {
        eprintln!(
            "NAMED_ACTION_TRACE scope={} {} stage={}",
            self.scope,
            if self.accepted { "ACCEPT" } else { "REFUSE" },
            self.stage
        );
    }
}
macro_rules! named_stage {
    ($trace:ident, $stage:literal) => {
        #[cfg(test)]
        {
            $trace.stage = $stage;
        }
    };
}
macro_rules! named_detail {
    ($trace:ident, $label:literal, $value:expr) => {
        #[cfg(test)]
        {
            $trace.detail($label, &$value);
        }
    };
}

fn source_owner(ty: &JavaType, ctx: LowerCtx) -> Option<String> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(ty, ctx) {
        return None;
    }
    let declaration = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    (declaration.kind == TypeKind::Interface && declaration.type_params.is_empty()).then(|| {
        declaration
            .source_names
            .as_ref()
            .map(|names| names.canonical.clone())
    })?
}

/// A mutable nominal facade is not evidence of its original generic input.
/// Bind the actual saved local/parameter declaration in its sealed method scope.
fn original_input(call: &Expr, argument: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<String> {
    #[cfg(test)]
    let mut trace = NamedActionTrace::new("original-input");
    use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType};
    named_stage!(trace, "named-value");
    let Expr::Var(name, value_origin) = argument else {
        return None;
    };
    named_stage!(trace, "current-binding");
    let binding = env.binding_id(name)?;
    let Expr::Call { origin, .. } = call else {
        return None;
    };
    named_stage!(trace, "original-call-site");
    let site = origin.original_site()?;
    named_stage!(trace, "current-method");
    let method = ctx.current_method_decl?;
    let declaration = method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    named_stage!(trace, "prepared-original-method");
    let prepared = ctx.prepared_original_types?;
    let saved = prepared.selected_original_method(declaration)?;
    named_stage!(trace, "current-owner-lease");
    let current_owner = ctx.representations.current_source_declaration_in_program(
        ctx.current_type?,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    named_stage!(trace, "owner-original-identity");
    if current_owner.original_declaration != saved.owner.original_declaration
        || current_owner.source_names != saved.owner.source_names
    {
        return None;
    }
    let replayed = crate::resolve::replay_local_binding_annotations(saved.unit);
    let mut methods = replayed
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .flat_map(|owner| owner.members.iter())
        .filter_map(|member| match member {
            Member::Method(method)
                if method.original_type_context.as_ref().and_then(|context| {
                    context.named_declaration_at(method.span, "method_declaration")
                }) == Some(declaration) =>
            {
                Some(method)
            }
            _ => None,
        });
    named_stage!(trace, "unique-replayed-method");
    let original_method = methods.next()?;
    if methods.next().is_some() {
        return None;
    }
    let mut calls = Vec::new();
    crate::semantic_analysis::walk_block_exprs(original_method.body.as_ref()?, &mut |expression| {
        if matches!(expression, Expr::Call { origin, .. } if origin.original_site() == Some(site)) {
            calls.push(expression.clone());
        }
    });
    named_stage!(trace, "unique-original-call");
    let [original_call] = calls.as_slice() else {
        return None;
    };
    named_stage!(trace, "original-call-syntax");
    if !crate::signature::same_original_expression_for_native_callback(original_call, call) {
        return None;
    }
    let Expr::Call { args, .. } = original_call else {
        return None;
    };
    named_stage!(trace, "argument-value-site");
    if !matches!(args.as_slice(), [Expr::Var(saved_name, saved_origin)]
        if saved_name == name && saved_origin == value_origin)
    {
        return None;
    }
    let mut declarations = original_method
        .params
        .iter()
        .filter(|param| param.name == *name || param.source_name == *name)
        .map(|param| (param.binding.clone(), param.ty.clone()))
        .collect::<Vec<_>>();
    crate::semantic_analysis::walk_block_stmts(original_method.body.as_ref()?, &mut |statement| {
        if let Stmt::VarDecl {
            name: saved_name,
            source_name,
            binding,
            ty,
            ..
        } = statement
            && (saved_name == name || source_name == name)
        {
            declarations.push((binding.clone(), ty.clone()));
        }
    });
    named_stage!(trace, "unique-original-declaration");
    named_detail!(trace, "current-binding", binding);
    named_detail!(trace, "declarations", declarations);
    let [(Some(saved_binding), declared)] = declarations.as_slice() else {
        return None;
    };
    named_stage!(trace, "original-binding-equality");
    if saved_binding != binding {
        return None;
    }
    let units = prepared.units().iter().collect::<Vec<_>>();
    let owner_scope = prepared.hierarchy_owner_scope();
    let (mut hierarchy, _) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, owner_scope.as_ref());
    named_stage!(trace, "original-consumer-type-binding");
    let bound = hierarchy
        .bind_original_method_type(
            saved.unit,
            &saved.owner.source_names.as_ref()?.canonical,
            original_method,
            declared,
        )
        .ok()?;
    named_detail!(trace, "bound-consumer", bound);
    named_stage!(trace, "original-native-consumer");
    let BoundType::Named {
        owner: BoundOwner::External(consumer),
        args,
    } = bound
    else {
        return None;
    };
    named_stage!(trace, "original-native-consumer-owner");
    if consumer != "java.util.function.Consumer" {
        return None;
    }
    named_stage!(trace, "original-closed-source-input");
    let [
        BoundType::Named {
            owner: BoundOwner::Source(input),
            args,
        },
    ] = args.as_slice()
    else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    #[cfg(test)]
    {
        trace.accepted = true;
    }
    Some(input.clone())
}

fn payload(shape: &RustSlotShape) -> RustSlotShape {
    let mut shape = shape.clone();
    shape.java_ty = crate::types::without_nullable(&shape.java_ty).clone();
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape
}

/// Native generic storage and SOURCE use-site projection can mark the SAME
/// owning interface header Native and DynTraitView respectively. The current
/// catalogue, not equality of rendered Rust names, certifies that distinction.
fn same_current_owning_source_input(
    actual: &RustSlotShape,
    recovered: &RustSlotShape,
    original_owner: &str,
    ctx: LowerCtx,
) -> bool {
    let strict_nullable_payload = |ty: &JavaType| match ty {
        JavaType::Nullable(inner) if !matches!(inner.as_ref(), JavaType::Nullable(_)) => {
            Some((true, inner.as_ref().clone()))
        }
        JavaType::Nullable(_) => None,
        other => Some((false, other.clone())),
    };
    let Some((actual_null, actual_ty)) = strict_nullable_payload(&actual.java_ty) else {
        return false;
    };
    let Some((recovered_null, recovered_ty)) = strict_nullable_payload(&recovered.java_ty) else {
        return false;
    };
    if actual_null != recovered_null {
        return false;
    }
    for shape in [actual, recovered] {
        if shape.ownership != OwnershipShape::Owned
            || shape.borrow_target != crate::slot_shape::BorrowTarget::Carrier
            || !matches!(shape.view, ViewShape::Native | ViewShape::DynTraitView)
            || source_owner(&shape.java_ty, ctx).as_deref() != Some(original_owner)
            || source_owner(shape.nominal_java_type(), ctx).as_deref() != Some(original_owner)
        {
            return false;
        }
    }
    let Some(interface) = ctx.representations.current_source_declaration_in_program(
        original_owner,
        ctx.facts,
        ctx.support_local_type_program,
    ) else {
        return false;
    };
    if !ctx
        .source_emission
        .contains_exact_named_declaration(interface)
    {
        return false;
    }
    let Some(_lease) =
        crate::source_interface_projection::acquire_catalog_lease_with_source_context(
            ctx.facts,
            ctx.representations,
            ctx.support_local_type_program,
            ctx.signatures,
            ctx.source_emission,
        )
    else {
        return false;
    };
    let Some(actual_plan) =
        crate::source_interface_projection::selected_capability_plan(actual, ctx.facts)
    else {
        return false;
    };
    let Some(recovered_plan) =
        crate::source_interface_projection::selected_capability_plan(recovered, ctx.facts)
    else {
        return false;
    };
    if actual_plan != recovered_plan
        || actual_plan.canonical_copy_contract.is_none()
        || !matches!(actual_plan.owned_shape.view, ViewShape::DynTraitView)
        || !actual_plan.target_aliases.contains(&actual_ty)
        || !actual_plan.target_aliases.contains(&recovered_ty)
    {
        return false;
    }
    // Both independent slots must equal the SAME complete published header.
    // Only the two certified view markers and ORIGINAL-bound type spelling are
    // normalized in comparison copies. No emitted value or slot is retagged.
    for shape in [actual, recovered] {
        let mut canonical = shape.clone();
        canonical.java_ty = actual_plan.owned_shape.java_ty.clone();
        canonical.nominal_java_ty = actual_plan.owned_shape.nominal_java_ty.clone();
        canonical.view = actual_plan.owned_shape.view.clone();
        if canonical != actual_plan.owned_shape
            || crate::source_interface_projection::current_header_copy_contract(
                &canonical,
                Some(ctx.support_local_type_program),
                Some(ctx.signatures),
                ctx.facts,
                ctx.representations,
            )
            .is_none()
        {
            return false;
        }
        let mut physical_payload = shape.clone();
        physical_payload.java_ty = crate::types::without_nullable(&shape.java_ty).clone();
        if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &physical_payload,
            ctx.facts,
            ctx.representations,
        )) != actual_plan.owned_rust_type
        {
            return false;
        }
    }
    true
}

/// None preserves all existing equal-ABI and inline callback paths. Once a
/// named incompatible Consumer is selected, missing authority is a refusal.
pub(super) fn lower(
    call: &Expr,
    argument: &Expr,
    actual: &RustSlotShape,
    target: &RustSlotShape,
    plan: &SelectedNativeSpliteratorCall,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Result<Option<RustExpr>, &'static str> {
    if plan.native_model().facet() != crate::java_spliterator_shape::NativeSpliteratorKind::Object
        || !matches!(
            plan.operation(),
            crate::native_spliterator_call::Operation::Advance
                | crate::native_spliterator_call::Operation::Bulk
        )
        || !matches!(argument, Expr::Var(..))
    {
        return Ok(None);
    }
    let render = |shape: &RustSlotShape| {
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
    };
    if render(&payload(actual)) == render(&payload(target)) {
        return Ok(None);
    }
    #[cfg(test)]
    let mut trace = NamedActionTrace::new("bridge");
    named_stage!(trace, "actual-retained-receipt");
    named_detail!(trace, "actual", actual);
    named_detail!(trace, "target", target);
    let refused = "named native Spliterator Action requires its original typed owning input bridge";
    let selected_actual =
        native_callback_inputs::SelectedCallbackInputs::retained(actual, env, ctx)
            .ok_or(refused)?;
    named_stage!(trace, "target-retained-receipt");
    let selected_target =
        native_callback_inputs::SelectedCallbackInputs::retained(target, env, ctx)
            .ok_or(refused)?;
    named_stage!(trace, "actual-input-replay");
    let [actual_input] = selected_actual.inputs(actual, env, ctx).ok_or(refused)? else {
        return Err(refused);
    };
    named_stage!(trace, "target-input-replay");
    let [read_input] = selected_target.inputs(target, env, ctx).ok_or(refused)? else {
        return Err(refused);
    };
    named_detail!(trace, "actual-input", actual_input);
    named_detail!(trace, "read-input", read_input);
    named_stage!(trace, "actual-logical-input");
    let logical_inputs = selected_actual
        .void_logical_inputs(actual, env, ctx)
        .ok_or(refused)?;
    let [logical] = logical_inputs.as_slice() else {
        return Err(refused);
    };
    named_detail!(trace, "logical-input", logical_inputs);
    named_stage!(trace, "original-input-receipt");
    let original_owner = original_input(call, argument, env, ctx).ok_or(refused)?;
    named_stage!(trace, "native-receiver-logical-item");
    let JavaType::Named {
        args: receiver_args,
        ..
    } = crate::types::without_nullable(plan.receiver().nominal_java_type())
    else {
        return Err(refused);
    };
    let [receiver_item] = receiver_args.as_slice() else {
        return Err(refused);
    };
    named_stage!(trace, "same-current-source-input");
    named_detail!(trace, "original-input-owner", original_owner);
    named_detail!(trace, "receiver-item", receiver_item);
    if source_owner(
        &crate::types::generic_read_type_preserving_optional(receiver_item),
        ctx,
    )
    .as_ref()
        != Some(&original_owner)
        || source_owner(logical, ctx).as_ref() != Some(&original_owner)
        || source_owner(&actual_input.java_ty, ctx).as_ref() != Some(&original_owner)
        || read_input.dispatch != DispatchShape::ErasedObject
    {
        return Err(refused);
    }
    // Both facades must agree on Java null as an actual invocation value.
    // The usage graph transports this domain to the stored callback first.
    named_stage!(trace, "matching-null-shells");
    if actual_input.optional_element_type().is_some()
        != read_input.optional_element_type().is_some()
    {
        return Err(
            "named native Spliterator Action requires nullable input storage domain propagation",
        );
    }
    let target_type = crate::types::without_nullable(logical);
    let input_name = "__java_named_action_input";
    named_stage!(trace, "positive-source-entry-factory");
    let (recovered, recovery) = source_interface_checked_cast::callback_entry_value(
        target_type,
        read_input,
        RustExpr::Var(input_name.into()),
        ctx,
    )
    .ok_or(refused)?;
    named_detail!(trace, "recovered-input", recovered);
    named_stage!(trace, "complete-physical-input-equality");
    if !same_current_owning_source_input(actual_input, &recovered, &original_owner, ctx) {
        return Err(refused);
    }
    let actual_owned = payload(actual);
    let target_owned = payload(target);
    let actual_rust = emit::emit_type(&render(&actual_owned));
    let target_rust = emit::emit_type(&render(&target_owned));
    let input_rust = emit::emit_type(&render(read_input));
    let raw = lower_expr_with_refinements(argument, env, ctx, &ExprRefinements::default());
    let raw = apply_result_propagation_policy_from_ctx(raw, argument, env, ctx);
    let copied = crate::coercion::clone_reference_carrier_for_evaluation(
        raw,
        actual,
        RustExpr::path(["std", "clone", "Clone", "clone"]),
    );
    let adapt = format!(
        "{{ let __java_named_action_original = std::clone::Clone::clone(&__java_named_action); \
        let __java_named_action_identity = JavaReferenceIdentity::java_reference_identity(&__java_named_action); \
        <{target_rust}>::from_shared_fallible_fn(move |{input_name}: {input_rust}| \
        __java_named_action.accept_result({})).with_java_reference_identity(__java_named_action_identity)\
        .with_java_original_reference(move || __java_named_action_original.java_original_reference()) }}",
        emit::emit_expr(&recovery)
    );
    let optional = actual.optional_element_type().is_some();
    let target_optional = target.optional_element_type().is_some();
    let copied_rust = if optional {
        format!("Option<{actual_rust}>")
    } else {
        actual_rust
    };
    let converted = if optional {
        if !target_optional {
            return Err(refused);
        }
        format!("__java_named_action_saved.map(move |__java_named_action| {adapt})")
    } else if target_optional {
        format!("Some({{ let __java_named_action = __java_named_action_saved; {adapt} }})")
    } else {
        format!("{{ let __java_named_action = __java_named_action_saved; {adapt} }}")
    };
    named_stage!(trace, "published-bridge");
    #[cfg(test)]
    {
        trace.accepted = true;
    }
    Ok(Some(RustExpr::shaped_as(
        RustExprShape::PlainValue,
        Some(target.clone()),
        RustExpr::raw_leaf(format!(
            "{{ let __java_named_action_saved: {copied_rust} = {}; {converted} }}",
            emit::emit_expr(&copied)
        )),
    )))
}

#[cfg(test)]
mod contracts {
    use super::*;

    const SOURCE: &str = r#"
import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
class Probe {
 interface Item { int number(); }
 static final class Cell implements Item {
  int value; Cell(int value){this.value=value;}
  public int number(){return value;}
 }
 static class Bounds { int position; Bounds(){position=0;} }
 static final class Cursor extends Bounds implements Spliterator<Item> {
  final Item item;
  Cursor(Item item){super();this.item=item;}
  public Spliterator<Item> trySplit(){return null;}
  public boolean tryAdvance(Consumer<? super Item> action){
   Objects.requireNonNull(action);if(position==1)return false;
   position=1;action.accept(item);return true;
  }
  public void forEachRemaining(Consumer<? super Item> action){
   Objects.requireNonNull(action);if(position==1)return;position=1;action.accept(item);
  }
  public long estimateSize(){return 1-position;}
  public int characteristics(){return Spliterator.SIZED|Spliterator.SUBSIZED;}
 }
 static Stream<Item> factory(Item item){return StreamSupport.stream(new Cursor(item),false);}
 static void invoke(Spliterator<Item> cursor, Consumer<Item> action){cursor.tryAdvance(action);}
 static void run(){
  Item live=new Cell(7);
  Stream<Item> selected=factory(live);
  selected.count();
  Spliterator<Item> cursor=new Cursor(null);
  int[] calls={0};
  Consumer<Item> action=unused->calls[0]++;
  cursor.tryAdvance(action);
  cursor.forEachRemaining(action);
  invoke(new Cursor(live),action);
 }
 static void throwing(IllegalStateException failure){
  Spliterator<Item> cursor=new Cursor(null);
  int[] commits={0};
  Consumer<Item> action=unused->{commits[0]++;throw failure;};
  cursor.tryAdvance(action);
 }
 static void exercise(){run();throwing(new IllegalStateException("action"));}
}
"#;

    fn prepared() -> &'static native_path_original_contracts::PreparedOriginalBatch {
        native_path_original_contracts::prepared_original_batch(vec![("Probe.java", SOURCE)])
    }
    fn method(
        batch: &'static native_path_original_contracts::PreparedOriginalBatch,
        name: &str,
    ) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        native_path_original_contracts::prepared_batch_method(batch, "Probe", name)
    }
    fn emitted(ctx: LowerCtx, method: &MethodDecl) -> String {
        let owner = find_context_type_decl_by_erased_name(ctx, "Probe").unwrap();
        emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        })
    }
    fn describe_selected_source_fixture(ctx: LowerCtx, method: &MethodDecl) {
        let inventory = ctx.signatures.native_contract_inventory();
        eprintln!(
            "NAMED_ACTION_SOURCE_FIXTURE method={} origins={} retained={}",
            method.name,
            inventory.source_spliterator_view_origins.len(),
            inventory.retained_source_providers.len()
        );
        for plan in inventory.source_spliterator_plans.iter().take(6) {
            eprintln!(
                "NAMED_ACTION_SOURCE_PLAN owner={} item={:?} physical={:?} demand={:?} ready={:?} ops={:?}",
                plan.owner,
                plan.native_item_slot,
                plan.physical_native_split,
                plan.provider_storage_demand,
                plan.readiness,
                plan.operations
                    .iter()
                    .map(|op| (op.operation, &op.selection))
                    .collect::<Vec<_>>()
            );
        }
        for local in ctx.current_local_shapes.iter().take(10) {
            eprintln!(
                "NAMED_ACTION_SOURCE_LOCAL {} {:?}",
                local.name(),
                local.shape()
            );
        }
        for (name, row) in ctx
            .facts
            .source_spliterator_ancestry
            .declarations
            .iter()
            .take(6)
        {
            eprintln!("NAMED_ACTION_ORIGINAL_ANCESTRY {name} {:?}", row.outcome);
        }
    }
    fn invocation(method: &MethodDecl) -> &Expr {
        let mut calls = Vec::new();
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            if matches!(expr, Expr::Call { name, .. } if name == "try_advance" || name == "tryAdvance")
            {
                calls.push(expr.clone());
            }
        });
        assert_eq!(calls.len(), 1);
        Box::leak(Box::new(calls.pop().unwrap()))
    }

    #[test]
    fn named_source_action_nullable_domain_reaches_storage_and_preserves_original_reference() {
        let batch = prepared();
        let (ctx, _, method) = method(batch, "run");
        describe_selected_source_fixture(ctx, method);
        let mut bindings = Vec::new();
        crate::semantic_analysis::walk_block_stmts(
            method.body.as_ref().unwrap(),
            &mut |statement| {
                if let Stmt::VarDecl {
                    name,
                    binding: Some(binding),
                    ..
                } = statement
                    && name == "action"
                {
                    bindings.push(binding.clone());
                }
            },
        );
        let [binding] = bindings.as_slice() else {
            panic!("real action binding")
        };
        let shape = ctx
            .signatures
            .local_shape_by_binding(ctx.current_local_shapes, binding)
            .expect("solved retained action slot");
        let inputs = crate::shape_projection::retained_native_functional_input_shapes(
            shape,
            ctx.facts,
            ctx.representations,
        )
        .unwrap();
        assert!(inputs[0].optional_element_type().is_some(), "{shape:?}");
        let JavaType::Named { args, .. } = shape.nominal_java_type() else {
            panic!()
        };
        assert!(
            source_owner(&args[0], ctx) == source_owner(&inputs[0].java_ty, ctx)
                && source_owner(&args[0], ctx).is_some(),
            "storage domain does not rewrite the original generic input: {shape:?}"
        );
        let text = emitted(ctx, method);
        for token in [
            "__java_named_action_saved",
            "from_shared_fallible_fn",
            "with_java_reference_identity",
            "with_java_original_reference",
            "__java_named_action.accept_result",
            "__java_source_header",
        ] {
            assert!(text.contains(token), "missing {token}: {text}");
        }
        assert!(
            !text.contains("compile_error!") && !text.contains("requires nullable input storage"),
            "{text}"
        );
        assert!(
            text.contains("None => None"),
            "null Item maps without an early NPE: {text}"
        );
    }

    #[test]
    fn named_source_action_parameter_and_throwing_callback_use_checked_fallible_bridge() {
        let batch = prepared();
        for name in ["invoke", "throwing"] {
            let (ctx, _, method) = method(batch, name);
            describe_selected_source_fixture(ctx, method);
            let text = emitted(ctx, method);
            assert!(
                text.contains("__java_named_action.accept_result"),
                "{name}: {text}"
            );
            assert!(text.contains("try_advance_result"), "{name}: {text}");
            assert!(
                !text.contains("compile_error!") && !text.contains("??"),
                "{name}: {text}"
            );
        }
    }

    #[test]
    fn named_source_action_bridge_refuses_missing_original_nominal_forgery_and_backend_replacement()
    {
        let batch = prepared();
        let (ctx, env, method) = method(batch, "invoke");
        describe_selected_source_fixture(ctx, method);
        let call = invocation(method);
        let Expr::Call {
            receiver: Some(receiver),
            args,
            ..
        } = call
        else {
            panic!()
        };
        let actual_receiver = physical_call_value_shape(receiver, &env, ctx);
        let plan = SelectedNativeSpliteratorCall::checked(
            call,
            &actual_receiver,
            &env,
            ctx.expr_shape_context(),
        )
        .expect("genuine source producer selects native READ");
        let actual = physical_call_value_shape(&args[0], &env, ctx);
        let target = plan.argument().unwrap();
        let selected_actual =
            native_callback_inputs::SelectedCallbackInputs::retained(&actual, &env, ctx).unwrap();
        let [actual_input] = selected_actual.inputs(&actual, &env, ctx).unwrap() else {
            panic!()
        };
        let selected_read =
            native_callback_inputs::SelectedCallbackInputs::retained(target, &env, ctx).unwrap();
        let [read_input] = selected_read.inputs(target, &env, ctx).unwrap() else {
            panic!()
        };
        let owner = original_input(call, &args[0], &env, ctx).unwrap();
        let logical = crate::types::without_nullable(actual_input.nominal_java_type());
        let (recovered, _) = source_interface_checked_cast::callback_entry_value(
            logical,
            read_input,
            RustExpr::Var("actual_input".into()),
            ctx,
        )
        .unwrap();
        assert_ne!(
            actual_input.view, recovered.view,
            "the measured generic-storage/use-site distinction"
        );
        assert!(same_current_owning_source_input(
            actual_input,
            &recovered,
            &owner,
            ctx
        ));
        // A shared Rust display name is insufficient: preserve every physical
        // axis and require the current emitted owning SOURCE catalogue.
        let mut changed = actual_input.clone();
        changed.java_ty = crate::types::nullable_java_type(JavaType::Named {
            name: "Probe.Cursor".into(),
            args: vec![],
        });
        assert!(!same_current_owning_source_input(
            &changed, &recovered, &owner, ctx
        ));
        let mut changed = actual_input.clone();
        changed.native_allocation =
            crate::storage_strategy::StoragePlacement::new(true, true, false);
        let mut changed_recovered = recovered.clone();
        changed_recovered.native_allocation = changed.native_allocation;
        assert!(!same_current_owning_source_input(
            &changed,
            &changed_recovered,
            &owner,
            ctx
        ));
        let mut changed = actual_input.clone();
        changed.erased_reference_storage.require_canonical_at(&[]);
        let mut changed_recovered = recovered.clone();
        changed_recovered
            .erased_reference_storage
            .require_canonical_at(&[]);
        assert!(!same_current_owning_source_input(
            &changed,
            &changed_recovered,
            &owner,
            ctx
        ));
        let mut changed = actual_input.clone();
        changed.nested_native_allocations.push((
            vec![0],
            crate::storage_strategy::StoragePlacement::new(true, false, false),
        ));
        assert!(!same_current_owning_source_input(
            &changed, &recovered, &owner, ctx
        ));
        let mut changed = actual_input.clone();
        changed.ownership = OwnershipShape::SharedBorrow;
        assert!(!same_current_owning_source_input(
            &changed, &recovered, &owner, ctx
        ));
        let mut changed = actual_input.clone();
        changed.java_ty = crate::types::without_nullable(&changed.java_ty).clone();
        assert!(!same_current_owning_source_input(
            &changed, &recovered, &owner, ctx
        ));
        let absent_emission =
            std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default());
        let stale_header = LowerCtx {
            source_emission: &absent_emission,
            ..ctx
        };
        assert!(!same_current_owning_source_input(
            actual_input,
            &recovered,
            &owner,
            stale_header
        ));
        let mut changed_facts = ctx.facts.clone();
        for projection in &mut changed_facts.source_interface_projection_plans {
            projection.owned_rust_type.push_str("Stale");
        }
        let stale_header = LowerCtx {
            facts: &changed_facts,
            ..ctx
        };
        assert!(!same_current_owning_source_input(
            actual_input,
            &recovered,
            &owner,
            stale_header
        ));
        assert!(
            lower(call, &args[0], &actual, target, &plan, &env, ctx)
                .unwrap()
                .is_some()
        );
        let detached = LowerCtx {
            prepared_original_types: None,
            ..ctx
        };
        assert!(lower(call, &args[0], &actual, target, &plan, &env, detached).is_err());
        let mut forged = actual.clone();
        forged.retain_nominal_java_type(&JavaType::Named {
            name: "java.util.function.Consumer".into(),
            args: vec![JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            }],
        });
        assert!(lower(call, &args[0], &forged, target, &plan, &env, ctx).is_err());
        let mut changed_call = call.clone();
        let Expr::Call {
            args: changed_args, ..
        } = &mut changed_call
        else {
            panic!()
        };
        changed_args[0] = Expr::Literal(Literal::Null);
        assert!(lower(&changed_call, &args[0], &actual, target, &plan, &env, ctx).is_err());
        let mut facts = ctx.facts.clone();
        facts
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("java.util.function.Consumer".into()),
                method_name: "accept".into(),
                arg_count: Some(1),
                returns_result: true,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        let replaced = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(lower(call, &args[0], &actual, target, &plan, &env, replaced).is_err());
    }
}
