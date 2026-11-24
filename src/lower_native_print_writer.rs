//! Selected native PrintWriter calls retain complete operation owners.
use super::*;
use crate::native_print_writer_original_provider::{self as provider, NativePrintWriterConstructorKind as Kind};

fn pw_header(shape: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    external_original_reference::header(shape, env.type_env(), ctx)
        .is_some_and(|recipe| recipe.is_default_native_print_writer())
}

/// Copy the exact physical reference, including whole and nullable loans. A
/// nominal subtype is not permission to copy an erased or payload carrier.
fn retain(expr: &Expr, actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx, expected: &str)
    -> Option<(RustExpr, RustSlotShape)>
{
    if actual.view != ViewShape::Native || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty() || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.has_nested() { return None; }
    let mut owned=actual.clone(); owned.ownership=OwnershipShape::Owned;
    owned.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    let mut element=owned.clone(); element.java_ty=element.optional_element_type().unwrap_or_else(||element.java_ty.clone());
    let rendered=emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&element,ctx.facts,ctx.representations));
    if rendered!=expected && !(expected=="PrintStream" && rendered=="crate::PrintStream") {return None;}
    let expected=rendered.as_str();
    let mut private=env.clone();
    let loan_name=fresh(&mut private,"__java_pw_loan");
    let physical=rust_type_for_slot_with_facts_and_representations(actual,ctx.facts,ctx.representations);
    let owning=rust_type_for_slot_with_facts_and_representations(&owned,ctx.facts,ctx.representations);
    let value=apply_result_propagation_policy_from_ctx(lower_expr(expr,env,ctx),expr,env,ctx);
    let value=if physical==owning {
        function_call_projection(RustExpr::raw_leaf(format!("<{} as std::clone::Clone>::clone",emit::emit_type(&owning))),vec![force_shared_borrow_projection(value)])
    } else if matches!(&physical,RustType::Ref{inner,..} if inner.as_ref()==&owning) {
        function_call_projection(RustExpr::raw_leaf(format!("<{} as std::clone::Clone>::clone",emit::emit_type(&owning))),vec![value])
    } else if owned.optional_element_type().is_some() && matches!(&physical,RustType::Option(inner)
        if matches!(inner.as_ref(),RustType::Ref{inner,..} if emit::emit_type(inner)==expected)) {
        receiver_method_call_projection_exact(receiver_method_call_projection_exact(value,"as_ref",vec![]),"map",vec![
            RustExpr::raw_leaf(format!("|{loan_name}| <{expected} as std::clone::Clone>::clone(&**{loan_name})"))])
    } else {return None;};
    Some((value,owned))
}
fn fresh(env:&mut ShapeEnv,base:&str)->String {
    let name=env.fresh_local_name(base);
    env.insert_local_shape(name.clone(),value_shape(JavaType::Void));
    name
}
fn current_builder(owner:&str,env:&ShapeEnv,ctx:LowerCtx)->bool {
    ctx.facts.java_string_identity_representation
        && !java_type_is_in_scope_type_parameter(&crate::parser::parse_type(owner),ctx)
        && !crate::call_plan::java_type_owner_is_parsed_source(owner,env.type_env(),ctx.facts)
        && provider::current(owner,ctx.facts)
}
fn binding(name:&str,value:RustExpr)->RustStmt {
    RustStmt::Let{mutable:false,name:name.into(),ty:None,value:Some(value)}
}

pub(super) fn lower_constructor(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<RustExpr> {
    if !crate::call_plan::new_expression_is_plain(expr){return None;}
    let Expr::New{ty,args,resolved,..}=expr else{return None;};
    let kind=match provider::selected_constructor(ty,resolved.as_ref(),args,env.type_env(),ctx.facts) {
        Some(kind)=>kind,
        None=>{
            let selected=crate::external_original_reference_provider::selected(ty,env.type_env(),ctx.facts)
                .is_some_and(|recipe|recipe.is_default_native_print_writer());
            return selected.then(||crate::unsupported::compile_error_expr("unsupported native PrintWriter constructor descriptor or transport"));
        }
    };
    let actual=physical_call_value_shape(&args[0],env,ctx);
    let input=actual.optional_element_type().unwrap_or_else(||actual.java_ty.clone());
    let owner=concrete_java_type_name(&input)?;
    let expected=match owner {
        "PrintWriter"|"java.io.PrintWriter"=>"JavaIoPrintWriter",
        "StringWriter"|"java.io.StringWriter"=>"StringWriter",
        "BufferedWriter"|"java.io.BufferedWriter"=>"BufferedWriter",
        "OutputStreamWriter"|"java.io.OutputStreamWriter"=>"OutputStreamWriter",
        "Writer"|"java.io.Writer"=>"Writer",
        "PrintStream"|"java.io.PrintStream"=>"PrintStream",
        "ByteArrayOutputStream"|"java.io.ByteArrayOutputStream"=>"ByteArrayOutputStream",
        "FileOutputStream"|"java.io.FileOutputStream"=>"FileOutputStream",
        "OutputStream"=>"OutputStream", "java.io.OutputStream"=>"JavaIoOutputStream",_=>return None,
    };
    let Some((value,owned))=retain(&args[0],&actual,env,ctx,expected) else {
        return Some(crate::unsupported::compile_error_expr("unsupported native PrintWriter constructor: argument lacks physical native operation owner"));
    };
    let (transport,factory)=match kind {Kind::Writer=>("Writer","from_writer_result"),Kind::OutputStream=>("OutputStream","from_output_stream_result")};
    let mut staged=env.clone();
    let input_name=fresh(&mut staged,"__java_pw_constructor_input");
    let auto_name=fresh(&mut staged,"__java_pw_auto_flush");
    let mut stmts=vec![binding(&input_name,value)];
    let auto=if args.len()==2 {
        let value=apply_result_propagation_policy_from_ctx(lower_expr(&args[1],env,ctx),&args[1],env,ctx);
        stmts.push(binding(&auto_name,value)); RustExpr::Var(auto_name)
    } else {RustExpr::raw_leaf("false")};
    let input=if owned.optional_element_type().is_some(){
        receiver_method_call_projection_exact(RustExpr::Var(input_name.clone()),"map",vec![RustExpr::path([transport,"from"])])
    } else {option_some_projection(function_call_projection(RustExpr::path([transport,"from"]),vec![RustExpr::Var(input_name.clone())]))};
    let result=function_call_projection(RustExpr::path(["JavaIoPrintWriter",factory]),vec![input,auto]);
    let shape=value_shape(ty.clone());
    Some(RustExpr::shaped_as(RustExprShape::ResultPropagated,Some(shape),RustExpr::Block{stmts,tail:Some(Box::new(apply_result_value_policy_from_ctx(result,ctx)))}))
}

fn call(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<(&'static str,RustSlotShape)> {
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    let method=match (name.as_str(),args.len()) {
        ("println",0)=>"new_line_result",("println",1)=>"println_object_with_result",
        ("flush",0)=>"flush_result",("close",0)=>"close_result",("checkError"|"check_error",0)=>"check_error_result",_=>return None,
    };
    if !pw_header(&physical_call_value_shape(receiver,env,ctx),env,ctx){return None;}
    if let Some(call)=resolved {
        if !call.invocation_is_consistent() || call.kind!=crate::java_ir::CallKind::Instance
            || call.arg_target_types.len()!=args.len()
            || !matches!(call.declaring_type.as_str(),"PrintWriter"|"java.io.PrintWriter")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env.type_env(),ctx.facts){return None;}
        if args.len()==1 && !matches!(crate::types::without_nullable(&call.arg_target_types[0]),JavaType::String)
            && !java_type_is_plain_object(crate::types::without_nullable(&call.arg_target_types[0])) {return None;}
    }
    Some((method,value_shape(if method=="check_error_result"{JavaType::Primitive(PrimitiveType::Boolean)}else{JavaType::Void})))
}
pub(super) fn call_shape(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<RustSlotShape>{call(expr,env,ctx).map(|(_,shape)|shape)}

pub(super) fn lower_call(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<(RustExpr,RustSlotShape)> {
    let (method,shape)=call(expr,env,ctx)?;
    let Expr::Call{receiver:Some(receiver),args,..}=expr else{return None;};
    if !args.is_empty() && !ctx.facts.java_string_identity_representation {
        return Some((crate::unsupported::compile_error_expr("unsupported native PrintWriter text call: selected managed String backend required"),shape));
    }
    let (value,actual)=retain(receiver,&physical_call_value_shape(receiver,env,ctx),env,ctx,"JavaIoPrintWriter")?;
    let mut staged=env.clone();
    let receiver_name=fresh(&mut staged,"__java_pw_receiver");
    let argument_name=fresh(&mut staged,"__java_pw_argument");
    let checked_name=fresh(&mut staged,"__java_pw_checked_receiver");
    let mut stmts=vec![binding(&receiver_name,value)];
    let argument=if let Some(arg)=args.first(){
        let actual=physical_call_value_shape(arg,env,ctx);
        let element=actual.optional_element_type().unwrap_or_else(||actual.java_ty.clone());
        if matches!(arg,Expr::Literal(Literal::Null)) || crate::effective_facts::EffectiveFacts::new(ctx.facts).native_jdk_string_owner(&element).is_some(){
            let target=RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));
            let text=lower_expr_for_slot(arg,env,Slot::Assignment(target),ctx);
            let text=apply_result_propagation_policy_from_ctx(text,arg,env,ctx);
            stmts.push(binding(&argument_name,text));
            Some(RustExpr::Var(argument_name.clone()))
        } else {
            let name=concrete_java_type_name(&element)?;
            let native=crate::stdlib::canonical_external_receiver_type_key(name);
            if !matches!(native.as_str(),"StringBuilder"|"StringBuffer") || !current_builder(name,env,ctx) {
                return Some((crate::unsupported::compile_error_expr("unsupported native PrintWriter.println(Object): no checked native text owner"),shape));
            }
            // Reuse the existing positive native text call plan, not Display.
            let synthetic=Expr::Call{ origin: Default::default(),receiver:Some(Box::new(Expr::Var(argument_name.clone(), Default::default()))),name:"toString".into(),type_args:vec![],args:vec![],resolved:None};
            let (value,owned)=retain(arg,&actual,env,ctx,&native)?;
            staged.insert_local_shape(argument_name.clone(),owned.clone());
            lower_native_text_to_string(&synthetic,&staged,ctx)?;
            stmts.push(binding(&argument_name,value));
            let text=if owned.optional_element_type().is_some(){
                RustExpr::raw_leaf(format!("match {argument_name}.as_ref() {{ Some(value) => Some({native}::to_string(value)), None => Some({}) }}", if ctx.facts.java_string_identity_representation { "JavaString::intern_literal(\"null\")" } else { "String::from(\"null\")" }))
            }else{option_some_projection(function_call_projection(RustExpr::path([native.as_str(),"to_string"]),vec![force_shared_borrow_projection(RustExpr::Var(argument_name.clone()))]))};
            Some(text)
        }
    }else{None};
    let receiver=if actual.optional_element_type().is_some(){unwrap_required_java_value(RustExpr::Var(receiver_name.clone()),ctx)}else{RustExpr::Var(receiver_name.clone())};
    stmts.push(binding(&checked_name,receiver));
    let (method,arguments)=if let Some(text)=argument {
        let text=if ctx.facts.java_string_identity_representation {text} else {
            receiver_method_call_projection_exact(text,"map",vec![RustExpr::raw_leaf("|__java_pw_text| JavaUtf16::from_units(__java_pw_text.java_text_view().units().to_vec())")])
        };
        (method,vec![RustExpr::Closure{is_move:false,params:vec![],return_type:None,
            body:RustClosureBody::Expr(Box::new(function_call_projection(RustExpr::path(["Ok"]),vec![text]))) }])
    }else{(method,vec![])};
    let result=receiver_method_call_projection_exact(RustExpr::Var(checked_name),method,arguments);
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated,Some(shape.clone()),RustExpr::Block{stmts,tail:Some(Box::new(apply_result_value_policy_from_ctx(result,ctx)))}),shape))
}
