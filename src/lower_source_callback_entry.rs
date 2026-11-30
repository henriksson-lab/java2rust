//! A selected native SAM keeps its physical input ABI. Only an authenticated
//! original lambda may recover a separate SOURCE binding at invocation entry.
use super::*;

#[cfg(test)]
thread_local! { static ENTRY_TRACE_ENABLED: std::cell::Cell<bool> = const {std::cell::Cell::new(false)}; }
#[cfg(test)]
struct EntryTraceGuard(bool);
#[cfg(test)]
impl EntryTraceGuard {
    fn enable() -> Self {
        Self(ENTRY_TRACE_ENABLED.with(|enabled| enabled.replace(true)))
    }
}
#[cfg(test)]
impl Drop for EntryTraceGuard {
    fn drop(&mut self) {
        ENTRY_TRACE_ENABLED.with(|enabled| enabled.set(self.0));
    }
}
#[cfg(test)]
struct EntryTrace {
    scope: &'static str,
    stage: &'static str,
    enabled: bool,
    accepted: bool,
}
#[cfg(test)]
impl EntryTrace {
    fn new(scope: &'static str) -> Self {
        Self {
            scope,
            stage: "begin",
            enabled: ENTRY_TRACE_ENABLED.with(|enabled| enabled.get()),
            accepted: false,
        }
    }
    fn stage(&mut self, stage: &'static str) {
        self.stage = stage;
    }
    fn detail(&self, label: &'static str, value: &impl std::fmt::Debug) {
        if self.enabled {
            let text = format!("{value:?}");
            let bounded = text.chars().take(2400).collect::<String>();
            eprintln!(
                "CALLBACK_ENTRY_DETAIL scope={} stage={} {label}={bounded}",
                self.scope, self.stage
            );
        }
    }
    fn accept(&mut self) {
        self.accepted = true;
        if self.enabled {
            eprintln!("CALLBACK_ENTRY_ACCEPT scope={}", self.scope);
        }
    }
}
#[cfg(test)]
impl Drop for EntryTrace {
    fn drop(&mut self) {
        if self.enabled && !self.accepted {
            eprintln!(
                "CALLBACK_ENTRY_REFUSAL scope={} stage={}",
                self.scope, self.stage
            );
        }
    }
}
macro_rules! entry_stage {
    ($trace:ident,$stage:literal) => {
        #[cfg(test)]
        $trace.stage($stage);
    };
}
macro_rules! entry_detail {
    ($trace:ident,$label:literal,$value:expr) => {
        #[cfg(test)]
        $trace.detail($label, $value);
    };
}

#[derive(Clone)]
pub(super) struct Entry {
    physical: Vec<RustSlotShape>,
    body: Vec<RustSlotShape>,
    targets: Vec<Option<JavaType>>,
}

/// Minted only after a sealed original native receiver and any explicit
/// lambda input bind to the same SOURCE declaration as the current target.
struct OriginalSourceInput {
    original_owner: String,
    current_target: JavaType,
}
impl OriginalSourceInput {
    fn matches_target(&self, index: usize, target: &JavaType, ctx: LowerCtx) -> bool {
        if index != 0 || target != &self.current_target {
            return false;
        }
        let JavaType::Named { name, args } = target else {
            return false;
        };
        if !args.is_empty() {
            return false;
        }
        ctx.representations
            .current_source_declaration_in_program(name, ctx.facts, ctx.support_local_type_program)
            .and_then(|owner| owner.source_names.as_ref())
            .is_some_and(|names| names.canonical == self.original_owner)
    }
}

/// Native declaration selection and ORIGINAL TYPE binding are independent
/// obligations. A mutable nominal slot alone cannot supply this witness.
fn original_spliterator_input(
    method: &MethodDecl,
    saved: &crate::original_string_type_binding::PreparedOriginalMethod<'_>,
    site: &crate::original_java_authority::OriginalFunctionalSiteId,
    parent: &RustSlotShape,
    inputs: &native_callback_inputs::SelectedCallbackInputs<'_>,
    logical: &[JavaType],
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(Expr, Expr, OriginalSourceInput)> {
    #[cfg(test)]
    let mut trace = EntryTrace::new("original-native-input");
    entry_detail!(trace, "method", &method.name);
    entry_detail!(trace, "logical", &logical);
    use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType, NativeFacet};
    fn calls(
        method: &MethodDecl,
        site: &crate::original_java_authority::OriginalFunctionalSiteId,
    ) -> Option<Vec<Expr>> {
        let mut out = Vec::new();
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref()?, &mut |expr| {
            if let Expr::Call { args, .. } = expr
                && args.iter().any(|arg| {
                    matches!(arg, Expr::Lambda { origin, .. }
                    if origin.original_site() == Some(site))
                })
            {
                out.push(expr.clone());
            }
        });
        Some(out)
    }
    entry_stage!(trace, "original-input-arity");
    if logical.len() != 1 {
        return None;
    }
    entry_stage!(trace, "original-parent-call");
    let original = calls(saved.method, site)?;
    entry_stage!(trace, "current-parent-call");
    let current = calls(method, site)?;
    entry_stage!(trace, "unique-parent-calls");
    if original.len() != 1 || current.len() != 1 {
        return None;
    }
    let Expr::Call {
        receiver: Some(original_receiver),
        args,
        ..
    } = &original[0]
    else {
        return None;
    };
    if args.len() != 1 {
        return None;
    }
    entry_stage!(trace, "original-receiver-var");
    let Expr::Var(original_name, original_origin) = original_receiver.as_ref() else {
        return None;
    };
    let Expr::Call {
        receiver: Some(current_receiver),
        ..
    } = &current[0]
    else {
        return None;
    };
    let Expr::Var(current_name, current_origin) = current_receiver.as_ref() else {
        return None;
    };
    entry_stage!(trace, "receiver-value-site");
    if original_name != current_name || original_origin != current_origin {
        return None;
    }
    entry_stage!(trace, "current-receiver-binding");
    let binding = env.binding_id(current_name)?;
    entry_detail!(trace, "binding", &binding);
    // Var owns a VALUE site, not a BindingId. The live frame supplies the ID;
    // sealed deterministic declaration replay must select that exact ID too.
    // Refuse duplicate names rather than guess an original lexical shadow.
    let mut declarations = saved
        .method
        .params
        .iter()
        .filter(|param| param.name == *original_name || param.source_name == *original_name)
        .map(|param| (param.binding.as_ref(), &param.ty))
        .collect::<Vec<_>>();
    let mut local_declarations = Vec::new();
    crate::semantic_analysis::walk_block_stmts(saved.method.body.as_ref()?, &mut |stmt| {
        if let Stmt::VarDecl {
            ty,
            name,
            source_name,
            binding,
            ..
        } = stmt
            && (name == original_name || source_name == original_name)
        {
            local_declarations.push((binding.clone(), ty.clone()));
        }
    });
    declarations.extend(
        local_declarations
            .iter()
            .map(|(binding, ty)| (binding.as_ref(), ty)),
    );
    entry_stage!(trace, "unique-replayed-declaration");
    entry_detail!(trace, "declarations", &declarations);
    let [(Some(selected), declared)] = declarations.as_slice() else {
        return None;
    };
    entry_stage!(trace, "binding-frame-equality");
    if *selected != binding {
        return None;
    }
    entry_stage!(trace, "original-hierarchy");
    let prepared = ctx.prepared_original_types?;
    let units = prepared.units().iter().collect::<Vec<_>>();
    let owner_scope = prepared.hierarchy_owner_scope();
    let (mut hierarchy, _) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, owner_scope.as_ref());
    entry_stage!(trace, "bind-original-receiver-type");
    let bound = hierarchy
        .bind_original_method_type(
            saved.unit,
            &saved.owner.source_names.as_ref()?.canonical,
            saved.method,
            declared,
        )
        .ok()?;
    entry_stage!(trace, "native-original-receiver");
    entry_detail!(trace, "bound-receiver", &bound);
    let BoundType::Named {
        owner: BoundOwner::Native(NativeFacet::Object),
        args,
    } = bound
    else {
        return None;
    };
    entry_stage!(trace, "closed-source-original-item");
    let [
        BoundType::Named {
            owner: BoundOwner::Source(original_item),
            args,
        },
    ] = args.as_slice()
    else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(&logical[0]) else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    entry_stage!(trace, "current-source-item-lease");
    let declaration = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    entry_stage!(trace, "canonical-item-equality");
    entry_detail!(
        trace,
        "current-canonical",
        &declaration.source_names.as_ref().map(|n| &n.canonical)
    );
    entry_detail!(trace, "original-canonical", original_item);
    if &declaration.source_names.as_ref()?.canonical != original_item {
        return None;
    }
    let Expr::Call {
        args: original_args,
        ..
    } = &original[0]
    else {
        return None;
    };
    let [Expr::Lambda { params, .. }] = original_args.as_slice() else {
        return None;
    };
    let [parameter] = params.as_slice() else {
        return None;
    };
    entry_stage!(trace, "original-explicit-input-type");
    if let Some(written) = &parameter.ty {
        entry_detail!(trace, "explicit-written", written);
        let explicit = hierarchy
            .bind_original_method_type(
                saved.unit,
                &saved.owner.source_names.as_ref()?.canonical,
                saved.method,
                written,
            )
            .ok()?;
        entry_detail!(trace, "explicit-bound", &explicit);
        if !matches!(explicit, BoundType::Named {owner: BoundOwner::Source(ref owner), ref args}
            if owner == original_item && args.is_empty())
        {
            return None;
        }
    }
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = &current[0]
    else {
        return None;
    };
    entry_stage!(trace, "current-native-call");
    let actual = physical_call_value_shape(receiver, env, ctx);
    entry_stage!(trace, "checked-native-call");
    entry_detail!(trace, "actual-receiver", &actual);
    #[cfg(test)]
    if trace.enabled {
        let checked = crate::native_spliterator_call::SelectedNativeSpliteratorCall::checked(
            &current[0],
            &actual,
            env,
            ctx.expr_shape_context(),
        );
        if let Err(reason) = checked {
            trace.detail("native-call-refusal", &reason);
        }
    }
    let selected = crate::native_spliterator_call::SelectedNativeSpliteratorCall::select(
        &current[0],
        &actual,
        env,
        ctx.expr_shape_context(),
    )?;
    if !matches!(
        selected.operation(),
        crate::native_spliterator_call::Operation::Advance
            | crate::native_spliterator_call::Operation::Bulk
    ) {
        return None;
    }
    // The actual selected call must request the same complete native Action
    // carrier as this callback entry (including its nominal logical schema).
    entry_stage!(trace, "selected-action-equality");
    entry_detail!(trace, "actual-action", &selected.argument());
    entry_detail!(trace, "requested-parent", parent);
    inputs.inputs(selected.argument()?, env, ctx)?;
    entry_stage!(trace, "selected-parent-replay");
    inputs.inputs(parent, env, ctx)?;
    #[cfg(test)]
    trace.accept();
    Some((
        original.into_iter().next()?,
        current.into_iter().next()?,
        OriginalSourceInput {
            original_owner: original_item.clone(),
            current_target: crate::types::without_nullable(&logical[0]).clone(),
        },
    ))
}

impl Entry {
    pub(super) fn select(
        arg: &Expr,
        parent: &RustSlotShape,
        inputs: &native_callback_inputs::SelectedCallbackInputs<'_>,
        returns_result: bool,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> Option<Self> {
        #[cfg(test)]
        let mut trace = EntryTrace::new("entry");
        entry_detail!(trace, "method", &ctx.current_method_decl.map(|m| &m.name));
        // Recovery can throw at invocation entry. Do not inherit the creator's
        // panic policy or fabricate a fallible native callback ABI.
        entry_stage!(trace, "callback-result-abi");
        if !returns_result {
            return None;
        }
        entry_stage!(trace, "actual-lambda");
        let Expr::Lambda { params, origin, .. } = arg else {
            return None;
        };
        entry_stage!(trace, "physical-input-replay");
        let physical = inputs.inputs(parent, env, ctx)?.to_vec();
        entry_stage!(trace, "nominal-model-inputs");
        let logical = inputs.void_logical_inputs(parent, env, ctx)?;
        entry_stage!(trace, "source-input-candidate");
        entry_detail!(trace, "physical", &physical);
        entry_detail!(trace, "logical", &logical);
        if !physical.iter().zip(&logical).any(|(physical, logical)| {
            physical.dispatch == DispatchShape::ErasedObject
                && matches!(crate::types::without_nullable(logical), JavaType::Named { name, args }
                    if args.is_empty() && ctx.source_symbols.has_source_type(name))
        }) {
            return None;
        }
        entry_stage!(trace, "original-lambda-site");
        let site = origin.original_site()?;
        entry_stage!(trace, "owning-method");
        entry_detail!(trace, "site", &site);
        let method = ctx.current_method_decl?;
        let declaration = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        entry_stage!(trace, "original-method-selection");
        let original = ctx
            .prepared_original_types?
            .selected_original_method(declaration)?;
        entry_stage!(trace, "current-owner-lease");
        let current_owner = ctx.representations.current_source_declaration_in_program(
            ctx.current_type?,
            ctx.facts,
            ctx.support_local_type_program,
        )?;
        entry_stage!(trace, "owner-original-identity");
        entry_detail!(
            trace,
            "current-owner",
            &current_owner.source_names.as_ref().map(|n| &n.canonical)
        );
        entry_detail!(
            trace,
            "saved-owner",
            &original.owner.source_names.as_ref().map(|n| &n.canonical)
        );
        if current_owner.original_declaration != original.owner.original_declaration
            || current_owner.source_names != original.owner.source_names
        {
            return None;
        }
        entry_stage!(trace, "deterministic-binding-replay");
        let binding_unit = crate::resolve::replay_local_binding_annotations(original.unit);
        let mut replayed = binding_unit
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
        entry_stage!(trace, "unique-replayed-method");
        let replayed_method = replayed.next()?;
        if replayed.next().is_some() {
            return None;
        }
        let saved = crate::original_string_type_binding::PreparedOriginalMethod {
            unit: original.unit,
            owner: original.owner,
            method: replayed_method,
        };
        entry_stage!(trace, "original-native-input-proof");
        let (mut original_call, current_call, original_input) =
            original_spliterator_input(method, &saved, site, parent, inputs, &logical, env, ctx)?;
        entry_stage!(trace, "saved-lambda-membership");
        let mut original = Vec::new();
        crate::semantic_analysis::walk_block_exprs(saved.method.body.as_ref()?, &mut |expr| {
            if let Expr::Lambda { origin, .. } = expr
                && origin.original_site() == Some(site)
            {
                original.push(expr.clone());
            }
        });
        if original.len() != 1 {
            return None;
        }
        entry_stage!(trace, "current-lambda-membership");
        let mut current = Vec::new();
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref()?, &mut |expr| {
            if let Expr::Lambda { origin, .. } = expr
                && origin.original_site() == Some(site)
            {
                current.push(expr.clone());
            }
        });
        if current.len() != 1 || current.first()? != arg {
            return None;
        }
        let Expr::Lambda {
            params: original_params,
            ..
        } = original.first_mut()?
        else {
            return None;
        };
        entry_stage!(trace, "lambda-arity");
        if params.len() != physical.len()
            || params.len() != logical.len()
            || params.len() != original_params.len()
        {
            return None;
        }
        let mut body = physical.clone();
        let mut targets = vec![None; params.len()];
        for (index, ((param, original), logical)) in params
            .iter()
            .zip(original_params.iter_mut())
            .zip(&logical)
            .enumerate()
        {
            let logical = crate::types::without_nullable(logical);
            // The original TYPE witness already checked explicitness and
            // bound the written input in its own caller scope. Rebinding its
            // short spelling in the current qualified scope loses that proof.
            // Explicit Object/binders/foreign owners never mint this witness.
            let source_target = original_input.matches_target(index, logical, ctx)
                && physical[index].dispatch == DispatchShape::ErasedObject
                && !java_type_is_in_scope_type_parameter(logical, ctx)
                && matches!(logical, JavaType::Named { args, .. } if args.is_empty());
            if source_target {
                entry_stage!(trace, "source-header-projection");
                entry_detail!(trace, "projection-target", logical);
                entry_detail!(trace, "projection-source", &physical[index]);
                #[cfg(test)]
                if trace.enabled {
                    trace.detail(
                        "projection-plans",
                        &ctx.facts
                            .source_interface_projection_plans
                            .iter()
                            .map(|p| (&p.target, &p.canonical_copy_contract))
                            .collect::<Vec<_>>(),
                    );
                }
                let (produced, _) = source_interface_checked_cast::callback_entry_value(
                    logical,
                    &physical[index],
                    RustExpr::Var("__java_entry_probe".into()),
                    ctx,
                )?;
                body[index] = produced;
                targets[index] = Some(logical.clone());
            }
            entry_stage!(trace, "original-parameter-annotation");
            entry_detail!(trace, "saved-parameter", original);
            entry_detail!(trace, "current-parameter", param);
            if original.ty.is_none() {
                // Resolution may annotate an originally implicit parameter.
                // Only the exact selected logical or physical input descriptor
                // may account for that change. All body/binding/origin metadata
                // is still compared against the saved original below.
                if param.ty.as_ref().is_some_and(|ty| {
                    !same_concrete_java_type(ty, logical)
                        && !callback_source_input_alias_matches(ty, logical, ctx)
                        && !same_concrete_java_type(ty, &physical[index].java_ty)
                        && !physical[index]
                            .optional_element_type()
                            .as_ref()
                            .is_some_and(|inner| same_concrete_java_type(ty, inner))
                }) {
                    return None;
                }
                original.ty = param.ty.clone();
            } else if targets[index].is_some() {
                // ORIGINAL explicit SOURCE type was separately bound above.
                // Qualified resolver spelling may change, explicitness may not.
                let current = param.ty.as_ref()?;
                if !same_concrete_java_type(current, logical)
                    && !callback_source_input_alias_matches(current, logical, ctx)
                {
                    return None;
                }
                original.ty = Some(current.clone());
            }
            if targets[index].is_none()
                && callback_lambda_param_shape(param, index, Some(&physical), ctx)
                    != physical[index]
            {
                return None;
            }
        }
        entry_stage!(trace, "original-lambda-syntax");
        entry_detail!(trace, "saved-lambda", &original[0]);
        entry_detail!(trace, "current-lambda", arg);
        if targets.iter().all(Option::is_none)
            || !crate::signature::same_original_expression_for_native_callback(arg, &original[0])
        {
            return None;
        }
        let Expr::Call { args, .. } = &mut original_call else {
            return None;
        };
        let [saved_lambda] = args.as_mut_slice() else {
            return None;
        };
        *saved_lambda = original[0].clone();
        entry_stage!(trace, "original-parent-call-syntax");
        if !crate::signature::same_original_expression_for_native_callback(
            &original_call,
            &current_call,
        ) {
            return None;
        }
        #[cfg(test)]
        trace.accept();
        Some(Self {
            physical,
            body,
            targets,
        })
    }

    pub(super) fn body_shape(&self, index: usize) -> &RustSlotShape {
        &self.body[index]
    }
    pub(super) fn physical_shape(&self, index: usize) -> &RustSlotShape {
        &self.physical[index]
    }

    pub(super) fn wrap(&self, mut closure: RustExpr, env: &ShapeEnv, ctx: LowerCtx) -> RustExpr {
        let RustExpr::Closure {
            params,
            body: RustClosureBody::Expr(body),
            ..
        } = &mut closure
        else {
            unreachable!("original lambda lowering produces a closure")
        };
        let original_patterns = params.iter().map(|p| p.pattern.clone()).collect::<Vec<_>>();
        let mut prefix = Vec::new();
        for (index, target) in self.targets.iter().enumerate() {
            let Some(target) = target else { continue };
            let original = original_patterns[index]
                .strip_prefix("mut ")
                .unwrap_or(&original_patterns[index]);
            let mut name = format!("__java_callback_physical_{index}");
            while original_patterns
                .iter()
                .any(|p| p.strip_prefix("mut ").unwrap_or(p) == name)
                || env.local_shapes().any(|(candidate, _)| candidate == name)
            {
                name.push('_');
            }
            params[index].pattern = name.clone();
            params[index].ty = Some(render_callback_param_type(&self.physical[index], ctx));
            let Some((produced, value)) = source_interface_checked_cast::callback_entry_value(
                target,
                &self.physical[index],
                RustExpr::Var(name),
                ctx,
            ) else {
                return native_callback_input_refusal(
                    ctx,
                    "native callback SOURCE entry lost its current owning projection",
                );
            };
            if produced != self.body[index] {
                return native_callback_input_refusal(
                    ctx,
                    "native callback SOURCE entry changed its current physical header",
                );
            }
            prefix.push(RustStmt::Let {
                // The recovered owning SOURCE box can require &mut self even
                // when the erased Rust ABI parameter is an immutable binding.
                mutable: true,
                name: original.into(),
                ty: None,
                value: Some(value),
            });
        }
        let original = std::mem::replace(body, Box::new(RustExpr::Tuple(vec![])));
        *body = Box::new(RustExpr::Block {
            stmts: prefix,
            tail: Some(original),
        });
        closure
    }
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.Spliterator;
import java.util.function.Consumer;
class Probe {
 interface Item {int read();int next();}
 static class Cell implements Item {int value; public Cell(){} public int read(){return value;} public int next(){return ++value;}}
 static Item owned(){return new Cell();}
 interface OtherItem {int read();}
 static class OtherCell implements OtherItem {public OtherCell(){} public int read(){return 2;}}
 static class Cursor implements Spliterator<Item> {
   Item item; int remaining;
   public Cursor(Item value){item=value;remaining=1;}
   public boolean tryAdvance(Consumer<? super Item> action){
     java.util.Objects.requireNonNull(action);
     if(remaining==0)return false;
     remaining=0;action.accept(item);return true;
   }
   public void forEachRemaining(Consumer<? super Item> action){
     java.util.Objects.requireNonNull(action);
     while(remaining>0){remaining=0;action.accept(item);}
   }
   public Spliterator<Item> trySplit(){return null;}
   public long estimateSize(){return remaining;}
   public int characteristics(){return Spliterator.SIZED;}
 }
 static class OtherCursor implements Spliterator<OtherItem> {
   OtherItem item;int remaining;
   public OtherCursor(OtherItem value){item=value;remaining=1;}
   public boolean tryAdvance(Consumer<? super OtherItem> action){
     java.util.Objects.requireNonNull(action);
     if(remaining==0)return false;remaining=0;action.accept(item);return true;
   }
   public void forEachRemaining(Consumer<? super OtherItem> action){
     java.util.Objects.requireNonNull(action);
     while(remaining>0){remaining=0;action.accept(item);}
   }
   public Spliterator<OtherItem> trySplit(){return null;}
   public long estimateSize(){return remaining;}
   public int characteristics(){return Spliterator.SIZED;}
 }
 static class ObjectCursor implements Spliterator<Object> {
   public ObjectCursor(){}
   public boolean tryAdvance(Consumer<? super Object> action){
     java.util.Objects.requireNonNull(action);return false;
   }
   public void forEachRemaining(Consumer<? super Object> action){java.util.Objects.requireNonNull(action);}
   public Spliterator<Object> trySplit(){return null;}
   public long estimateSize(){return 0;}
   public int characteristics(){return Spliterator.SIZED;}
 }
 static boolean implicit(Spliterator<Item> cursor,Item[] accepted){
   return cursor.tryAdvance(value->{accepted[0]=value;if(value!=null)value.next();});
 }
 static boolean explicit(Spliterator<Item> cursor,Item[] accepted){
   return cursor.tryAdvance((Item value)->{accepted[0]=value;if(value!=null)value.next();});
 }
 static boolean objects(Spliterator<Item> cursor,Object[] accepted){
   return cursor.tryAdvance((Object value)->accepted[0]=value);
 }
 static boolean objectsImplicit(Spliterator<Object> cursor,Object[] accepted){
   return cursor.tryAdvance(value->accepted[0]=value);
 }
 static boolean otherImplicit(Spliterator<OtherItem> cursor,Object[] accepted){
   return cursor.tryAdvance(value->accepted[0]=value);
 }
 static <Item> boolean generic(Spliterator<Item> cursor,Object[] accepted){
   return cursor.tryAdvance(value->accepted[0]=value);
 }
 static boolean exercise(){
   Item[] accepted=new Item[1];Object[] seen=new Object[1];
   Spliterator<Item> first=new Cursor(new Cell());
   boolean a=implicit(first,accepted);
   Spliterator<Item> second=new Cursor(null);
   boolean b=explicit(second,accepted);
   Spliterator<Item> third=new Cursor(new Cell());
   boolean c=objects(third,seen);
   Spliterator<Object> any=new ObjectCursor();
   boolean d=objectsImplicit(any,seen);
   Spliterator<OtherItem> other=new OtherCursor(new OtherCell());
   boolean e=otherImplicit(other,seen);
   return a||b||c||d||e;
 }
}
"#;
    fn context(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("Probe.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "Probe", name)
    }
    fn action_for_call<'a>(
        method: &'a MethodDecl,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> (&'a Expr, RustSlotShape) {
        let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original native call")
        };
        let Expr::Call {
            receiver: Some(receiver),
            args,
            ..
        } = call
        else {
            panic!("native instance call")
        };
        let actual = physical_call_value_shape(receiver, env, ctx);
        let selected = crate::native_spliterator_call::SelectedNativeSpliteratorCall::checked(
            call,
            &actual,
            env,
            ctx.expr_shape_context(),
        )
        .unwrap_or_else(|reason| {
            eprintln!("CALLBACK_NATIVE_SETUP method={} owner={:?} reason={reason}",method.name,ctx.current_type);
            let inventory=ctx.signatures.native_contract_inventory();
            eprintln!("CALLBACK_NATIVE_CATALOG origins={} retained={}",
                inventory.source_spliterator_view_origins.len(),inventory.retained_source_providers.len());
            for plan in inventory.source_spliterator_plans.iter().take(12) {
                eprintln!("CALLBACK_PROVIDER owner={} original={} item={:?} physical={:?} demand={:?} readiness={:?} ops={:?}",
                    plan.owner,plan.ancestry.original_owner,plan.native_item_slot,plan.physical_native_split,
                    plan.provider_storage_demand,plan.readiness,
                    plan.operations.iter().map(|op|(op.operation,&op.selection)).collect::<Vec<_>>());
            }
            for (name,row) in ctx.facts.source_spliterator_ancestry.declarations.iter().take(12) {
                eprintln!("CALLBACK_ORIGINAL_PROVIDER name={name} outcome={:?}",row.outcome);
            }
            panic!("actual selected native Spliterator call: {reason}; receiver={actual:?}")
        });
        (
            &args[0],
            selected.argument().expect("native Action ABI").clone(),
        )
    }

    #[test]
    fn selected_source_callback_entry_preserves_erased_abi_and_original_source_binding() {
        let _trace = EntryTraceGuard::enable();
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("Probe.java", SOURCE)]);
        for name in ["implicit", "explicit"] {
            eprintln!("CALLBACK_ENTRY_CASE name={name}");
            let (ctx, env, method) =
                native_path_original_contracts::prepared_batch_method(batch, "Probe", name);
            let (lambda, action) = action_for_call(method, &env, ctx);
            let selected =
                native_callback_inputs::SelectedCallbackInputs::retained(&action, &env, ctx)
                    .expect("actual retained native Action");
            let entry = Entry::select(lambda, &action, &selected, true, &env, ctx)
                .expect("original logical SOURCE entry proof");
            assert_eq!(entry.physical[0].dispatch, DispatchShape::ErasedObject);
            assert_ne!(entry.body[0].dispatch, DispatchShape::ErasedObject);
            let callback = lower_functional_callback_with_selected_inputs(
                lambda,
                &action,
                true,
                &env,
                ctx,
                Some(&selected),
            );
            let text = emit::emit_expr(&callback);
            assert!(
                text.contains("__java_callback_physical_0"),
                "{name}: {text}"
            );
            assert!(
                text.contains("let mut value ="),
                "stateful SOURCE method needs a mutable recovered binding: {text}"
            );
            assert!(
                text.contains("_positive(") && text.contains("Some(false)"),
                "{name}: {text}"
            );
            assert!(
                text.contains("return Err(JavaException::new(\"ClassCastException\""),
                "{text}"
            );
            assert!(
                text.contains("original reference capability is not proved"),
                "{text}"
            );
            assert!(
                !text.contains("compile_error!") && !text.contains("java_clone_erased_object_ref"),
                "{text}"
            );
            if entry.physical[0].optional_element_type().is_some() {
                assert!(
                    text.contains(".as_ref()") && text.contains("None => None"),
                    "null maps before the original body/null test: {text}"
                );
            }
            // Check the value-level nullable shell independently of whether
            // this particular external parameter acquired a nullable domain.
            // This is not a claim that a new producer has that physical ABI.
            let mut nullable = entry.physical[0].clone();
            nullable.java_ty = crate::types::nullable_java_type(nullable.java_ty.clone());
            let (mapped, value) = source_interface_checked_cast::callback_entry_value(
                entry.targets[0].as_ref().unwrap(),
                &nullable,
                RustExpr::Var("physical_input".into()),
                ctx,
            )
            .unwrap();
            let projection = emit::emit_expr(&value);
            assert!(mapped.optional_element_type().is_some());
            assert!(
                projection.starts_with("match (physical_input).as_ref() { None => None"),
                "{projection}"
            );
            assert!(!projection.contains("NullPointerException"), "{projection}");
            let helpers = emit::emit_file(&RustFile {
                items: source_interface_checked_cast::support(ctx),
            });
            assert!(
                helpers.contains("pub fn")
                    && helpers.contains("_positive<")
                    && helpers.contains("java_source_interface_projection_type_test"),
                "the no-explicit-cast source must publish both entry factory and predicate: {helpers}"
            );
            let mut nonnull = entry.physical[0].clone();
            if let Some(payload) = nonnull.optional_element_type() {
                nonnull = crate::conversion_plan::optional_element_slot_shape(&nonnull, payload);
            }
            let (_, once) = source_interface_checked_cast::callback_entry_value(
                entry.targets[0].as_ref().unwrap(),
                &nonnull,
                RustExpr::raw_leaf("take_input()"),
                ctx,
            )
            .unwrap();
            let once = emit::emit_expr(&once);
            assert_eq!(once.matches("take_input()").count(), 1, "{once}");
            assert!(
                once.contains("let __java_entry_input = &(take_input())"),
                "{once}"
            );
            let owner = find_context_type_decl_by_erased_name(ctx, "Probe").unwrap();
            let whole = emit::emit_file(&RustFile {
                items: vec![RustItem::Function(lower_method(
                    ctx.program,
                    owner,
                    method,
                    ctx,
                ))],
            });
            assert!(
                whole.contains("__java_callback_physical_0") && !whole.contains("compile_error!"),
                "{whole}"
            );
        }
    }

    #[test]
    fn packaged_original_callback_entry_uses_canonical_owner_and_replayed_bindings() {
        let source = format!("package pkg;\n{SOURCE}");
        let batch = native_path_original_contracts::prepared_original_batch(vec![(
            "pkg/Probe.java",
            &source,
        )]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "pkg.Probe", "implicit");
        let (lambda, action) = action_for_call(method, &env, ctx);
        let selected =
            native_callback_inputs::SelectedCallbackInputs::retained(&action, &env, ctx).unwrap();
        let entry = Entry::select(lambda, &action, &selected, true, &env, ctx)
            .expect("raw owner name Probe must bind in canonical original scope pkg.Probe");
        assert_ne!(entry.body[0].dispatch, DispatchShape::ErasedObject);
        let text = emit::emit_expr(&lower_functional_callback_with_selected_inputs(
            lambda,
            &action,
            true,
            &env,
            ctx,
            Some(&selected),
        ));
        assert!(
            text.contains("__java_callback_physical_0") && !text.contains("compile_error!"),
            "{text}"
        );
    }

    #[test]
    fn explicit_object_callback_does_not_acquire_source_entry_cast() {
        let (ctx, env, method) = context("objects");
        let (lambda, action) = action_for_call(method, &env, ctx);
        let selected =
            native_callback_inputs::SelectedCallbackInputs::retained(&action, &env, ctx).unwrap();
        assert!(Entry::select(lambda, &action, &selected, true, &env, ctx).is_none());
        let callback = lower_functional_callback_with_selected_inputs(
            lambda,
            &action,
            true,
            &env,
            ctx,
            Some(&selected),
        );
        let text = emit::emit_expr(&callback);
        assert!(
            !text.contains("__java_callback_physical_") && !text.contains("_positive("),
            "{text}"
        );
    }

    fn forged_item_parent(action: &RustSlotShape, item: &str) -> RustSlotShape {
        let mut forged = action.clone();
        let mut nominal = action.nominal_java_type().clone();
        let JavaType::Named { args, .. } = crate::types::without_nullable(&nominal) else {
            panic!("native Action nominal")
        };
        assert_eq!(args.len(), 1);
        let payload = JavaType::Named {
            name: "java.util.function.Consumer".into(),
            args: vec![JavaType::Wildcard(Some(
                crate::java_ir::WildcardBound::Super(Box::new(JavaType::Named {
                    name: item.into(),
                    args: vec![],
                })),
            ))],
        };
        nominal = if action.optional_element_type().is_some() {
            crate::types::nullable_java_type(payload)
        } else {
            payload
        };
        forged.retain_nominal_java_type(&nominal);
        assert_eq!(
            action.java_ty, forged.java_ty,
            "physical generic ABI is unchanged"
        );
        forged
    }

    #[test]
    fn original_callback_input_refuses_nominal_forgery_and_foreign_same_leaf() {
        let _trace = EntryTraceGuard::enable();
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("Probe.java", SOURCE)]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "Probe", "other_implicit");
        let (lambda, action) = action_for_call(method, &env, ctx);
        let forged = forged_item_parent(&action, "Probe.Item");
        let selected = native_callback_inputs::SelectedCallbackInputs::retained(&forged, &env, ctx)
            .expect("a modified native nominal slot still replays its physical ABI");
        assert!(
            Entry::select(lambda, &forged, &selected, true, &env, ctx).is_none(),
            "immutable original Spliterator<OtherItem> is not Spliterator<Item>"
        );

        // The separate Object provider is real SOURCE syntax, but the
        // current physical-native-split schema deliberately excludes External
        // Item descriptors. Record that boundary; do not pretend it selected
        // an owning native Action ABI or that Object is inherently unsupported.
        let (object_ctx, object_env, object_method) =
            native_path_original_contracts::prepared_batch_method(
                batch,
                "Probe",
                "objects_implicit",
            );
        let Stmt::Return(Some(
            object_call @ Expr::Call {
                receiver: Some(receiver),
                args,
                ..
            },
        )) = &object_method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original Object call")
        };
        let actual = physical_call_value_shape(receiver, &object_env, object_ctx);
        assert!(
            crate::native_spliterator_call::SelectedNativeSpliteratorCall::select(
                object_call,
                &actual,
                &object_env,
                object_ctx.expr_shape_context()
            )
            .is_none(),
            "Object Item has no admitted physical native protocol in this batch"
        );
        assert!(
            Entry::select(&args[0], &forged, &selected, true, &object_env, object_ctx).is_none(),
            "an original Object lambda cannot borrow a different SOURCE input certificate"
        );

        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "Probe", "generic");
        let Stmt::Return(Some(Expr::Call { args, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original generic native call")
        };
        let lambda = &args[0];
        // Adversarial metadata reuses the same actual erased Action ABI; the
        // saved method binder must still prevent a SOURCE input certificate.
        let forged = forged_item_parent(&action, "Probe.Item");
        let selected = native_callback_inputs::SelectedCallbackInputs::retained(&forged, &env, ctx)
            .expect("nominal SOURCE substitution alone is not a method-binder proof");
        assert!(Entry::select(lambda, &forged, &selected, true, &env, ctx).is_none());

        // This synthetic duplicate-name packet currently has no original
        // TYPE transport through controlled qualification. It is an explicit
        // nonadmission control, not a purported native foreign-item positive.
        // Reuse the genuine admitted OtherItem Action only as an adversarial
        // erased ABI donor; changing nominal metadata never supplies lineage.
        let donor_action = action;
        let (ctx, env, method) = foreign_same_leaf_context();
        let Stmt::Return(Some(
            call @ Expr::Call {
                receiver: Some(receiver),
                args,
                ..
            },
        )) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original foreign Item call")
        };
        let actual = physical_call_value_shape(receiver, &env, ctx);
        assert!(
            crate::native_spliterator_call::SelectedNativeSpliteratorCall::select(
                call,
                &actual,
                &env,
                ctx.expr_shape_context()
            )
            .is_none(),
            "known duplicate-name TYPE normalization gap must not fabricate a native protocol"
        );
        for candidate in ["foreign.Item", "local.Item"] {
            let forged = forged_item_parent(&donor_action, candidate);
            let selected =
                native_callback_inputs::SelectedCallbackInputs::retained(&forged, &env, ctx)
                    .expect(
                        "adversarial nominal metadata preserves the selected erased Action ABI",
                    );
            assert!(
                Entry::select(&args[0], &forged, &selected, true, &env, ctx).is_none(),
                "unproved original foreign receiver cannot borrow forged input {candidate}"
            );
        }
    }

    fn foreign_same_leaf_context() -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let foreign = r#"package foreign;public interface Item {int read();
            class Cell implements Item {public Cell(){} public int read(){return 1;}}}"#;
        let local = r#"package local; public interface Item {int read();
            class Cell implements Item {public Cell(){} public int read(){return 1;}}}"#;
        let caller = r#"package caller;import java.util.Spliterator;
            import java.util.function.Consumer;import foreign.Item;
            class Probe {static local.Item local(){return new local.Item.Cell();}
             static class Cursor implements Spliterator<Item> {
              Item item;int remaining;
              public Cursor(Item value){item=value;remaining=1;}
              public boolean tryAdvance(Consumer<? super Item> action){
               java.util.Objects.requireNonNull(action);
               if(remaining==0)return false;remaining=0;action.accept(item);return true;}
              public void forEachRemaining(Consumer<? super Item> action){
               java.util.Objects.requireNonNull(action);
               while(remaining>0){remaining=0;action.accept(item);}}
              public Spliterator<Item> trySplit(){return null;}
              public long estimateSize(){return remaining;}
              public int characteristics(){return Spliterator.SIZED;}
             }
             static boolean run(Spliterator<Item> cursor,Object[] accepted){
              return cursor.tryAdvance(value->accepted[0]=value);}
             static boolean exercise(){
              Spliterator<Item> cursor=new Cursor(new foreign.Item.Cell());
              return run(cursor,new Object[1]);
             }}"#;
        let batch = native_path_original_contracts::prepared_original_batch(vec![
            ("foreign/Item.java", foreign),
            ("local/Item.java", local),
            ("caller/Probe.java", caller),
        ]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "caller.Probe", "run");
        (ctx, env, method)
    }

    #[test]
    #[ignore = "known unsupported original TYPE transport after duplicate top-level SOURCE-name normalization; requires bound generic/member/body descriptors, not qualified-name fallback"]
    fn normalized_foreign_source_item_requires_native_action_and_original_owner_recovery() {
        let (ctx, env, method) = foreign_same_leaf_context();
        let (lambda, action) = action_for_call(method, &env, ctx);
        let selected = native_callback_inputs::SelectedCallbackInputs::retained(&action, &env, ctx)
            .expect("genuine imported SOURCE native Action");
        assert!(
            Entry::select(lambda, &action, &selected, true, &env, ctx).is_some(),
            "imported foreign.Item should retain its own original SOURCE identity once transport exists"
        );
        let forged = forged_item_parent(&action, "local.Item");
        let selected = native_callback_inputs::SelectedCallbackInputs::retained(&forged, &env, ctx)
            .expect("same Rust ABI does not prove the original imported Item owner");
        assert!(
            Entry::select(lambda, &forged, &selected, true, &env, ctx).is_none(),
            "foreign.Item and local.Item have distinct original TYPE owners"
        );
    }

    #[test]
    fn source_callback_entry_refuses_missing_stale_and_replaced_authority() {
        let unrooted = r#"import java.util.Spliterator;
            class Unrooted {interface Item{int read();}
             static boolean run(Spliterator<Item> cursor,Item[] accepted){
              return cursor.tryAdvance(value->accepted[0]=value);}}"#;
        let batch = native_path_original_contracts::prepared_original_batch(vec![(
            "Unrooted.java",
            unrooted,
        )]);
        let (unknown_ctx, unknown_env, unknown_method) =
            native_path_original_contracts::prepared_batch_method(batch, "Unrooted", "run");
        let Stmt::Return(Some(
            call @ Expr::Call {
                receiver: Some(receiver),
                ..
            },
        )) = &unknown_method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original unrooted call")
        };
        let actual = physical_call_value_shape(receiver, &unknown_env, unknown_ctx);
        assert!(
            crate::native_spliterator_call::SelectedNativeSpliteratorCall::select(
                call,
                &actual,
                &unknown_env,
                unknown_ctx.expr_shape_context()
            )
            .is_none(),
            "an arbitrary parameter does not acquire a SOURCE native birth"
        );
        let (ctx, env, method) = context("implicit");
        let (lambda, action) = action_for_call(method, &env, ctx);
        let selected =
            native_callback_inputs::SelectedCallbackInputs::retained(&action, &env, ctx).unwrap();
        assert!(Entry::select(lambda, &action, &selected, true, &env, ctx).is_some());
        assert!(Entry::select(lambda, &action, &selected, false, &env, ctx).is_none());
        assert!(
            Entry::select(
                lambda,
                &action,
                &selected,
                true,
                &env,
                LowerCtx {
                    prepared_original_types: None,
                    ..ctx
                }
            )
            .is_none()
        );
        let mut detached = lambda.clone();
        let Expr::Lambda { origin, .. } = &mut detached else {
            unreachable!()
        };
        *origin = Default::default();
        assert!(Entry::select(&detached, &action, &selected, true, &env, ctx).is_none());
        let mut changed = lambda.clone();
        let Expr::Lambda { body, .. } = &mut changed else {
            unreachable!()
        };
        *body = LambdaBody::Block(Block { statements: vec![] });
        assert!(Entry::select(&changed, &action, &selected, true, &env, ctx).is_none());
        let mut missing = ctx.facts.clone();
        missing.invalidate_source_interface_projection_catalog();
        assert!(
            Entry::select(
                lambda,
                &action,
                &selected,
                true,
                &env,
                LowerCtx {
                    facts: &missing,
                    ..ctx
                }
            )
            .is_none()
        );
        let mut replaced = ctx.facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.function.Consumer".into(),
                rust_type_name: "Consumer".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(
            Entry::select(
                lambda,
                &action,
                &selected,
                true,
                &env,
                LowerCtx {
                    facts: &replaced,
                    ..ctx
                }
            )
            .is_none()
        );
    }
}
