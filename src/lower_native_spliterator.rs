//! Evaluation/completion for the selected native Spliterator protocol.
use super::*;
use crate::runtime_support::{RuntimeNeed, RuntimeNeeds};
use crate::native_spliterator_call::SelectedNativeSpliteratorCall;
#[path = "lower_native_spliterator_named_action.rs"]
mod named_action;

/// A physical native view is an owning Java reference independently of its
/// Item/Action/Comparator types. Reprove the entire default protocol before
/// retaining that header; a nominal Spliterator or Rust spelling is not proof.
pub(super) fn retained_header(
    actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx,
) -> Option<RustType> {
    use crate::java_spliterator_shape::{NativeSpliteratorKind as Kind,
        native_view_carrier_name,native_view_protocol_shapes_for_slot};
    if ctx.representations.world_plan().is_jvm() || !actual.native_allocation.shared()
        || actual.native_allocation.interior_mutable() || actual.dispatch!=DispatchShape::Concrete
        || !matches!(actual.view,ViewShape::Native|ViewShape::SourceSpliteratorWrite(_)) { return None; }
    let kind=Kind::for_java_type(&actual.java_ty)?;
    if Kind::for_java_type(actual.nominal_java_type())!=Some(kind){return None;}
    let canonical=match kind {Kind::Object=>"java.util.Spliterator",Kind::Int=>"java.util.Spliterator.OfInt",
        Kind::Long=>"java.util.Spliterator.OfLong",Kind::Double=>"java.util.Spliterator.OfDouble"};
    for (method,arity) in [("trySplit",0),("tryAdvance",1),("forEachRemaining",1)] {
        if !crate::native_operation_backend::default_member(canonical,method,arity,&[],ctx.facts){return None;}
    }
    for ty in [&actual.java_ty,actual.nominal_java_type()] {
        let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
        let head=name.split('.').next()?;
        if env.type_env().is_type_parameter_name(name)||env.type_env().is_type_parameter_name(head)
            || env.type_env().local_type_prefix_blocks(head)
            || java_type_is_in_scope_type_parameter(ty,ctx)
            || ctx.source_symbols.has_source_type(name)
            || crate::call_plan::java_type_owner_is_parsed_source(name,env.type_env(),ctx.facts)
            || !crate::native_operation_backend::default_owner(name,ctx.facts)
            || !crate::native_operation_backend::default_owner(canonical,ctx.facts) {return None;}
        if let Some(selected)=env.type_env().static_type_alias(name)
            && Kind::for_java_type(&JavaType::Named{name:selected.into(),args:args.clone()})!=Some(kind){return None;}
    }
    let mut payload=if let Some(inner)=actual.optional_element_type(){
        crate::conversion_plan::optional_element_slot_shape(actual,inner)
    }else{actual.clone()};
    payload.ownership=OwnershipShape::Owned;
    payload.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    let item=match kind {
        Kind::Int=>RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
        Kind::Long=>RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long)),
        Kind::Double=>RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Double)),
        Kind::Object=>crate::shape_projection::native_collection_stored_child_shape(&payload,0,ctx.facts,ctx.representations)?,
    };
    let protocol=native_view_protocol_shapes_for_slot(kind,&item,&payload,ctx.facts,ctx.representations)?;
    for (slot,method,arity,prefix) in [(&protocol.action,"accept",1,"java.util.function."),
        (&protocol.comparator,"compare",2,"java.util.")] {
        let JavaType::Named{name,..}=crate::types::without_nullable(slot.nominal_java_type())else{return None;};
        let short=name.strip_prefix(prefix).unwrap_or(name);
        let qualified=format!("{prefix}{short}");
        for owner in [name.as_str(),short,qualified.as_str()] {
            if env.type_env().is_type_parameter_name(owner)||ctx.source_symbols.has_source_type(owner)
                ||crate::call_plan::java_type_owner_is_parsed_source(owner,env.type_env(),ctx.facts)
                ||!crate::native_operation_backend::default_owner(owner,ctx.facts)
                ||!crate::native_operation_backend::default_member(owner,method,arity,&[],ctx.facts){return None;}
        }
    }
    let render=|slot:&RustSlotShape|rust_type_for_slot_with_facts_and_representations(slot,ctx.facts,ctx.representations);
    let expected=RustType::Generic{base:native_view_carrier_name(&payload)?.into(),
        args:vec![render(&protocol.item),render(&protocol.action),render(&protocol.comparator)]};
    (render(&payload)==expected).then_some(expected)
}


pub(super) enum Lowered {
    Value { value: RustExpr, produced: RustSlotShape },
    Refused(RustExpr),
}

/// Publish the same checked physical result consumed by call emission. In
/// particular, trySplit returns an optional owning view even after a previous
/// use refined the destination's logical Java type.
pub(super) fn produced_shape(
    call: &Expr, env: &ShapeEnv, ctx: LowerCtx,
) -> Option<RustSlotShape> {
    if ctx.representations.world_plan().is_jvm() { return None; }
    let Expr::Call { receiver: Some(receiver), name, args, .. } = call else { return None; };
    crate::native_spliterator_call::Operation::for_call(name, args.len())?;
    let actual = physical_call_value_shape(receiver, env, ctx);
    let plan = SelectedNativeSpliteratorCall::select(call, &actual, env, ctx.expr_shape_context())?;
    current_original_call(call, ctx).then(|| plan.produced().clone())
}

/// No generic facade is substituted for a selected native protocol refusal.
/// The refusal has no invented value/slot; ordinary and slot hooks return it
/// directly. Successful callers adapt the full produced slot normally.
pub(super) fn lower(
    call:&Expr,env:&ShapeEnv,ctx:LowerCtx,refinements:&ExprRefinements,
)->Option<Lowered>{
    if ctx.representations.world_plan().is_jvm(){return None;}
    let Expr::Call{receiver:Some(receiver),..}=call else{return None;};
    let actual=physical_call_value_shape(receiver,env,ctx);
    if !SelectedNativeSpliteratorCall::candidate(call,&actual,env,ctx.expr_shape_context()){return None;}
    let plan=match SelectedNativeSpliteratorCall::checked(call,&actual,env,ctx.expr_shape_context()) {
        Ok(plan)=>plan,
        Err(reason)=>return Some(Lowered::Refused(native_callback_input_refusal(ctx,reason))),
    };
    if !current_original_call(call,ctx){
        return Some(Lowered::Refused(native_callback_input_refusal(ctx,
            "native Spliterator invocation requires its current original executable context")));
    }
    let Expr::Call{args,..}=call else{unreachable!()};
    // Copy the original owning receiver BEFORE evaluating arguments. A later
    // argument may rebind its Java variable or throw. Presence is checked only
    // afterwards, as for any Java instance invocation.
    let receiver_name=env.fresh_local_name("__java_spliterator_receiver");
    let value=lower_expr_for_slot_with_refinements(
        receiver,env,Slot::Argument(plan.receiver().clone()),ctx,&ExprRefinements::default());
    let value=apply_result_propagation_policy_from_ctx(value,receiver,env,ctx);
    let value=adapt_reused_owned_argument(value,receiver,plan.receiver(),Some(&actual),env,ctx);
    let mut statements=vec![ordered_assignment_let_stmt(&receiver_name,value)];
    let mut arguments=Vec::new();
    if let Some(slot)=plan.argument(){
        let argument=&args[0];
        // Assignment materialization builds a checked owning native SAM
        // facade (including fallible callbacks and original capture headers),
        // not the raw inline Fn argument ABI. Nullable Action stays Option.
        let actual_argument=physical_call_value_shape(argument,env,ctx);
        let value=if let Some(bridge)=match named_action::lower(call,argument,&actual_argument,slot,&plan,env,ctx) {
            Ok(value)=>value,
            Err(reason)=>return Some(Lowered::Refused(native_callback_input_refusal(ctx,reason))),
        } {
            bridge
        } else if let Some(copied)=copy_local_action_before_nullable_conversion(argument,&actual_argument,slot,env,ctx) {
            copied
        } else {
            let value=lower_expr_for_slot_with_refinements(
                argument,env,Slot::Assignment(slot.clone()),ctx,refinements);
            let value=apply_result_propagation_policy_from_ctx(value,argument,env,ctx);
            adapt_reused_owned_argument(value,argument,slot,Some(&actual_argument),env,ctx)
        };
        let argument_name=env.fresh_local_name("__java_spliterator_argument");
        statements.push(ordered_assignment_let_stmt(&argument_name,value));
        arguments.push(RustExpr::Var(argument_name));
    }
    let receiver=RustExpr::Var(receiver_name);
    let receiver=if plan.receiver().optional_element_type().is_some(){
        unwrap_required_java_value(receiver,ctx)
    }else{receiver};
    let result=receiver_method_call_projection_exact(receiver,plan.operation().runtime_method(),arguments);
    // These runtime methods always return Result, independently of a legacy
    // external facade's effect guess. Complete exactly this Result once.
    let result=apply_result_value_policy_from_ctx(result,ctx);
    let value=RustExpr::Block{stmts:statements,tail:Some(Box::new(result))};
    let value=RuntimeNeeds::one(RuntimeNeed::NativeStreams).preserve(value);
    let marker=if ctx.result_propagation_mode==ResultPropagationMode::Propagate {
        RustExprShape::ResultPropagated
    }else{RustExprShape::ResultPanicRecovered};
    Some(Lowered::Value{value:RustExpr::shaped_as(
        marker,Some(plan.produced().clone()),value),produced:plan.produced().clone()})
}

/// A native SAM facade owns an intrinsic reference header even when its outer
/// native-allocation domain is unshared. Copy that header before nullable
/// assignment consumes a reusable local as `Some(local)`.
fn copy_local_action_before_nullable_conversion(
    expression:&Expr,actual:&RustSlotShape,target:&RustSlotShape,env:&ShapeEnv,ctx:LowerCtx,
)->Option<RustExpr>{
    let Expr::Var(name,_) = expression else{return None;};
    env.local_shape(name)?;
    if !matches!(actual.ownership,OwnershipShape::Owned|OwnershipShape::CopyValue)
        || target.ownership!=OwnershipShape::Owned{return None;}
    let effective=crate::effective_facts::EffectiveFacts::new(ctx.facts);
    let actual_ty=crate::types::without_nullable(&actual.java_ty);
    let target_ty=crate::types::without_nullable(&target.java_ty);
    effective.native_functional_carrier(actual_ty)?;
    effective.native_functional_carrier(target_ty)?;
    for ty in [actual_ty,target_ty] {
        let JavaType::Named{name,..}=ty else{return None;};
        if env.type_env().is_type_parameter_name(name)
            || env.type_env().is_type_parameter_name(name.split('.').next()?)
            || crate::call_plan::java_type_owner_is_parsed_source(name,env.type_env(),ctx.facts)
            || !crate::native_operation_backend::default_owner(name,ctx.facts){return None;}
    }
    let payload=|shape:&RustSlotShape| {
        let mut shape=shape.clone();
        shape.java_ty=crate::types::without_nullable(&shape.java_ty).clone();
        shape.ownership=OwnershipShape::Owned;
        rust_type_for_slot_with_facts_and_representations(&shape,ctx.facts,ctx.representations)
    };
    if payload(actual)!=payload(target){return None;}
    let raw=lower_expr_with_refinements(expression,env,ctx,&ExprRefinements::default());
    let copied=crate::coercion::clone_reference_carrier_for_evaluation(
        raw,actual,RustExpr::path(["std","clone","Clone","clone"]));
    let mut produced=actual.clone();produced.ownership=OwnershipShape::Owned;
    Some(apply_expr_to_slot_via_plan(copied,produced,&Slot::Assignment(target.clone()),ctx.facts))
}

fn current_original_call(call:&Expr,ctx:LowerCtx)->bool{
    let Expr::Call{origin,..}=call else{return false;};
    let Some(site)=origin.original_site() else{return false;};
    if let Some(method)=ctx.current_method_decl {
        let Some(declaration)=method.original_type_context.as_ref().and_then(|original|
            original.named_declaration_at(method.span,"method_declaration")) else{return false;};
        return site.executable_context()==&crate::original_java_authority::OriginalExecutableContext::NamedCallable(declaration.clone());
    }
    if let Some(constructor)=ctx.current_constructor_decl {
        let Some(declaration)=constructor.original_type_context.as_ref().and_then(|original|
            original.named_declaration_at(constructor.span,"constructor_declaration")) else{return false;};
        return site.executable_context()==&crate::original_java_authority::OriginalExecutableContext::NamedCallable(declaration.clone());
    }
    // Initializer/lambda frame authority must be supplied explicitly rather
    // than borrowing an unrelated owning class name. Conservatively decline.
    false
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE:&str=r#"
import java.util.Spliterator;
import java.util.Objects;
import java.util.function.IntConsumer;
class State { long remaining; State(long n){remaining=n;} }
class Cursor extends State implements Spliterator.OfInt {
 Cursor(long n){super(n);}
 public Spliterator.OfInt trySplit(){return null;}
 public boolean tryAdvance(IntConsumer action){Objects.requireNonNull(action);if(remaining==0)return false;remaining--;action.accept(7);return true;}
 public void forEachRemaining(IntConsumer action){Objects.requireNonNull(action);long n=remaining;remaining=0;while(n>0){action.accept(7);n--;}}
 public long estimateSize(){return remaining;}
 public int characteristics(){return Spliterator.SIZED|Spliterator.NONNULL;}
}
class P {
 static int reads;
 static int arguments;
 static Spliterator.OfInt read(boolean missing) throws Exception {reads++;if(reads<0)throw new Exception("read");return missing?null:new Cursor(2);}
 static IntConsumer argument(IllegalStateException sentinel){arguments++;throw sentinel;}
 static boolean splitOnce() throws Exception {return read(false).trySplit()==null;}
 static long metadata() throws Exception {Spliterator.OfInt value=read(false);long n=value.estimateSize();int flags=value.characteristics();long exact=value.getExactSizeIfKnown();boolean sized=value.hasCharacteristics(Spliterator.SIZED);return sized?n+exact+flags:0;}
 static boolean ordering(IllegalStateException sentinel) throws Exception {
  try {return read(true).tryAdvance(argument(sentinel));}
  catch(IllegalStateException actual){return actual==sentinel;}
 }
 static void throwingAction() throws Exception {read(false).tryAdvance((int value)->{throw new IllegalStateException("action");});}
 static void nullAction() throws Exception {read(false).forEachRemaining((IntConsumer)null);}
 static boolean bridge(java.util.function.Consumer<Integer> action) throws Exception {return read(false).tryAdvance(action);}
 static boolean reuse(IntConsumer action) throws Exception {Spliterator.OfInt value=read(false);boolean first=value.tryAdvance(action);value.tryAdvance(action);return first;}
 static int reuseLocal() throws Exception {Spliterator.OfInt cursor=read(false);int[] calls={0};IntConsumer local=(int value)->{calls[0]++;};cursor.tryAdvance(local);cursor.tryAdvance(local);local.accept(7);return calls[0];}
 static boolean reuseNullable(boolean missing) throws Exception {Spliterator.OfInt cursor=read(false);IntConsumer local=missing?null:(int value)->{};cursor.tryAdvance(local);cursor.forEachRemaining(local);return local==null;}
}
"#;
    fn emitted(batch:&'static native_path_original_contracts::PreparedOriginalBatch,name:&str)->String {
        let(ctx,_,method)=native_path_original_contracts::prepared_batch_method(batch,"P",&crate::parser::to_snake_case(name));
        let owner=find_context_type_decl_by_erased_name(ctx,"P").unwrap();
        emit::emit_file(&RustFile{items:vec![RustItem::Function(lower_method(ctx.program,owner,method,ctx))]})
    }
    fn prepared(name:&str)->(LowerCtx<'static>,ShapeEnv,&'static MethodDecl){
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch,"P",&crate::parser::to_snake_case(name))
    }
    #[test]
    fn original_native_spliterator_split_and_metadata_complete_once(){
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",SOURCE)]);
        let text=emitted(batch,"splitOnce");
        assert!(text.contains("try_split_result()?")&&text.contains(".is_none()"),"{text}");
        assert_eq!(text.matches("::read(").count(),1,"{text}");
        assert_eq!(text.matches("try_split_result(").count(),1,"{text}");
        assert!(!text.contains("compile_error!")&&!text.contains("??")&&!text.contains("Box<dyn std::any::Any>"),"{text}");
        let metadata=emitted(batch,"metadata");
        for name in ["estimate_size_result","characteristics_result","exact_size_if_known_result","has_characteristics_result"]{
            assert_eq!(metadata.matches(&format!(".{name}(")).count(),1,"{metadata}");
        }
        assert!(!metadata.contains("compile_error!"),"{metadata}");
    }
    #[test]
    fn original_native_spliterator_actions_preserve_order_null_and_fallible_capture(){
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",SOURCE)]);
        let order=emitted(batch,"ordering");
        let receiver=order.find("::read(").unwrap_or_else(||panic!("actual receiver invocation absent; emitted SOURCE ordering method: {order}"));
        let argument=order.find("::argument(").unwrap_or_else(||panic!("actual argument invocation absent; emitted SOURCE ordering method: {order}"));
        let check=order[argument..].find("NullPointerException").map(|at|at+argument).expect("receiver null check after argument");
        assert!(receiver<argument&&argument<check,"{order}");
        assert_eq!(order.matches("::read(").count(),1,"{order}");
        assert_eq!(order.matches("::argument(").count(),1,"{order}");
        assert!(order.contains("try_advance_result")&&order.contains("java_reference_equals"),"same catch sentinel: {order}");
        let action=emitted(batch,"throwingAction");
        assert!(action.contains("IntConsumer::from_shared_fallible_fn")&&action.contains("try_advance_result"),"{action}");
        assert!(!action.contains("uncaught Java exception")&&!action.contains("compile_error!"),"{action}");
        let null=emitted(batch,"nullAction");
        assert!(null.contains("for_each_remaining_result")&&null.contains("None::<IntConsumer>"),"{null}");
        assert!(!null.contains("None::<IntConsumer>.ok_or")&&!null.contains("compile_error!"),"original SOURCE Action check owns null: {null}");
        let reuse=emitted(batch,"reuse");
        assert_eq!(reuse.matches("try_advance_result(").count(),2,"{reuse}");
        assert!(!reuse.contains("compile_error!"),"{reuse}");
        let local=emitted(batch,"reuseLocal");
        assert_eq!(local.matches("try_advance_result(").count(),2,"{local}");
        assert!(local.matches("Clone::clone(&local)").count()>=2,"copy intrinsic facade BEFORE Some wrapping: {local}");
        assert!(!local.contains("Some(local)")&&!local.contains("compile_error!"),"local must remain available for actual accept use-after: {local}");
        let nullable=emitted(batch,"reuseNullable");
        assert!(nullable.matches("local.as_ref().map(").count()>=2,"copy nullable local before consuming its carrier: {nullable}");
        assert!(!nullable.contains("compile_error!")&&!nullable.contains("Some(local)"),"{nullable}");
    }
    #[test]
    fn original_native_spliterator_call_requires_current_invocation_and_default_backend(){
        let(ctx,env,method)=prepared("splitOnce");
        let Stmt::Return(Some(Expr::Binary{left:call,..}))=&method.body.as_ref().unwrap().statements[0] else {panic!("actual original split comparison");};
        let Expr::Call{receiver:Some(receiver),..}=call.as_ref() else{panic!()};
        let actual=physical_call_value_shape(receiver,&env,ctx);
        let selected=SelectedNativeSpliteratorCall::checked(call,&actual,&env,ctx.expr_shape_context());
        assert!(selected.is_ok(),"natural selected call must supply positive baseline: {selected:?}; actual={actual:?}; call={call:?}");
        for(mode,marker)in [(ResultPropagationMode::Propagate,RustExprShape::ResultPropagated),(ResultPropagationMode::UncaughtPanic,RustExprShape::ResultPanicRecovered)] {
            let policy=LowerCtx{result_propagation_mode:mode,..ctx};
            let Some(Lowered::Value{value,produced})=lower(call,&env,policy,&ExprRefinements::default())else{panic!("actual typed invocation must lower");};
            assert_eq!(value.recorded_shape(),Some(marker));assert!(produced.optional_element_type().is_some());
            let before=emit::emit_expr(&value);let completed=apply_result_propagation_policy_from_ctx(value,call,&env,policy);
            assert_eq!(before,emit::emit_expr(&completed),"native Result completion must be idempotent");
        }
        let mut missing=call.as_ref().clone();if let Expr::Call{resolved,..}=&mut missing{*resolved=None;}
        let native=SelectedNativeSpliteratorCall::checked(&missing,&actual,&env,ctx.expr_shape_context()).expect("native model plus actual original typed view, not metadata absence, is positive authority");
        assert_eq!(native.native_model().facet(),crate::java_spliterator_shape::NativeSpliteratorKind::Int);
        let logical=crate::native_spliterator_call::selected_default_return_type(&missing,actual.nominal_java_type(),env.type_env(),ctx.facts).expect("positive native logical model independent of SOURCE invocation metadata");
        assert_eq!(crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type(&logical),Some(crate::java_spliterator_shape::NativeSpliteratorKind::Int));
        let mut head_shadow=env.type_env().clone();head_shadow.insert_type_param_declaration("Spliterator",None);
        let short=JavaType::Named{name:"Spliterator.OfInt".into(),args:vec![]};
        assert!(crate::native_spliterator_call::selected_default_return_type(&missing,&short,&head_shadow,ctx.facts).is_none(),"a lexical binder head cannot donate its nested native spelling");
        assert!(crate::native_spliterator_call::selected_default_operation(&missing,&short,&head_shadow,ctx.facts).is_none());
        let mut contradiction=call.as_ref().clone();if let Expr::Call{resolved,..}=&mut contradiction{*resolved=Some(ResolvedCall{
            invocation:None,declaring_type:"foreign.Spliterator.OfInt".into(),rust_name:"try_split".into(),kind:crate::java_ir::CallKind::Instance,type_args:vec![],return_type:actual.nominal_java_type().clone(),arg_target_types:vec![],arg_coercions:vec![],
        });}
        assert!(SelectedNativeSpliteratorCall::select(&contradiction,&actual,&env,ctx.expr_shape_context()).is_none(),"present contradictory metadata cannot borrow the native model");
        let bridge_batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",SOURCE)]);
        let(bridge_ctx,bridge_env,bridge_method)=native_path_original_contracts::prepared_batch_method(bridge_batch,"P","bridge");
        let Stmt::Return(Some(bridge_call))=&bridge_method.body.as_ref().unwrap().statements[0]else{panic!()};
        let Expr::Call{receiver:Some(bridge_receiver),..}=bridge_call else{panic!()};
        let bridge_actual=physical_call_value_shape(bridge_receiver,&bridge_env,bridge_ctx);
        assert!(SelectedNativeSpliteratorCall::select(bridge_call,&bridge_actual,&bridge_env,bridge_ctx.expr_shape_context()).is_none(),"real boxed Consumer overload is not primitive Action");
        let mut synthetic=call.as_ref().clone();if let Expr::Call{origin,..}=&mut synthetic{*origin=Default::default();}
        assert!(SelectedNativeSpliteratorCall::select(&synthetic,&actual,&env,ctx.expr_shape_context()).is_none());
        let mut erased=actual.clone();erased.view=ViewShape::ErasedObjectView;erased.native_allocation=Default::default();
        assert!(SelectedNativeSpliteratorCall::select(call,&erased,&env,ctx.expr_shape_context()).is_none());
        for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack]{
            for owner in ["java.util.Spliterator.OfInt","java.util.function.IntConsumer","java.util.Comparator"]{
                let mut facts=ctx.facts.clone();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:owner.into(),rust_type_name:owner.rsplit('.').next().unwrap().into(),reference_identity_method:None,provenance});
                let facts=Box::leak(Box::new(facts));let replaced=LowerCtx{facts,..ctx};
                assert!(SelectedNativeSpliteratorCall::select(call,&actual,&env,replaced.expr_shape_context()).is_none(),"{owner}/{provenance:?}");
                assert!(crate::native_spliterator_call::selected_default_return_type(call,actual.nominal_java_type(),env.type_env(),replaced.facts).is_none(),"logical native model must reject the same replaced backend");
                let mut constructor=ctx.facts.clone();constructor.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact{
                    pack_name:None,type_name:owner.into(),arg_count:0,rust_type_name:Some(owner.rsplit('.').next().unwrap().into()),rust_name:"new".into(),provenance});
                let constructor=LowerCtx{facts:Box::leak(Box::new(constructor)),..ctx};
                assert!(SelectedNativeSpliteratorCall::select(call,&actual,&env,constructor.expr_shape_context()).is_none(),"constructor-only {owner}/{provenance:?}");
                assert!(crate::native_spliterator_call::selected_default_return_type(call,actual.nominal_java_type(),env.type_env(),constructor.facts).is_none(),"logical native model must reject the same constructor backend");
                let mut member=ctx.facts.clone();let method=if owner.ends_with("IntConsumer"){"accept"}else if owner.ends_with("Comparator"){"compare"}else{"trySplit"};
                member.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{receiver_type:Some(owner.into()),method_name:method.into(),arg_count:Some(if method=="accept"{1}else if method=="compare"{2}else{0}),returns_result:true,provenance});
                let member=LowerCtx{facts:Box::leak(Box::new(member)),..ctx};
                assert!(SelectedNativeSpliteratorCall::select(call,&actual,&env,member.expr_shape_context()).is_none(),"same ABI method {owner}/{provenance:?}");
                assert!(crate::native_spliterator_call::selected_default_return_type(call,actual.nominal_java_type(),env.type_env(),member.facts).is_none(),"logical native model must reject the same member backend");
                assert!(crate::native_spliterator_call::selected_default_operation(call,actual.nominal_java_type(),env.type_env(),member.facts).is_none(),"effect-only operation model must reject selected replacements too");
            }
        }
        let source=r#"class Spliterator {interface OfInt { OfInt trySplit(); }} class P {static boolean probe(Spliterator.OfInt value){return value.trySplit()==null;}}"#;
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",source)]);
        let(shadow,shadow_env,method)=native_path_original_contracts::prepared_batch_method(batch,"P","probe");
        let Stmt::Return(Some(Expr::Binary{left:call,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!()};
        let Expr::Call{receiver:Some(receiver),..}=call.as_ref()else{panic!()};
        let actual=physical_call_value_shape(receiver,&shadow_env,shadow);
        assert!(!SelectedNativeSpliteratorCall::candidate(call,&actual,&shadow_env,shadow.expr_shape_context()),"actual SOURCE owner cannot borrow native facet spelling");
        assert!(crate::native_spliterator_call::selected_default_return_type(call,actual.nominal_java_type(),shadow_env.type_env(),shadow.facts).is_none());
        let source="class P {static <T extends java.util.Spliterator.OfInt> boolean probe(T value){return value.trySplit()==null;}}";
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",source)]);
        let(binder,binder_env,method)=native_path_original_contracts::prepared_batch_method(batch,"P","probe");
        let Stmt::Return(Some(Expr::Binary{left:call,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!()};
        let Expr::Call{receiver:Some(receiver),..}=call.as_ref()else{panic!()};
        let actual=physical_call_value_shape(receiver,&binder_env,binder);
        assert!(!SelectedNativeSpliteratorCall::candidate(call,&actual,&binder_env,binder.expr_shape_context()),"bound binder is not a selected native owning view");
        assert!(crate::native_spliterator_call::selected_default_return_type(call,actual.nominal_java_type(),binder_env.type_env(),binder.facts).is_none());
    }
}
