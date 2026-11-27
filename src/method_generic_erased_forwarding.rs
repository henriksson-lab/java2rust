//! Positive physical forwarding for unbounded method reference binders.
//! Distinct from proving a Java binder absent: its nominal uses remain live.
use super::*;
use crate::{effective_facts::EffectiveFacts, facts::FactSet, representation::RepresentationPlan};
use crate::signature::{MethodKey, SignaturePlan};
use crate::slot_shape::{RustSlotShape, OwnershipShape, BorrowTarget, ViewShape, DispatchShape};

fn contains(ty:&JavaType,binder:&str)->bool { !ty_absent(ty,binder) }
fn bare(ty:&JavaType,binder:&str)->bool {
    matches!(crate::types::without_nullable(ty),JavaType::Named{name,args} if name==binder&&args.is_empty())
}
fn class_role(ty:&JavaType,scope:&[String],facts:&FactSet)->bool {
    let JavaType::Named{name,args}=crate::types::without_nullable(ty)else{return false};
    let effective=EffectiveFacts::new(facts);
    args.len()==1&&matches!(name.as_str(),"Class"|"java.lang.Class")&&!scope.contains(name)
        && !effective.has_parsed_source_definition(ty)
        && effective.allows_platform_hierarchy_fallback(name)
        && crate::slot_render::native_class_token_backend_available(&effective)
        && [name.as_str(),"java.lang.Class"].iter().all(|owner|
            !crate::native_jdk_string::replacement_backend_selected(owner,&effective))
}
pub(super) fn supplier_role(ty:&JavaType,scope:&[String],facts:&FactSet)->bool {
    let JavaType::Named{name,args}=crate::types::without_nullable(ty)else{return false};
    let effective=EffectiveFacts::new(facts);
    let foreign=|p|matches!(p,crate::facts::FactProvenance::UserOverride
        |crate::facts::FactProvenance::ExternalLibraryPack|crate::facts::FactProvenance::ParsedSource);
    args.len()==1&&matches!(name.as_str(),"Supplier"|"java.util.function.Supplier")&&!scope.contains(name)
        &&[name.as_str(),"java.util.function.Supplier"].iter().all(|owner|
            effective.allows_platform_hierarchy_fallback(owner)
            &&!crate::native_jdk_string::replacement_backend_selected(owner,&effective)
            &&!facts.facade_abi_for_external_call(owner,"get",0,&[]).is_some_and(|f|foreign(f.provenance))
            &&!facts.external_rust_result_for_receiver(Some(owner),"get",Some(0)).is_some_and(|f|foreign(f.provenance))
            &&!facts.external_rust_return_type_for_receiver(Some(owner),"get",Some(0)).is_some_and(|f|foreign(f.provenance)))
        &&effective.native_functional_carrier(ty).is_some_and(|sam|
            sam.inputs().is_empty()&&matches!(sam.returns(),Some(crate::stdlib::FunctionalTypeSource::TypeArgument(0))))
}
fn producer_role<'a>(ty:&JavaType,scope:&[String],reps:&'a RepresentationPlan,facts:&FactSet)
    ->Option<&'a crate::source_callback_erasure::SourceProducerDeclaration>{
    let JavaType::Named{name,args}=crate::types::without_nullable(ty)else{return None};
    if scope.contains(name){return None;}
    let proof=reps.source_producer_declaration_for_name(name,facts)?;
    (args.len()==proof.declaration().type_params.len()).then_some(proof)
}
struct Check<'a>{binder:&'a str,scope:&'a [String],reps:&'a RepresentationPlan,facts:&'a FactSet,seed:bool,calls:Vec<ResolvedCall>}
impl Check<'_>{
    fn ty(&mut self,ty:&JavaType)->bool {
        if !contains(ty,self.binder){
            return !matches!(ty,JavaType::Unknown(_));
        }
        if bare(ty,self.binder){return true;}
        if let JavaType::Nullable(inner)=ty{return self.ty(inner);}
        if class_role(ty,self.scope,self.facts){return true;}
        if supplier_role(ty,self.scope,self.facts){
            let JavaType::Named{args,..}=ty else{return false};
            self.seed=true;return bare(&args[0],self.binder);
        }
        if let Some(proof)=producer_role(ty,self.scope,self.reps,self.facts){
            let JavaType::Named{args,..}=ty else{return false};
            self.seed=true;
            return args.iter().enumerate().all(|(i,arg)|!contains(arg,self.binder)
                ||i==proof.result_ordinal()&&bare(arg,self.binder));
        }
        false
    }
    fn coercions(&mut self,cs:&[JavaCoercionEvidence],args:&[Expr])->bool{
        cs.iter().all(|c|{
            // A completed invocation retains the poly-expression sentinel,
            // not a fictitious nominal type for a lambda. Its actual body is
            // checked separately by expr(); only this selected Supplier role
            // may interpret that sentinel as a supported forwarding boundary.
            let lambda=matches!((&c.kind,&c.actual,args.get(c.arg_index)),
                (crate::java_ir::JavaCoercionKind::LambdaAdaptation,JavaType::Unknown(kind),Some(Expr::Lambda{params,..}))
                    if kind=="lambda"&&params.is_empty())
                &&supplier_role(&c.target,self.scope,self.facts);
            (lambda||self.ty(&c.actual))&&self.ty(&c.target)
        })
    }
    fn expr(&mut self,expr:&Expr)->bool {
        match expr {
            Expr::Literal(_)|Expr::This|Expr::Super|Expr::Var(_, _)=>true,
            Expr::FieldAccess(e,_, _)|Expr::Unary{expr:e,..}=>self.expr(e),
            Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>self.expr(a)&&self.expr(b),
            Expr::ArrayCreation{element_type,dimensions,initializer}=>!contains(element_type,self.binder)
                &&dimensions.iter().all(|e|self.expr(e))&&initializer.as_ref().is_none_or(|xs|xs.iter().all(|e|self.expr(e))),
            Expr::ArrayInitializer(xs)=>xs.iter().all(|e|self.expr(e)),
            Expr::Ternary{origin: _,condition,then_expr,else_expr}=>self.expr(condition)&&self.expr(then_expr)&&self.expr(else_expr),
            Expr::Switch{selector,cases}=>self.expr(selector)&&cases.iter().all(|c|self.labels(&c.labels)&&self.expr(&c.value)),
            Expr::Call{receiver,type_args,args,resolved,..}=>{
                if let Some(call)=resolved {
                    if !call.invocation_is_consistent()||call.declaring_type==self.binder{return false;}
                    if self.reps.source_producer_declaration_for_name(&call.declaring_type,self.facts)
                        .is_some_and(|proof|MethodKey::source_method(proof.declaration(),proof.method()).rust_name==call.rust_name)
                        &&contains(&call.return_type,self.binder){self.seed=true;}
                    if call.type_args.iter().any(|ty|contains(ty,self.binder))
                        ||contains(&call.return_type,self.binder)||call.arg_target_types.iter().any(|ty|contains(ty,self.binder)){
                        self.calls.push(call.clone());
                    }
                    if !call.type_args.iter().all(|t|self.ty(t))||!self.ty(&call.return_type)
                        ||!call.arg_target_types.iter().all(|t|self.ty(t))||!self.coercions(&call.arg_coercions,args){return false;}
                }
                receiver.as_deref().is_none_or(|e|self.expr(e))&&type_args.iter().all(|t|self.ty(t))&&args.iter().all(|e|self.expr(e))
            },
            Expr::New{ty,qualifier,args,body:None,resolved,..}=>!contains(ty,self.binder)&&self.ty(ty)
                &&qualifier.as_deref().is_none_or(|e|self.expr(e))&&args.iter().all(|e|self.expr(e))
                &&resolved.as_ref().is_none_or(|c|c.declaring_type!=self.binder&&self.ty(&c.constructed_type)
                    &&c.params.iter().all(|p|self.ty(&p.ty))&&self.coercions(&c.arg_coercions,args)),
            Expr::Cast{ty,expr, .. }=>{
                if bare(ty,self.binder)&&matches!(expr.as_ref(),Expr::Call{resolved:Some(call),..}
                    if self.reps.source_producer_declaration_for_name(&call.declaring_type,self.facts)
                        .is_some_and(|proof|MethodKey::source_method(proof.declaration(),proof.method()).rust_name==call.rust_name))
                {self.seed=true;}
                self.ty(ty)&&self.expr(expr)
            },
            Expr::InstanceOf{ty,expr,..}=>!contains(ty,self.binder)&&self.expr(expr),
            Expr::ClassLiteral(ty, _)=>!contains(ty,self.binder),
            Expr::Lambda{params,body,..}=>params.is_empty()&&match body{
                LambdaBody::Expr(e)=>self.expr(e),LambdaBody::Block(b)=>self.block(b)},
            Expr::MethodReference{target,receiver,..}=>target!=self.binder
                &&!target.strip_prefix(self.binder).is_some_and(|tail|tail.starts_with('.')||tail.starts_with('$'))
                &&receiver.as_deref().is_none_or(|e|self.expr(e)),
            Expr::New{body:Some(_),..}|Expr::Raw(_)|Expr::Unsupported{..}=>false,
        }
    }
    fn labels(&mut self,ls:&[SwitchLabel])->bool{ls.iter().all(|l|match l{SwitchLabel::Default=>true,SwitchLabel::Expr(e)=>self.expr(e)})}
    fn block(&mut self,b:&Block)->bool{b.statements.iter().all(|s|self.stmt(s))}
    fn stmt(&mut self,s:&Stmt)->bool {
        match s {
            Stmt::VarDecl{ty,initializer,..}=>self.ty(ty)&&initializer.as_ref().is_none_or(|e|self.expr(e)),
            Stmt::Assign{target,value}=>self.expr(target)&&self.expr(value),
            Stmt::Expr(e)|Stmt::Throw(e)=>self.expr(e),Stmt::Return(e)=>e.as_ref().is_none_or(|e|self.expr(e)),
            Stmt::If{condition,then_block,else_block}=>self.expr(condition)&&self.block(then_block)&&else_block.as_ref().is_none_or(|b|self.block(b)),
            Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>self.expr(condition)&&self.block(body),
            Stmt::For{init,condition,update,body,..}=>init.iter().all(|s|self.stmt(s))&&condition.as_ref().is_none_or(|e|self.expr(e))&&update.iter().all(|e|self.expr(e))&&self.block(body),
            Stmt::EnhancedFor{var_type,iterable,body,..}=>self.ty(var_type)&&self.expr(iterable)&&self.block(body),
            Stmt::Switch{selector,cases}=>self.expr(selector)&&cases.iter().all(|c|self.labels(&c.labels)&&c.statements.iter().all(|s|self.stmt(s))),
            Stmt::Try{resources,body,catches,finally_block}=>resources.iter().all(|s|self.stmt(s))&&self.block(body)
                &&catches.iter().all(|c|c.types.iter().all(|t|self.ty(t))&&self.block(&c.body))&&finally_block.as_ref().is_none_or(|b|self.block(b)),
            Stmt::Block(b)|Stmt::LabeledBlock{body:b,..}=>self.block(b),Stmt::Break(_)|Stmt::Continue(_)=>true,
            Stmt::LocalType(_)|Stmt::ConstructorInvocation{..}|Stmt::Unsupported(_)=>false,
        }
    }
    fn method(&mut self,m:&MethodDecl)->bool{
        self.ty(&m.return_type)&&m.params.iter().all(|p|self.ty(&p.ty))
            &&m.throws.iter().all(|t|!contains(t,self.binder))
            &&m.type_param_bounds.iter().flatten().all(|t|!contains(t,self.binder))
            &&m.body.as_ref().is_some_and(|b|self.block(b))
    }
}

/// Project value roles only. Class markers and SOURCE SAM result roles are
/// metadata, not native storage children. Nominal Java descriptors stay exact.
pub(super) fn project_slot(before:&RustSlotShape,binder:&str,scope:&[String],reps:&RepresentationPlan,facts:&FactSet)->Option<RustSlotShape>{
    if !contains(&before.java_ty,binder){return None;}
    let nominal=before.nominal_java_type().clone();let mut shape=before.clone();
    if bare(&before.java_ty,binder){
        let object=JavaType::Named{name:"java.lang.Object".into(),args:vec![]};
        let effective=EffectiveFacts::new(facts);
        if !effective.native_erased_object_carrier(&object)
            ||["Object","java.lang.Object"].iter().any(|owner|
                crate::native_jdk_string::replacement_backend_selected(owner,&effective)){return None;}
        shape.java_ty=if before.optional_element_type().is_some(){crate::types::nullable_java_type(object)}else{object};
        shape.erased_reference_storage.require_canonical_at(&[]);
        shape.ownership=OwnershipShape::Owned;shape.borrow_target=BorrowTarget::Carrier;shape.view=ViewShape::Native;shape.dispatch=DispatchShape::Concrete;
    }else if class_role(&before.java_ty,scope,facts){
        let base=crate::types::without_nullable(&before.java_ty);
        let JavaType::Named{name,..}=base else{return None};
        let token=JavaType::Named{name:name.clone(),args:vec![JavaType::Wildcard(None)]};
        shape.java_ty=if before.optional_element_type().is_some(){crate::types::nullable_java_type(token)}else{token};
    }else if supplier_role(&before.java_ty,scope,facts){
        let base=crate::types::without_nullable(&before.java_ty);
        let JavaType::Named{name,args}=base else{return None};
        let child=crate::shape_projection::native_collection_stored_child_shape(before,0,facts,reps)?;
        if !bare(&args[0],binder){return None;}
        let child=project_slot(&child,binder,scope,reps,facts)?;
        let supplier=JavaType::Named{name:name.clone(),args:vec![child.java_ty.clone()]};
        shape.java_ty=if before.optional_element_type().is_some(){crate::types::nullable_java_type(supplier)}else{supplier};
        shape.erased_reference_storage.require_canonical_at(&[0]);
    }else if producer_role(&before.java_ty,scope,reps,facts).is_none(){return None;}
    shape.retain_nominal_java_type(&nominal);Some(shape)
}

pub(super) fn physically_absent(shape:&RustSlotShape,binder:&str,scope:&[String],reps:&RepresentationPlan,facts:&FactSet)->bool{
    !contains(&shape.java_ty,binder)||producer_role(&shape.java_ty,scope,reps,facts).is_some()
}

pub(super) fn collect(program:&Program,support:&Program,signatures:&SignaturePlan,reps:&RepresentationPlan,facts:&FactSet)->Vec<MethodGenericProjection>{
    fn owners<'a>(ty:&'a TypeDecl,out:&mut Vec<&'a TypeDecl>){out.push(ty);for m in &ty.members{if let Member::Type(c)=m{owners(c,out)}}}
    fn raw_methods<'a>(ts:&'a [TypeDecl],owner:&OriginalDeclarationId,span:crate::diagnostics::Span,out:&mut Vec<&'a MethodDecl>){
        for ty in ts{
            if ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())==Some(owner){out.extend(ty.members.iter().filter_map(|m|match m{Member::Method(m)if m.span==span=>Some(m),_=>None}));}
            for m in &ty.members{if let Member::Type(c)=m{raw_methods(std::slice::from_ref(c),owner,span,out)}}
        }
    }
    let(mut primary,mut secondary)=(Vec::new(),Vec::new());
    for ty in &program.types{owners(ty,&mut primary)}for ty in &support.types{owners(ty,&mut secondary)}
    let all=primary.iter().chain(&secondary).copied().collect::<Vec<_>>();
    let mut candidates=Vec::<(MethodGenericProjection,Vec<usize>,Vec<(usize,Vec<ResolvedCall>)>)>::new();
    for ty in &all{
        if ty.kind!=TypeKind::Class||!ty.type_params.is_empty(){continue;}
        let Some(names)=ty.source_names.as_ref()else{continue};let Some(owner)=names.original_declaration.as_ref()else{continue};
        if !owner.matches_type_declaration(ty)||!reps.matches_current_source_identity(ty,facts){continue;}
        let peers=all.iter().filter(|p|p.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())==Some(owner)).collect::<Vec<_>>();
        if peers.iter().any(|p|**p!=*ty)
            ||[&primary,&secondary].iter().any(|role|role.iter().filter(|p|p.source_names.as_ref()
                .and_then(|n|n.original_declaration.as_ref())==Some(owner)).count()>1){continue;}
        for member in &ty.members{
            let Member::Method(method)=member else{continue};
            if method.type_params.is_empty()||method.type_param_bounds.iter().any(Option::is_some)||method.modifiers.iter().any(|m|matches!(m,Modifier::Native|Modifier::Abstract|Modifier::InheritedContract)){continue;}
            let Some(index)=method.original_type_context.as_ref().filter(|i|i.valid_original_syntax())else{continue};
            let Some(origin)=index.named_declaration_at(method.span,"method_declaration")else{continue};
            if !origin.is_direct_type_child_of(owner)||owner.original_source_arc().as_ref()!=index.original_source_text(){continue;}
            let raw_program=crate::parser::parse_java_source(index.original_source_text());if raw_program.diagnostics.has_errors(){continue;}
            let mut raw=Vec::new();raw_methods(&raw_program.program.types,owner,method.span,&mut raw);let[raw]=raw.as_slice()else{continue};
            if raw.type_param_bounds.iter().any(Option::is_some)||raw.name!=method.name||raw.params.len()!=method.params.len()||raw.modifiers!=method.modifiers||raw.type_params!=method.type_params
                ||raw.original_type_context.as_ref().and_then(|i|i.named_declaration_at(raw.span,"method_declaration"))!=Some(origin){continue;}
            let Some(signature)=signatures.method_signature(ty,method)else{continue};let(mut erased,mut direct,mut calls,mut header_origins)=(Vec::new(),Vec::new(),Vec::new(),Vec::new());
            for(ordinal,binder)in method.type_params.iter().enumerate(){
                if raw.type_param_bounds.get(ordinal).is_some_and(Option::is_some)||method.type_param_bounds.get(ordinal).is_some_and(Option::is_some){continue;}
                let mut check=Check{binder,scope:&method.type_params,reps,facts,seed:false,calls:Vec::new()};
                if !check.method(method)||declaration_absent(raw,&raw.type_params[ordinal]){continue;}
                let header=header_forwarding::analyze(ty,method,ordinal,support,reps,facts,signatures);
                if header.saw_header && header.proof.is_none(){continue;}
                if let Some(origin)=header.proof{check.seed=true;header_origins.push(origin);}
                // Every actual slot carrying this binder must be expressible
                // by the same selected value/metadata role recipe.
                if signature.params().iter().map(|p|p.shape()).chain(signature.locals().iter().map(|p|p.shape())).chain(signature.return_shape())
                    .any(|slot|contains(&slot.java_ty,binder)&&project_slot(slot,binder,&method.type_params,reps,facts).is_none()){continue;}
                erased.push(ordinal);if check.seed{direct.push(ordinal);}calls.push((ordinal,check.calls));
            }
            if erased.is_empty(){continue;}
            let retained=(0..method.type_params.len()).filter(|i|!erased.contains(i)).collect();
            let p=MethodGenericProjection{callable:JavaCallableKey::source_method_for_owner(JavaOwnerKey::resolved_source(names.canonical.clone()),method),owner:owner.clone(),owner_snapshot:(*ty).clone(),method:origin.clone(),declaration:method.clone(),retained,erased,header_origins};
            if !candidates.iter().any(|(old,_,_)|old==&p){candidates.push((p,direct,calls));}
        }
    }
    // Forward only across the actual selected SOURCE method/ordinal. A pure
    // unseeded <T>T identity method remains on the legacy ABI until a selected
    // producer/Supplier use reaches it in this finite method graph.
    fn at_path<'a>(ty:&'a JavaType,path:&[usize])->Option<&'a JavaType>{
        let ty=crate::types::without_nullable(ty);if path.is_empty(){return Some(ty);}
        let JavaType::Named{args,..}=ty else{return None};at_path(args.get(path[0])?,&path[1..])
    }
    fn paths(ty:&JavaType,binder:&str,path:&mut Vec<usize>,out:&mut Vec<Vec<usize>>){
        let ty=crate::types::without_nullable(ty);if bare(ty,binder){out.push(path.clone());return;}
        if let JavaType::Named{args,..}=ty{for(i,arg)in args.iter().enumerate(){path.push(i);paths(arg,binder,path,out);path.pop();}}
    }
    let key=|p:&MethodGenericProjection,i:usize|(p.method.clone(),i);
    let mut live=Vec::new();
    for(p,direct,_)in &candidates{for i in direct{live.push(key(p,*i));}}
    let mut edges=Vec::new();let mut invalid=Vec::new();
    for(p,_,calls)in &candidates{for(ordinal,calls)in calls{
        let caller=&p.declaration.type_params[*ordinal];
        for call in calls{
            if reps.source_producer_declaration_for_name(&call.declaring_type,facts)
                .is_some_and(|proof|MethodKey::source_method(proof.declaration(),proof.method()).rust_name==call.rust_name){continue;}
            let supplier=JavaType::Named{name:call.declaring_type.clone(),args:vec![JavaType::Named{name:caller.clone(),args:vec![]}]};
            if supplier_role(&supplier,&p.declaration.type_params,facts)&&matches!(call.rust_name.as_str(),"get"|"get_result"){continue;}
            let selected=candidates.iter().filter(|(callee,_,_)|
                reps.current_parsed_source_owner_with_facts(&call.declaring_type,facts)
                    ==Some(callee.owner_snapshot.name.as_str())
                &&MethodKey::source_method(&callee.owner_snapshot,&callee.declaration).rust_name==call.rust_name).collect::<Vec<_>>();
            let[(callee,_,_)]=selected.as_slice()else{invalid.push(key(p,*ordinal));continue;};
            let mut matched=false;
            for ci in &callee.erased{
                let cb=&callee.declaration.type_params[*ci];
                let explicit=call.type_args.get(*ci).is_some_and(|ty|bare(ty,caller));
                let mut pairs=vec![(&callee.declaration.return_type,&call.return_type)];
                pairs.extend(callee.declaration.params.iter().map(|p|&p.ty).zip(&call.arg_target_types));
                let corresponding=explicit||pairs.iter().any(|(declared,actual)|{
                    let mut positions=Vec::new();paths(declared,cb,&mut Vec::new(),&mut positions);
                    positions.iter().any(|path|at_path(actual,path).is_some_and(|ty|bare(ty,caller)))
                });
                if corresponding{edges.push((key(p,*ordinal),key(callee,*ci)));matched=true;}
            }
            if !matched{invalid.push(key(p,*ordinal));}
        }
    }}
    loop{let mut changed=false;for(a,b)in &edges{if !invalid.contains(a)&&!invalid.contains(b){
        if live.contains(a)&&!live.contains(b){live.push(b.clone());changed=true;}
        if live.contains(b)&&!live.contains(a){live.push(a.clone());changed=true;}
    }}if !changed{break;}}
    // A required edge into an inadmissible boundary invalidates its dependent
    // callers as well; an unrelated seeded sibling cannot repair the proof.
    loop{let mut changed=false;for(a,b)in &edges{if invalid.contains(b)&&!invalid.contains(a){invalid.push(a.clone());changed=true;}}if !changed{break;}}
    let mut out=Vec::new();for(mut p,_,_)in candidates{
        let method=p.method.clone();
        p.erased.retain(|i|live.contains(&(method.clone(),*i))&&!invalid.contains(&(method.clone(),*i)));
        if p.erased.is_empty(){continue;}
        p.retained=(0..p.declaration.type_params.len()).filter(|i|!p.erased.contains(i)).collect();
        p.header_origins.retain(|origin|p.erased.contains(&origin.ordinal()));
        let Some(signature)=signatures.method_signature(&p.owner_snapshot,&p.declaration)else{continue};
        if p.retained.iter().any(|ordinal|{
            let binder=&p.declaration.type_params[*ordinal];
            !declaration_absent(&p.declaration,binder)
                &&signature.params().iter().map(|p|p.shape()).chain(signature.return_shape())
                    .all(|shape|physically_absent(shape,binder,&p.declaration.type_params,reps,facts))
        }){continue;}
        out.push(p);
    }out
}

