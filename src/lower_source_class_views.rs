//! Completion and consumption of one owning SOURCE class existential frame.
use super::*;
use crate::source_class_views::{ClassViewLayout, mentions};

struct Operation<'a>{method:&'a MethodDecl,name:String,result:Option<RustType>}
struct Completed<'a>{layout:&'a ClassViewLayout,owner:&'a TypeDecl,header:RustType,operations:Vec<Operation<'a>>}
fn wildcard_type(owner:&TypeDecl)->JavaType{JavaType::Named{name:owner.name.clone(),args:owner.type_params.iter().map(|_|JavaType::Wildcard(None)).collect()}}
fn complete<'a>(java:&JavaType,ctx:LowerCtx<'a>)->Result<Completed<'a>,String>{
    let layout=ctx.representations.source_class_view_layout(java).ok_or("no SOURCE class view layout")?;
    let owner=crate::source_class_views::declaration(ctx.support_local_type_program,&layout.owner).ok_or("SOURCE class view owner is absent")?;
    if !layout.matches(owner)||!ctx.representations.matches_current_source_identity(owner,ctx.facts)
        ||ctx.representations.current_source_owner_in_program(&layout.owner,ctx.facts,ctx.support_local_type_program).is_none()
        ||!ctx.source_emission.contains_declaration(owner){return Err("stale or omitted SOURCE class view declaration/body".into());}
    let placement=crate::storage_strategy::effective_storage_placement(ctx.facts.storage_placement_for(&owner.name),ctx.representations.storage_placement_for(&owner.name));
    if !placement.is_implemented()||!placement.shared()||placement.sync(){return Err("SOURCE class view requires an admitted LOCAL owning header".into());}
    let header=shared_storage_handle_rust_type(owner,ctx);
    let mut operations=vec![];
    for member in &owner.members{
        let Member::Method(method)=member else{continue};
        if method.modifiers.contains(&Modifier::Static)||method.modifiers.contains(&Modifier::Private){continue;}
        // Bounded operations are independent of hidden binders. Fields and
        // dependent callable inputs/outputs stay inside the original Cell<A>.
        if method.body.is_none()||!method.params.is_empty()||!method.type_params.is_empty()
            ||mentions(&method.return_type,&owner.type_params){continue;}
        let signature=ctx.signatures.method_signature(owner,method).ok_or("SOURCE class view has no solved operation signature")?;
        if !signature.params().is_empty()||signature.return_shape().is_some_and(|s|mentions(&s.java_ty,&owner.type_params)){continue;}
        let mut result=signature.return_shape().map(|s|rust_type_for_slot_with_facts_and_representations(s,ctx.facts,ctx.representations));
        if ctx.exceptions.method_plan(owner,method).wrap_returns_in_result(){result=Some(exception_result_type(result.unwrap_or(RustType::Unit)));}
        operations.push(Operation{method,name:crate::java_signature::source_method_rust_name(method),result});
    }
    if operations.is_empty(){return Err("SOURCE class view has no completed independent operation".into());}
    Ok(Completed{layout,owner,header,operations})
}

pub(super) fn append(owner:&TypeDecl,ctx:LowerCtx<'_>,inventory:&crate::source_emission::SourceCallableEmissionInventory,file:&mut RustFile)->Result<(),String>{
    if ctx.representations.source_class_view_layout(&wildcard_type(owner)).is_none(){return Ok(());}
    let plan=complete(&wildcard_type(owner),ctx)?;
    let mut signatures=vec![];let mut methods=vec![];
    for operation in &plan.operations{
        let key=crate::java_signature::JavaCallableKey::source_method_for_type(owner,operation.method);
        let actual=inventory.exact_companion(&key,&[]).ok_or_else(||format!("SOURCE class view lacks actual owning companion {}",operation.name))?;
        if actual.return_type!=operation.result || !actual.where_bounds.is_empty(){return Err(format!("SOURCE class view operation physical/effect ABI differs: {}",operation.name));}
        let result=operation.result.as_ref().map(|t|format!(" -> {}",emit::emit_type(t))).unwrap_or_default();
        signatures.push(format!("fn {}(&self){result};",operation.name));
        let type_arguments=owner.type_params.join(", ");
        methods.push(format!("fn {}(&self){result} {{ {}::<{type_arguments}>::{}(std::clone::Clone::clone(&self.original)) }}",operation.name,crate::java_naming::rust_name_for_java_named_type(&owner.name),actual.rust_name));
    }
    let view=&plan.layout.view_name;let ops=format!("{view}Ops");let adapter=format!("{view}Header");let factory=&plan.layout.factory_name;let identity=&plan.layout.identity_name;
    let params=owner.type_params.join(", ");let bounds=owner.type_params.iter().map(|p|format!("{p}: std::any::Any")).collect::<Vec<_>>().join(", ");let header=emit::emit_type(&plan.header);
    let code=format!(r#"
trait {ops} {{
{signatures}
fn {identity}(&self)->*const ();
}}
struct {adapter}<{params}> {{ original: {header} }}
impl<{bounds}> {ops} for {adapter}<{params}> {{
{methods}
fn {identity}(&self)->*const () {{ JavaReferenceIdentity::java_reference_identity(&self.original) }}
}}
#[derive(Clone)]
pub struct {view} {{ operations: std::rc::Rc<dyn {ops}> }}
impl {view} {{
pub fn {factory}<{bounds}>(original:{header})->Self {{ Self {{ operations:std::rc::Rc::new({adapter} {{original}}) }} }}
{forwarders}
}}
impl JavaReferenceIdentity for {view} {{fn java_reference_identity(&self)->*const () {{self.operations.{identity}()}}}}
"#,signatures=signatures.join("\n"),methods=methods.join("\n"),forwarders=plan.operations.iter().map(|op|{
        let result=op.result.as_ref().map(|t|format!(" -> {}",emit::emit_type(t))).unwrap_or_default();format!("pub fn {}(&self){result} {{self.operations.{}()}}",op.name,op.name)
    }).collect::<Vec<_>>().join("\n"));
    let committed=crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::ErasedObjectCore).preserve(RustExpr::Raw(code));
    let fragment=ctx.runtime_frame.map(|frame|frame.render_expr(&committed)).unwrap_or_else(||crate::runtime_support::render_conversion_expr(&committed));
    file.items.push(fragment.into_item());Ok(())
}

pub(super) fn lower_conversion(expression:&RustExpr,actual:&RustSlotShape,target:&RustSlotShape,ctx:LowerCtx<'_>,env:&ShapeEnv)->Option<RustExpr>{
    let DispatchShape::SourceClassView{owner,view_name}=&target.dispatch else{return None};
    let plan=complete(&target.java_ty,ctx).ok()?;
    if plan.owner.name!=*owner||plan.layout.view_name!=*view_name{return None;}
    if actual.ownership!=OwnershipShape::Owned||target.ownership!=OwnershipShape::Owned{return None;}
    if actual==target{return Some(expression.clone());}
    if let Some(element)=target.optional_element_type(){
        let payload=optional_element_slot_shape_with_facts(target,element,ctx.facts);
        let value=if let Some(element)=actual.optional_element_type(){
            let from=optional_element_slot_shape_with_facts(actual,element,ctx.facts);
            let name=env.fresh_local_name("__java_class_view_present");
            let adapted=lower_conversion(&RustExpr::Var(name.clone()),&from,&payload,ctx,env)?;
            receiver_method_call_projection_exact(expression.clone(),"map",vec![RustExpr::Closure{params:vec![crate::rust_ir::RustClosureParam{pattern:name,ty:None}],body:crate::rust_ir::RustClosureBody::Expr(Box::new(adapted)),return_type:None,is_move:false}])
        }else{option_some_projection(lower_conversion(expression,actual,&payload,ctx,env)?)};
        return Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),value));
    }
    if actual.optional_element_type().is_some(){return None;}
    if actual.dispatch==target.dispatch{return Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),expression.clone()));}
    if actual.ownership!=OwnershipShape::Owned||target.ownership!=OwnershipShape::Owned
        ||!matches!(actual.dispatch,DispatchShape::Concrete){return None;}
    let JavaType::Named{name,args}=&actual.java_ty else{return None};
    if args.len()!=plan.owner.type_params.len()||args.iter().any(|t|matches!(t,JavaType::Wildcard(_)|JavaType::Unknown(_)))
        ||!ctx.representations.same_current_source_owner_in_program(name,owner,ctx.facts,ctx.support_local_type_program){return None;}
    let actual_type=rust_type_for_slot_with_facts_and_representations(actual,ctx.facts,ctx.representations);
    let name=env.fresh_local_name("__java_class_view_original");
    let converted=function_call_projection(RustExpr::path([view_name.as_str(),plan.layout.factory_name.as_str()]),vec![RustExpr::Var(name.clone())]);
    let value=RustExpr::Block{stmts:vec![RustStmt::Let{mutable:false,name,ty:Some(actual_type),value:Some(expression.clone())}],tail:Some(Box::new(converted))};
    let completion=if crate::coercion::expr_is_result_propagated(expression){Some(RustExprShape::ResultPropagated)}else if crate::coercion::rust_expr_is_result_panic_recovered(expression){Some(RustExprShape::ResultPanicRecovered)}else{None};
    let value=if let Some(marker)=completion{RustExpr::shaped(marker,value)}else{value};
    Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),value))
}

pub(super) fn lower_call(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx<'_>,refinements:&ExprRefinements)->Option<RustExpr>{
    let Expr::Call{receiver:Some(receiver),args,resolved:Some(call),..}=expr else{return None};
    let shape=infer_expr_shape_with_context(receiver,env,ctx.expr_shape_context());
    if !matches!(shape.dispatch,DispatchShape::SourceClassView{..}){return None;}
    let plan=match complete(&shape.java_ty,ctx){Ok(p)=>p,Err(reason)=>return Some(unsupported_class_view(&reason))};
    if !call.invocation_is_consistent()||call.invocation.is_none()||!args.is_empty()
        ||!ctx.representations.same_current_source_owner_in_program(&call.declaring_type,&plan.owner.name,ctx.facts,ctx.support_local_type_program){return Some(unsupported_class_view("SOURCE class view selected member/owner is unproved"));}
    let Some(operation)=plan.operations.iter().find(|op|op.name==call.rust_name)else{return Some(unsupported_class_view("SOURCE class view dependent or generic operation is unsupported"))};
    let value=lower_expr_with_refinements(receiver,env,ctx,refinements);
    let value=if shape.optional_element_type().is_some(){make_java_null_expect_catchable_in_propagating_ctx(unwrap_java_null_receiver_projection(receiver_method_call_projection_exact(value,"as_ref",vec![])),ctx)}else{value};
    let call=receiver_method_call_projection_exact(value,&operation.name,vec![]);
    Some(if ctx.exceptions.method_plan(plan.owner,operation.method).wrap_returns_in_result(){apply_result_value_policy_from_ctx(call,ctx)}else{call})
}
pub(super) fn unsupported_class_view(reason:&str)->RustExpr{macro_call_projection("compile_error",vec![rust_string_literal_projection(reason)])}

pub(super) fn fresh_new(expr:&Expr,env:&ShapeEnv,slot:&Slot,ctx:LowerCtx<'_>,refinements:&ExprRefinements)->Option<RustExpr>{
    let target=slot_target_shape(slot)?;
    if !matches!(target.dispatch,DispatchShape::SourceClassView{..}){return None;}
    let Expr::New{resolved:Some(call),..}=expr else{return None};
    if call.invocation.is_none()||!call.invocation_is_consistent(){return Some(unsupported_class_view("SOURCE class view construction lacks actual selected constructor"));}
    let mut actual=crate::shape_projection::storage_shape_for_java_type(ctx.representations,call.constructed_type.clone());
    actual.ownership=OwnershipShape::Owned;
    let value=lower_expr_with_refinements(expr,env,ctx,refinements);
    let placement=crate::storage_strategy::effective_storage_placement(ctx.facts.storage_placement_for(&call.declaring_type),ctx.representations.storage_placement_for(&call.declaring_type));
    let value=if placement.shared()&&source_constructor_result_needs_storage(&value,&call.declaring_type,ctx){crate::slot_render::storage_placement_construction_expr(placement,value)}else{value};
    Some(lower_conversion(&value,&actual,target,ctx,env).unwrap_or_else(||unsupported_class_view("SOURCE class view constructor/header conversion is unproved")))
}
pub(super) fn dependent_access(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx<'_>)->Option<RustExpr>{
    let receiver=match expr{Expr::FieldAccess(receiver,_, _)=>receiver.as_ref(),Expr::Cast{expr,..}|Expr::InstanceOf{expr,..}=>expr.as_ref(),_=>return None};
    let shape=infer_expr_shape_with_context(receiver,env,ctx.expr_shape_context());
    if matches!(expr,Expr::Cast{..}|Expr::InstanceOf{..})
        && crate::source_class_views::array_contains_view(&shape.java_ty,ctx.representations){
        return Some(unsupported_class_view("SOURCE class view array runtime casts require an original-header element codec"));
    }
    matches!(shape.dispatch,DispatchShape::SourceClassView{..}).then(||unsupported_class_view("SOURCE class view dependent field/capture or runtime-cast operation is unsupported"))
}
pub(super) fn identity_capability(shape:&RustSlotShape,ctx:LowerCtx<'_>)->bool{
    matches!(shape.dispatch,DispatchShape::SourceClassView{..})&&complete(&shape.java_ty,ctx).is_ok()
}

/// Until original-header erasure/interface recovery has a selected physical
/// receipt, reject that demanded edge instead of boxing the operation proxy.
pub(super) fn refuse_slot(expr:&Expr,env:&ShapeEnv,slot:&Slot,ctx:LowerCtx<'_>)->Option<RustExpr>{
    let target=slot_target_shape(slot)?;
    let actual=infer_expr_shape_with_context(expr,env,ctx.expr_shape_context());
    if crate::source_class_views::array_contains_view(&actual.java_ty,ctx.representations){
        fn same_array(left:&JavaType,right:&JavaType,ctx:LowerCtx<'_>)->bool{
            let left=crate::types::without_nullable(left);let right=crate::types::without_nullable(right);
            match(left,right){
                (JavaType::Array(a),JavaType::Array(b))=>same_array(a,b,ctx),
                (JavaType::Named{name:a,args:aa},JavaType::Named{name:b,args:ba})=>aa==ba&&ctx.representations.same_current_source_owner_in_program(a,b,ctx.facts,ctx.support_local_type_program),
                _=>false,
            }
        }
        if target.view==ViewShape::ReferenceArray || target.native_allocation.sync()
            ||!same_array(&actual.java_ty,&target.java_ty,ctx){
            return Some(unsupported_class_view("SOURCE class view array erasure/covariance requires an original-header element codec"));
        }
    }
    if matches!(actual.dispatch,DispatchShape::SourceClassView{..})
        && !matches!(target.dispatch,DispatchShape::SourceClassView{..}) {
        return Some(unsupported_class_view("SOURCE class view erasure/interface/capture transport requires an original-header receipt"));
    }
    None
}
