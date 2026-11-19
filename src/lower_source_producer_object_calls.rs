//! Attributed Object operations on complete owning SOURCE producer headers.
//! No method-leaf fallback, erased-payload recovery, or copied Rust owner loans.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Operation { Equals, Hash, Text, Class }

fn native_object_type(ty:&JavaType,ctx:LowerCtx)->bool {
    let effective=crate::effective_facts::EffectiveFacts::new(ctx.facts);
    matches!(crate::types::without_nullable(ty),JavaType::Named{name,args}
        if args.is_empty()&&matches!(name.as_str(),"Object"|"java.lang.Object"))
        && effective.native_erased_object_carrier(ty)
        && !effective.parsed_source_controls_native_carrier(ty)
}
fn selected_operation(expr:&Expr,ctx:LowerCtx)->Option<Operation> {
    let Expr::Call{receiver:Some(_),name,args,resolved:Some(call),..}=expr else{return None};
    if call.kind!=CallKind::Instance || !call.invocation_is_consistent(){return None;}
    let invocation=call.invocation.as_ref()?;
    if !invocation.structurally_valid() || !invocation.pending_poly_arguments.is_empty()
        || !invocation.declaration.owner_type_params.is_empty()
        || !invocation.declaration.type_params.is_empty()
        || invocation.declaration.java_name!=*name
        || !native_object_type(&JavaType::Named{name:call.declaring_type.clone(),args:vec![]},ctx)
    {return None;}
    let operation=match (invocation.declaration.java_name.as_str(),args.len()) {
        ("equals",1) if invocation.declaration.declared_params.len()==1
            && !invocation.declaration.declared_params[0].is_varargs
            && native_object_type(&invocation.declaration.declared_params[0].ty,ctx)
            && call.arg_target_types.first().is_some_and(|ty|native_object_type(ty,ctx))
            && call.return_type==JavaType::Primitive(PrimitiveType::Boolean)=>Operation::Equals,
        ("hashCode",0) if invocation.declaration.declared_params.is_empty()
            && call.return_type==JavaType::Primitive(PrimitiveType::Int)=>Operation::Hash,
        ("toString",0) if invocation.declaration.declared_params.is_empty()
            && crate::native_jdk_string::owner(crate::types::without_nullable(&call.return_type),&crate::effective_facts::EffectiveFacts::new(ctx.facts)).is_some()=>Operation::Text,
        ("getClass",0) if invocation.declaration.declared_params.is_empty()
            && native_class_token_marker_type(&call.return_type,ctx).is_some()
            && ["Class","java.lang.Class"].iter().all(|owner|
                !crate::native_jdk_string::replacement_backend_selected(owner,&crate::effective_facts::EffectiveFacts::new(ctx.facts)))=>Operation::Class,
        _=>return None,
    };
    Some(operation)
}
pub(super) fn native_provider(owner:&str,name:&str,args:&[JavaType],ctx:LowerCtx)->bool {
    let effective=crate::effective_facts::EffectiveFacts::new(ctx.facts);
    let replacement=|p|p!=crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)>=crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel);
    if crate::native_jdk_string::replacement_backend_selected(owner,&effective){return false;}
    let rust_name=crate::parser::to_snake_case(name);
    [name,rust_name.as_str()].iter().all(|name| {
        !ctx.facts.facade_abi_for_external_call(owner,name,args.len(),args).is_some_and(|f|replacement(f.provenance))
        && !ctx.facts.external_rust_result_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|f|replacement(f.provenance))
        && !ctx.facts.external_rust_return_type_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|f|replacement(f.provenance))
        && !ctx.facts.external_crate_api_mapping_for_receiver(owner,name,Some(args.len())).is_some_and(|f|replacement(f.provenance))
        && !ctx.facts.external_api_effect_for_call(Some(owner),name,args).is_some_and(|f|replacement(f.provenance))
    })
}

// A fresh emitted SOURCE call can retain its existing legacy Object result
// box across dispatch. This is transport only: the runtime still requires an
// actual canonical header inside it and preserves PendingArgumentHeader.
// Locals/fields are deliberately excluded: moving a non-Clone Any box or
// retaining a payload loan across Java equals would need a separate receipt.
fn legacy_owned_source_argument(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<RustSlotShape> {
    let Expr::Call{name,resolved:Some(call),..}=expr else{return None};
    if !call.invocation_is_consistent() || !call_has_emitted_source_owner(expr,env,ctx)
        || !native_provider(&call.declaring_type,name,&call.arg_target_types,ctx) {return None;}
    let invocation=call.invocation.as_ref()?;
    if !invocation.structurally_valid() || !invocation.pending_poly_arguments.is_empty() {return None;}
    let declared=source_method_return_shape_for_call(expr,env,ctx)?;
    let actual=physical_call_value_shape(expr,env,ctx);
    if actual.ownership!=OwnershipShape::Owned || declared.ownership!=OwnershipShape::Owned
        || !native_object_type(crate::types::without_nullable(&actual.java_ty),ctx)
        || !native_object_type(crate::types::without_nullable(actual.nominal_java_type()),ctx)
        || !native_object_erasure_uses_default_backend(&actual.java_ty,ctx)
        || crate::erased_reference_storage::canonical_header_slot(&actual,ctx.facts)
    {return None;}
    let boxed=RustType::Generic{base:"Box".into(),args:vec![RustType::DynTrait("std::any::Any".into())]};
    let expected=if actual.optional_element_type().is_some(){RustType::Option(Box::new(boxed))}else{boxed};
    let render=|shape|rust_type_for_slot_with_facts_and_representations(shape,ctx.facts,ctx.representations);
    if render(&actual)!=expected || render(&declared)!=expected {return None;}
    Some(actual)
}

pub(super) fn lower(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx,refinements:&ExprRefinements)
    ->Option<(RustExpr,RustSlotShape)>
{
    let operation=selected_operation(expr,ctx)?;
    let Expr::Call{receiver:Some(receiver),name,args,resolved:Some(call),..}=expr else{unreachable!()};
    if matches!(receiver.as_ref(),Expr::Super){return None;}
    let actual=physical_call_value_shape(receiver,env,ctx);
    if !matches!(actual.ownership,OwnershipShape::Owned|OwnershipShape::SharedBorrow|OwnershipShape::MutableBorrow){return None;}
    let invocation=crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
        &actual,ctx.support_local_type_program,ctx.facts,ctx.representations,ctx.signatures)?;
    let recipe=&invocation.original;
    let declaration=recipe.producer.declaration.declaration();
    if !ctx.source_emission.contains_declaration(declaration)
        || ![call.declaring_type.as_str(),declaration.name.as_str()].iter().all(|owner|
            native_provider(owner,name,&call.arg_target_types,ctx))
    {return None;}
    let mut result_shape=match operation {
        Operation::Equals=>value_shape(JavaType::Primitive(PrimitiveType::Boolean)),
        Operation::Hash=>value_shape(JavaType::Primitive(PrimitiveType::Int)),
        Operation::Text=>value_shape(crate::types::optional_java_type(JavaType::String)),
        Operation::Class=>projected_storage_shape_for_java_type(ctx.representations,
            crate::types::without_nullable(&call.return_type).clone()),
    };
    let marker=if operation==Operation::Class {Some(native_class_token_marker_type(&result_shape.java_ty,ctx)?)}else{None};
    // A pure protocol read copies the original owning header while any field
    // loan still exists; its statement ends before Java argument evaluation.
    let value=apply_result_propagation_policy_from_ctx(
        lower_expr_for_slot_with_refinements(receiver,env,Slot::Assignment(actual.clone()),ctx,refinements),receiver,env,ctx);
    let receiver_fragment=ctx.render_runtime_expr(&value);
    let nullable=actual.optional_element_type().is_some();
    let snapshot=if nullable {
        format!("({}).as_ref().map(|__java_producer| __java_producer.{}())",receiver_fragment.text(),recipe.method_name)
    }else{format!("({}).{}()",receiver_fragment.text(),recipe.method_name)};
    let receiver_name=env.fresh_local_name("__java_source_object_receiver");
    let argument_name=env.fresh_local_name("__java_source_object_argument");
    let mut argument_nullable=true;
    let argument=if operation==Operation::Equals {
        if let Some(actual)=legacy_owned_source_argument(&args[0],env,ctx) {
            argument_nullable=actual.optional_element_type().is_some();
            let value=lower_expr_with_refinements(&args[0],env,ctx,refinements);
            let value=apply_result_propagation_policy_from_ctx(value,&args[0],env,ctx);
            Some(ctx.render_runtime_expr(&value))
        }else{
        let mut target=projected_storage_shape_for_java_type(ctx.representations,
            crate::types::optional_java_type(crate::parser::parse_hierarchy_type("java.lang.Object")));
        target.ownership=OwnershipShape::Owned;target.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        target.dispatch=DispatchShape::Concrete;target.view=ViewShape::Native;
        target.erased_reference_storage.require_canonical_at(&[]);
        let value=lower_expr_for_slot_with_refinements(&args[0],env,Slot::Argument(target),ctx,refinements);
        let value=apply_result_propagation_policy_from_ctx(value,&args[0],env,ctx);
        Some(ctx.render_runtime_expr(&value))
        }
    }else{None};
    let argument_ref=if argument_nullable {format!("{argument_name}.as_ref().map(|value| value as &dyn std::any::Any)")}else{format!("Some(&{argument_name} as &dyn std::any::Any)")};
    let call=match operation {
        Operation::Equals=>format!("java_erased_any_equals_result(&__java_original, {argument_ref})"),
        Operation::Hash=>"java_erased_any_hash_code_result(&__java_original)".to_string(),
        Operation::Text=>"java_erased_any_object_string_result(&__java_original)".to_string(),
        Operation::Class=>{
            let token=RustExpr::raw_leaf("__java_original.java_runtime_class().expect(\"SOURCE producer original header lost mandatory Class capability\")");
            let class=retag_native_class_token(token,false,marker.unwrap());
            let text=ctx.render_runtime_expr(&class);
            format!("Ok::<_, JavaException>({})",text.text())
        },
    };
    let null=ctx.render_runtime_expr(&crate::exception_lowering::java_null_pointer_exception_expr());
    let invocation=if nullable {
        format!("match {receiver_name} {{ Some(__java_original) => {call}, None => Err({}) }}",null.text())
    }else{format!("{{ let __java_original = {receiver_name}; {call} }}")};
    let statement=argument.as_ref().map(|value|format!("let {argument_name} = {};",value.text())).unwrap_or_default();
    let text=format!("{{ let {receiver_name} = {{ {snapshot} }}; {statement} {invocation} }}");
    let mut fragments=vec![&receiver_fragment,&null];if let Some(value)=&argument{fragments.push(value);}
    let value=crate::runtime_support::RenderedFragment::combine(text,&fragments).into_expr();
    let value=crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::ErasedObjectCore).preserve(value);
    let completion=if ctx.result_propagation_mode==ResultPropagationMode::Propagate{RustExprShape::ResultPropagated}else{RustExprShape::ResultPanicRecovered};
    let value=apply_result_value_policy_from_ctx(value,ctx);
    // Class is always non-null. Text preserves an override's legal null result.
    if operation==Operation::Class {result_shape.java_ty=crate::types::without_nullable(&result_shape.java_ty).clone();}
    Some((RustExpr::shaped_as(completion,Some(result_shape.clone()),value),result_shape))
}

#[cfg(test)]
#[path="lower_source_producer_object_calls_tests.rs"]
mod tests;
