//! Physical method binder projection. Logical Java declarations stay intact.
//! First admission is concrete static source methods only; virtual contracts
//! and opaque syntax retain every binder.
use crate::java_ir::*;
use crate::java_signature::{JavaCallableKey,JavaOwnerKey};
use crate::original_java_authority::OriginalDeclarationId;
use crate::signature::SignaturePlan;
#[path = "method_generic_erased_forwarding.rs"]
mod erased_forwarding;
#[path = "method_generic_header_forwarding.rs"]
mod header_forwarding;
pub(crate) use header_forwarding::HeaderMaterialization;

pub(super) fn native_supplier_role(ty:&JavaType,scope:&[String],facts:&crate::facts::FactSet)->bool {
    erased_forwarding::supplier_role(ty,scope,facts)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MethodGenericProjection {
    callable: JavaCallableKey,
    owner: OriginalDeclarationId,
    owner_snapshot: TypeDecl,
    method: OriginalDeclarationId,
    declaration: MethodDecl,
    retained: Vec<usize>,
    erased: Vec<usize>,
    header_origins: Vec<header_forwarding::HeaderForwarding>,
}
impl MethodGenericProjection {
    pub(crate) fn retained_ordinals(&self) -> &[usize] { &self.retained }
    pub(crate) fn erased_reference_ordinals(&self) -> &[usize] { &self.erased }
    /// A typed HEADER operation at this exact original materialization site.
    /// Returned shape is the owning materialization slot, not a payload loan.
    pub(crate) fn header_origin_for_cast(&self, owner:&TypeDecl, method:&MethodDecl, cast:&Expr,
        program:&Program, reps:&crate::representation::RepresentationPlan, facts:&crate::facts::FactSet,
        signatures:&SignaturePlan)->Option<HeaderMaterialization>{
        if !self.matches(owner,method){return None;}
        let mut origins=self.header_origins.iter().filter_map(|origin|
            origin.origin_for_cast(owner,method,cast,program,reps,facts,signatures));
        let shape=origins.next()?;origins.all(|other|other==shape).then_some(shape)
    }
    pub(crate) fn matches(&self, owner: &TypeDecl, method: &MethodDecl) -> bool {
        owner == &self.owner_snapshot
            && owner.source_names.as_ref().and_then(|n| n.original_declaration.as_ref()) == Some(&self.owner)
            && method.original_type_context.as_ref().and_then(|i|i.named_declaration_at(method.span,"method_declaration")) == Some(&self.method)
            && self.declaration == *method
            && owner.source_names.as_ref().is_some_and(|names|
                JavaCallableKey::source_method_for_owner(JavaOwnerKey::resolved_source(names.canonical.clone()),method)==self.callable)
    }
}

#[derive(Debug,Clone,PartialEq)]
pub(super) struct SourceObjectProducerReturn {
    owner:TypeDecl, method:MethodDecl, original:OriginalDeclarationId,
    interface:OriginalDeclarationId, sam:OriginalDeclarationId,
}
impl SourceObjectProducerReturn {
    pub(super) fn matches(&self,owner:&TypeDecl,method:&MethodDecl)->bool{
        owner==&self.owner&&method==&self.method
            &&method.original_type_context.as_ref().and_then(|index|index.named_declaration_at(method.span,"method_declaration"))==Some(&self.original)
    }
}

// This predicate is deliberately exhaustive. Unknown types and opaque or
// scope-creating bodies are not evidence of absence.
fn ty_absent(ty: &JavaType, binder: &str) -> bool {
    match ty {
        JavaType::Void | JavaType::Primitive(_) => true,
        JavaType::String => binder != "String",
        JavaType::Array(t) | JavaType::Nullable(t) => ty_absent(t, binder),
        JavaType::Named { name, args } => name != binder && !name.strip_prefix(binder).is_some_and(|tail|tail.starts_with('.')||tail.starts_with('$')) && args.iter().all(|t| ty_absent(t,binder)),
        JavaType::Intersection(ts) => ts.iter().all(|t| ty_absent(t,binder)),
        JavaType::Wildcard(None) => true,
        JavaType::Wildcard(Some(WildcardBound::Extends(t) | WildcardBound::Super(t))) => ty_absent(t,binder),
        JavaType::Unknown(_) => false,
    }
}
fn coercions_absent(cs: &[JavaCoercionEvidence], binder: &str) -> bool {
    cs.iter().all(|c|ty_absent(&c.actual,binder)&&ty_absent(&c.target,binder))
}
fn expr_absent(expr: &Expr, binder: &str) -> bool {
    let e=|x:&Expr|expr_absent(x,binder);
    match expr {
        Expr::Literal(_) | Expr::This | Expr::Super => true,
        Expr::Var(name, _) => name != binder,
        Expr::FieldAccess(receiver,_, _) | Expr::Unary{expr:receiver,..} => e(receiver),
        Expr::ArrayAccess(a,b) | Expr::Binary{left:a,right:b,..} => e(a)&&e(b),
        Expr::ArrayCreation{element_type,dimensions,initializer} => ty_absent(element_type,binder)
            && dimensions.iter().all(e)&&initializer.as_ref().is_none_or(|xs|xs.iter().all(e)),
        Expr::ArrayInitializer(xs) => xs.iter().all(e),
        Expr::Ternary{origin: _,condition,then_expr,else_expr} => e(condition)&&e(then_expr)&&e(else_expr),
        Expr::Switch{selector,cases} => e(selector)&&cases.iter().all(|c|labels_absent(&c.labels,binder)&&e(&c.value)),
        Expr::Call{receiver,type_args,args,resolved,..} => receiver.as_deref().is_none_or(e)
            && type_args.iter().all(|t|ty_absent(t,binder))&&args.iter().all(e)
            && resolved.as_ref().is_none_or(|c|c.declaring_type!=binder
                &&c.type_args.iter().all(|t|ty_absent(t,binder))&&ty_absent(&c.return_type,binder)
                &&c.arg_target_types.iter().all(|t|ty_absent(t,binder))&&coercions_absent(&c.arg_coercions,binder)),
        Expr::New{ty,qualifier,args,body:None,resolved,..} => ty_absent(ty,binder)
            &&qualifier.as_deref().is_none_or(e)&&args.iter().all(e)
            &&resolved.as_ref().is_none_or(|c|c.declaring_type!=binder&&ty_absent(&c.constructed_type,binder)
                &&c.params.iter().all(|p|ty_absent(&p.ty,binder))&&coercions_absent(&c.arg_coercions,binder)),
        Expr::Cast{ty,expr, .. } | Expr::InstanceOf{ty,expr,..} => ty_absent(ty,binder)&&e(expr),
        Expr::ClassLiteral(ty, _) => ty_absent(ty,binder),
        Expr::New{body:Some(_),..} | Expr::Lambda{..} | Expr::MethodReference{..}
        | Expr::Raw(_) | Expr::Unsupported{..} => false,
    }
}
fn labels_absent(labels:&[SwitchLabel],binder:&str)->bool {
    labels.iter().all(|label|match label{SwitchLabel::Expr(e)=>expr_absent(e,binder),SwitchLabel::Default=>true})
}
fn block_absent(block:&Block,binder:&str)->bool { block.statements.iter().all(|s|stmt_absent(s,binder)) }
fn stmt_absent(stmt:&Stmt,binder:&str)->bool {
    let e=|x:&Expr|expr_absent(x,binder);let b=|x:&Block|block_absent(x,binder);
    match stmt {
        Stmt::VarDecl{ty,initializer,..} => ty_absent(ty,binder)&&initializer.as_ref().is_none_or(e),
        Stmt::Assign{target,value}=>e(target)&&e(value),
        Stmt::Expr(x)|Stmt::Throw(x)=>e(x),
        Stmt::Return(value)=>value.as_ref().is_none_or(e),
        Stmt::If{condition,then_block,else_block}=>e(condition)&&b(then_block)&&else_block.as_ref().is_none_or(b),
        Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>e(condition)&&b(body),
        Stmt::For{init,condition,update,body,..}=>init.iter().all(|s|stmt_absent(s,binder))
            &&condition.as_ref().is_none_or(e)&&update.iter().all(e)&&b(body),
        Stmt::EnhancedFor{var_type,iterable,body,..}=>ty_absent(var_type,binder)&&e(iterable)&&b(body),
        Stmt::Switch{selector,cases}=>e(selector)&&cases.iter().all(|c|labels_absent(&c.labels,binder)
            &&c.statements.iter().all(|s|stmt_absent(s,binder))),
        Stmt::Try{resources,body,catches,finally_block}=>resources.iter().all(|s|stmt_absent(s,binder))&&b(body)
            &&catches.iter().all(|c|c.types.iter().all(|t|ty_absent(t,binder))&&b(&c.body))
            &&finally_block.as_ref().is_none_or(b),
        Stmt::Block(body)|Stmt::LabeledBlock{body,..}=>b(body),
        Stmt::Break(_)|Stmt::Continue(_)=>true,
        Stmt::LocalType(_)|Stmt::ConstructorInvocation{..}|Stmt::Unsupported(_)=>false,
    }
}
fn declaration_absent(method:&MethodDecl,binder:&str)->bool {
    ty_absent(&method.return_type,binder)&&method.params.iter().all(|p|ty_absent(&p.ty,binder))
        &&method.throws.iter().all(|t|ty_absent(t,binder))
        &&method.type_param_bounds.iter().flatten().all(|t|ty_absent(t,binder))
        &&method.body.as_ref().is_some_and(|body|block_absent(body,binder))
}

pub(crate) fn collect(program:&Program,support:&Program,signatures:&SignaturePlan,representations:&crate::representation::RepresentationPlan,facts:&crate::facts::FactSet)->Vec<MethodGenericProjection>{
    fn visit(ty:&TypeDecl,signatures:&SignaturePlan,representations:&crate::representation::RepresentationPlan,facts:&crate::facts::FactSet,current:&[(usize,&TypeDecl)],out:&mut Vec<MethodGenericProjection>){
        for member in &ty.members {
            if let Member::Type(nested)=member {visit(nested,signatures,representations,facts,current,out);continue;}
            let Member::Method(method)=member else{continue};
            if ty.kind!=TypeKind::Class||!ty.type_params.is_empty()||method.type_params.is_empty()
                ||!method.modifiers.contains(&Modifier::Static)||method.modifiers.iter().any(|m|
                    matches!(m,Modifier::Native|Modifier::Abstract|Modifier::InheritedContract)) {continue;}
            // The initial method-reference consumer selects a unique static
            // declaration, so overloaded families stay identity in this slice.
            if ty.members.iter().filter(|m|matches!(m,Member::Method(m)if m.name==method.name)).count()!=1{continue;}
            let Some(index)=method.original_type_context.as_ref()else{continue};
            if !index.valid_original_syntax(){continue;}
            let Some(names)=ty.source_names.as_ref()else{continue};
            // Only the current prepared source-alias lease admits this slice;
            // legacy raw representation plans stay conservative.
            if representations.current_parsed_source_owner_with_facts(&names.canonical,facts)!=Some(names.canonical.as_str()){continue;}
            let Some(owner)=names.original_declaration.as_ref()else{continue};
            let peers=current.iter().filter(|(_,peer)|peer.source_names.as_ref()
                .and_then(|n|n.original_declaration.as_ref())==Some(owner)).collect::<Vec<_>>();
            if peers.iter().any(|(_,peer)|*peer!=ty)
                || [0,1].iter().any(|role|peers.iter().filter(|(r,_)|r==role).count()>1){continue;}

            if owner.original_source_arc().as_ref()!=index.original_source_text(){continue;}
            let Some(origin)=index.named_declaration_at(method.span,"method_declaration")else{continue};
            let parsed=crate::parser::parse_java_source(index.original_source_text());
            if parsed.diagnostics.has_errors(){continue;}
            fn originals<'a>(ts:&'a [TypeDecl],owner:&OriginalDeclarationId,span:crate::diagnostics::Span,out:&mut Vec<&'a MethodDecl>){
                for ty in ts {
                    if ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())==Some(owner){
                        out.extend(ty.members.iter().filter_map(|m|match m{Member::Method(m)if m.span==span=>Some(m),_=>None}));
                    }
                    for member in &ty.members {if let Member::Type(nested)=member{originals(std::slice::from_ref(nested),owner,span,out);}}
                }
            }
            let mut raw=Vec::new();originals(&parsed.program.types,owner,method.span,&mut raw);
            let [raw]=raw.as_slice()else{continue};
            if raw.name!=method.name||raw.type_params.len()!=method.type_params.len()
                ||raw.params.len()!=method.params.len()||raw.modifiers!=method.modifiers
                ||raw.original_type_context.as_ref().and_then(|i|i.named_declaration_at(raw.span,"method_declaration"))!=Some(origin){continue;}
            let Some(signature)=signatures.method_signature(ty,method)else{continue};
            let absent=|ordinal:usize|{
                let raw_name=&raw.type_params[ordinal];let name=&method.type_params[ordinal];
                // Initial slice drops unbounded binders only. All bound dependencies
                // and every original/current body are still scanned for absence.
                raw.type_param_bounds.get(ordinal).is_none_or(Option::is_none)
                    &&method.type_param_bounds.get(ordinal).is_none_or(Option::is_none)
                    &&declaration_absent(raw,raw_name)&&declaration_absent(method,name)
                    &&signature.params().iter().all(|p|ty_absent(&p.shape().java_ty,name)
                        &&p.shape().nominal_java_ty.as_ref().is_none_or(|t|ty_absent(t,name)))
                    &&signature.locals().iter().all(|p|ty_absent(&p.shape().java_ty,name)
                        &&p.shape().nominal_java_ty.as_ref().is_none_or(|t|ty_absent(t,name)))
                    &&signature.return_shape().is_none_or(|p|ty_absent(&p.java_ty,name)
                        &&p.nominal_java_ty.as_ref().is_none_or(|t|ty_absent(t,name)))
            };
            let retained=(0..method.type_params.len()).filter(|i|!absent(*i)).collect::<Vec<_>>();
            if retained.len()==method.type_params.len(){continue;}
            out.push(MethodGenericProjection{callable:JavaCallableKey::source_method_for_owner(JavaOwnerKey::resolved_source(names.canonical.clone()),method),owner:owner.clone(),owner_snapshot:ty.clone(),method:origin.clone(),declaration:method.clone(),retained,erased:Vec::new(),header_origins:Vec::new()});
        }
    }
    fn owners<'a>(ty:&'a TypeDecl,role:usize,out:&mut Vec<(usize,&'a TypeDecl)>){
        out.push((role,ty));for m in &ty.members{if let Member::Type(n)=m{owners(n,role,out);}}
    }
    let mut current=Vec::new();for ty in &program.types{owners(ty,0,&mut current);}for ty in &support.types{owners(ty,1,&mut current);}
    let mut out=Vec::new();for ty in program.types.iter().chain(&support.types){visit(ty,signatures,representations,facts,&current,&mut out);}
    for mut fresh in erased_forwarding::collect(program,support,signatures,representations,facts) {
        let Some(signature)=signatures.method_signature(&fresh.owner_snapshot,&fresh.declaration)else{continue};
        fresh.erased.retain(|ordinal|{
            let binder=&fresh.declaration.type_params[*ordinal];
            signature.params().iter().map(|p|p.shape()).chain(signature.locals().iter().map(|p|p.shape())).chain(signature.return_shape())
                .all(|shape|erased_forwarding::physically_absent(shape,binder,&fresh.declaration.type_params,representations,facts))
        });
        if fresh.erased.is_empty(){continue;}
        fresh.header_origins.retain(|origin|fresh.erased.contains(&origin.ordinal()));
        fresh.retained=(0..fresh.declaration.type_params.len()).filter(|i|!fresh.erased.contains(i)).collect();
        if let Some(old)=out.iter_mut().find(|old|old.callable==fresh.callable&&old.owner==fresh.owner
            &&old.owner_snapshot==fresh.owner_snapshot&&old.declaration==fresh.declaration){
            old.retained.retain(|i|fresh.retained.contains(i));old.erased=fresh.erased;old.header_origins=fresh.header_origins;
        }else{out.push(fresh);}
    }
    // A duplicate callable/declaration is ambiguity, not a first-wins proof.
    let snapshot=out;let mut out=Vec::new();
    for p in &snapshot {
        let same=snapshot.iter().filter(|q|p.callable==q.callable&&p.owner==q.owner).collect::<Vec<_>>();
        if same.iter().all(|q|*q==p)&&!out.contains(p){out.push(p.clone());}
    }
    out
}


/// Publish value-role erasure from exact current declarations before callable
/// ABI finalization. Logical declarations and ordinal identities are retained.
pub(super) fn publish_erased_slots(program:&Program,support:&Program,reps:&crate::representation::RepresentationPlan,
    facts:&crate::facts::FactSet,constraints:&crate::signature::SignatureConstraintState,plan:&mut SignaturePlan){
    fn install(owner:&TypeDecl,method:&MethodDecl,shape:crate::signature::MethodSignaturePlan,plan:&mut SignaturePlan){
        let key=crate::signature::MethodKey::source_method(owner,method);
        let java=JavaCallableKey::source_method_for_type(owner,method);
        if !plan.methods.contains_key(&key)||plan.methods_by_java_key.get(&java).is_none(){return;}
        plan.methods.insert(key,shape.clone());
        if let Some(rows)=plan.methods_by_java_key.by_owner.get_mut(java.owner()) {rows.insert(java,shape);}
    }
    fn visit(ty:&TypeDecl,unit:&Program,reps:&crate::representation::RepresentationPlan,facts:&crate::facts::FactSet,plan:&mut SignaturePlan){
        if let Some(proof)=reps.source_producer_declaration(ty,unit,facts){
            let method=proof.method();
            if proof.matches_method(method)&&let Some(mut signature)=plan.method_signature(ty,method).cloned(){
                let binder=&ty.type_params[proof.result_ordinal()];
                if let Some(before)=signature.return_shape.as_ref()
                    &&let Some(shape)=erased_forwarding::project_slot(before,binder,&ty.type_params,reps,facts){
                    signature.return_shape=Some(shape.clone());install(ty,method,signature,plan);
                    plan.interface_return_shapes.insert(crate::signature::MethodKey::source_method(ty,method),Some(shape));
                }
            }
        }
        for member in &ty.members{if let Member::Type(child)=member{visit(child,unit,reps,facts,plan)}}
    }
    for unit in [program,support]{for ty in &unit.types{visit(ty,unit,reps,facts,plan)}}
    // A concrete implementation declared as original native Object has the
    // same erased return ABI as its selected producer SAM. This requests a
    // canonical return boundary; it never invents a factory for opaque values.
    fn object_implementations(ty:&TypeDecl,unit:&Program,reps:&crate::representation::RepresentationPlan,facts:&crate::facts::FactSet,constraints:&crate::signature::SignatureConstraintState,plan:&mut SignaturePlan){
        if ty.kind==TypeKind::Class&&reps.current_source_owner_in_program(&ty.name,facts,unit).is_some(){
            for ancestor in crate::representation_lowering::interface_ancestor_instantiations(unit,ty){
                let interface=ancestor.interface;
                let Some(proof)=reps.source_producer_declaration(interface,unit,facts)else{continue};
                let mut contract=proof.method().clone();
                let(result,params)=crate::representation_lowering::interface_method_types_in_target(unit,ty,interface,&contract);
                contract.return_type=result;for(p,ty)in contract.params.iter_mut().zip(params){p.ty=ty;}
                let Some((owner,method))=crate::representation_lowering::selected_interface_implementation(ty,&contract,unit)else{continue};
                if !reps.matches_current_source_identity(owner,facts)||method.type_params.len()!=0
                    ||method.body.is_none()||method.modifiers.iter().any(|m|matches!(m,Modifier::Static|Modifier::Abstract|Modifier::Native)){continue;}
                let node=crate::signature::SignatureDependencyNode::MethodReturn{method:crate::signature::MethodKey::source_method(owner,method)};
                if !constraints.verified_erased_positions.contains(&(node,Vec::new())){continue;}
                let Some(mut signature)=plan.method_signature(owner,method).cloned()else{continue};
                let Some(before)=signature.return_shape.as_ref()else{continue};
                let effective=crate::effective_facts::EffectiveFacts::new(facts);
                let native=|ty:&JavaType|effective.native_erased_object_carrier(ty)
                    &&matches!(crate::types::without_nullable(ty),JavaType::Named{name,args}if args.is_empty()&&matches!(name.as_str(),"Object"|"java.lang.Object"));
                if !native(&method.return_type)||!native(&contract.return_type)||!native(before.nominal_java_type())
                    ||["Object","java.lang.Object"].iter().any(|name|crate::native_jdk_string::replacement_backend_selected(name,&effective)){continue;}
                let Some(index)=method.original_type_context.as_ref()else{continue};
                let Some(original)=index.named_declaration_at(method.span,"method_declaration")else{continue};
                let mut shape=before.clone();let object=JavaType::Named{name:"java.lang.Object".into(),args:vec![]};
                shape.java_ty=if before.optional_element_type().is_some(){crate::types::nullable_java_type(object)}else{object};
                shape.ownership=crate::slot_shape::OwnershipShape::Owned;shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
                shape.dispatch=crate::slot_shape::DispatchShape::Concrete;shape.view=crate::slot_shape::ViewShape::Native;
                shape.erased_reference_storage.require_canonical_at(&[]);shape.retain_nominal_java_type(&method.return_type);
                signature.return_shape=Some(shape);install(owner,method,signature,plan);
                let receipt=SourceObjectProducerReturn{owner:owner.clone(),method:method.clone(),original:original.clone(),interface:proof.original_owner().clone(),sam:proof.original_sam().clone()};
                if !plan.source_object_producer_returns.contains(&receipt){plan.source_object_producer_returns.push(receipt);}
            }
        }
        for member in &ty.members{if let Member::Type(child)=member{object_implementations(child,unit,reps,facts,constraints,plan)}}
    }
    for unit in [program,support]{for ty in &unit.types{object_implementations(ty,unit,reps,facts,constraints,plan)}}
    let projections=erased_forwarding::collect(program,support,plan,reps,facts);
    for proof in projections{
        let owner=&proof.owner_snapshot;let method=&proof.declaration;
        let Some(mut signature)=plan.method_signature(owner,method).cloned()else{continue};
        for ordinal in &proof.erased{
            let binder=&method.type_params[*ordinal];
            for param in &mut signature.params{if let Some(shape)=erased_forwarding::project_slot(&param.shape,binder,&method.type_params,reps,facts){param.shape=shape;}}
            for local in &mut signature.locals{if let Some(shape)=erased_forwarding::project_slot(&local.shape,binder,&method.type_params,reps,facts){local.shape=shape;}}
            if let Some(before)=signature.return_shape.as_ref()
                &&let Some(shape)=erased_forwarding::project_slot(before,binder,&method.type_params,reps,facts){signature.return_shape=Some(shape);}
        }
        install(owner,method,signature,plan);
    }
}

#[cfg(test)]
mod contracts {
    use super::*;
    fn method(source:&str,name:&str)->MethodDecl {
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let mut found=parsed.program.types[0].members.iter().filter_map(|m|match m {
            Member::Method(m)if m.name==name=>Some(m.clone()),_=>None});
        let value=found.next().expect("actual original method");assert!(found.next().is_none());value
    }
    fn planned(source:&str)->(Program,SignaturePlan,crate::representation::RepresentationPlan,crate::facts::FactSet) {
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let census=crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program,source)]).expect("complete original declarations");
        crate::prepare_program_after_parse(&mut parsed.program,source);
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).expect("prepared source census");
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
        let external=crate::effective_external_facts_with_stdlib(&crate::facts::FactSet::default(),None);
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program,parsed.diagnostics,&symbols,&external);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let mut semantic=crate::semantic_analysis::analyze_program_with_config(&resolved.program,&resolved.facts,&external,
            crate::semantic_analysis_config_from_facts(&external));
        semantic.facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,&semantic.usage,&resolved.facts);
        let receipt=symbols.current_prepared_source_aliases(&resolved.program).expect("current prepared binder catalogue");
        let reps=crate::representation::plan_representations_with_prepared_source_aliases(&resolved.program,&semantic.facts,Some(&receipt));
        let signatures=crate::signature::solve_signatures_with_facts(&resolved.program,&reps,&semantic.usage,&semantic.facts);
        (resolved.program,signatures,reps,semantic.facts)
    }
    #[test]
    fn original_ordinal_absence_keeps_body_bounds_and_opaque_scope_uses() {
        let partial=method("class Projection {static <Unused,Used> Used keep(Used value){return value;}}","keep");
        assert!(declaration_absent(&partial,&partial.type_params[0]));
        assert!(!declaration_absent(&partial,&partial.type_params[1]));
        for source in [
            "class Projection {static <T> Object keep(Object x){T y=(T)x;return y;}}",
            "class Projection {static <T,U extends T> Object keep(Object x){return x;}}",
            "class Projection {static <T> Object keep(){java.util.List<T> list=null;return list;}}",
            "class Projection {static <T> Object keep(Object x){return Projection.<T>keep(x);}}",
            "class Projection {static <T> Runnable keep(){return () -> {Object x=null;};}}",
            "class Projection {static <T> Object keep(Object x){class Local {T value;}return x;}}",
        ] {
            let value=method(source,"keep");assert!(!declaration_absent(&value,&value.type_params[0]),"{source}");
        }
        let mut opaque=partial.clone();opaque.body.as_mut().unwrap().statements.push(Stmt::Expr(Expr::Raw("opaque".into())));
        assert!(!declaration_absent(&opaque,&opaque.type_params[0]));
        opaque.body.as_mut().unwrap().statements=vec![Stmt::Unsupported("opaque".into())];
        assert!(!declaration_absent(&opaque,&opaque.type_params[0]));
        let shadow=method("class Projection {static <String> java.lang.String keep(java.lang.String x){return x;}}","keep");
        assert!(declaration_absent(&shadow,"String"));
        assert!(!ty_absent(&JavaType::String,"String"));
        let source="class OrdinalProjection {static <Unused,Used> Used keep(Used value){return value;} static <T,U extends T> Object dependent(Object x){return x;}}";
        let (program,signatures,reps,facts)=planned(source);let owner=&program.types[0];
        let keep=owner.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="keep"=>Some(m),_=>None}).unwrap();
        assert_eq!(signatures.method_generic_retained_ordinals(owner,keep),Some(&[1][..]));
        let mut generic_owner=owner.clone();generic_owner.type_params.push("Outer".into());
        assert!(signatures.method_generic_retained_ordinals(&generic_owner,keep).is_none(),"stale owner binder frame declines");
        let mut overloaded=owner.clone();overloaded.members.push(Member::Method(keep.clone()));
        assert!(signatures.method_generic_retained_ordinals(&overloaded,keep).is_none(),"stale overload family declines");

        let dependent=owner.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="dependent"=>Some(m),_=>None}).unwrap();
        assert!(signatures.method_generic_retained_ordinals(owner,dependent).is_none(),"bound dependencies retain whole family");
        let mut stale=keep.clone();stale.body.as_mut().unwrap().statements.push(Stmt::Expr(Expr::Raw("opaque".into())));
        assert!(signatures.method_generic_retained_ordinals(owner,&stale).is_none(),"exact current snapshot required");
        let raw=crate::representation::plan_representations(&program,&facts);
        assert!(collect(&program,&program,&signatures,&raw,&facts).is_empty(),"raw plan has no prepared source lease");
        let mut duplicate=program.clone();duplicate.types.push(owner.clone());
        assert!(collect(&duplicate,&program,&signatures,&reps,&facts).is_empty(),"duplicate declaration census must decline");
    }

    fn source_method<'a>(rust:&'a str,owner:&str,name:&str)->&'a str {
        let mut rest=rust;
        while let Some(at)=rest.find("impl") {
            rest=&rest[at+4..];let Some(open)=rest.find('{')else{break};
            if rest[..open].split(|c:char|!c.is_alphanumeric()&&c!='_').any(|s|s==owner) {
                let mut depth=1;let mut end=open+1;
                for (n,c)in rest[open+1..].char_indices(){match c{'{'=>depth+=1,'}'=>depth-=1,_=>{}}if depth==0{end=open+1+n;break;}}
                let body=&rest[open+1..end];
                if let Some(at)=body.find(&format!("fn {name}")){
                    let method=&body[at..];let Some(open)=method.find('{')else{panic!("source method body")};
                    let mut depth=1;
                    for (n,c) in method[open+1..].char_indices(){match c{'{'=>depth+=1,'}'=>depth-=1,_=>{}}
                        if depth==0{return &method[..open+1+n+1];}
                    }
                    panic!("source method closing brace");
                }
            }
            rest=&rest[open+1..];
        }
        panic!("missing actual source owner {owner}::{name}")
    }
    #[test]
    fn static_source_pipeline_projects_definitions_calls_and_refs_together() {
        let source=r#"class BinderProjection {
            static <String> java.lang.String nativeGeneric(java.lang.String value){return value;}
            static <Unused,Used> Used keep(Used value){return value;}
            static java.util.function.Function<java.lang.String,java.lang.String> reference(){return BinderProjection::nativeGeneric;}
            static java.util.function.Function<java.lang.String,java.lang.String> partialReference(){return BinderProjection::keep;}
            static <Unused> int getValue(java.lang.String value){return 1;}
            static java.util.function.ToIntFunction<java.lang.String> accessorNamedReference(){return BinderProjection::getValue;}
            static java.lang.String run(){return BinderProjection.<Integer,java.lang.String>keep(nativeGeneric("ok"));}
        }"#;
        let (program,signatures,reps,facts)=planned(source);
        let owner=&program.types[0];
        let keep_decl=owner.members.iter().find_map(|member|match member {
            Member::Method(method)if method.name=="keep"=>Some(method),_=>None,
        }).expect("actual selected static declaration");
        assert_eq!(signatures.method_generic_retained_ordinals(owner,keep_decl),Some(&[1][..]),
            "partial reference/direct call share a positive prepared-source receipt");
        let partial_decl=owner.members.iter().find_map(|member|match member {
            Member::Method(method)if method.name=="partialReference"=>Some(method),_=>None,
        }).expect("actual partial reference method");
        assert!(matches!(partial_decl.body.as_ref().unwrap().statements.as_slice(),
            [Stmt::Return(Some(Expr::MethodReference{method,..}))] if method=="keep"),
            "parser/resolver must retain a real method reference, not an opaque fallback");
        let expected_witness=crate::emit::emit_type(
            &crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                &JavaType::Named{name:"java.lang.String".into(),args:Vec::new()},&facts,&reps));
        let output=crate::translate_source(source);
        assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
        let native=source_method(&output.rust,"BinderProjection","native_generic");
        let header=native.split('{').next().unwrap();
        let generic_header=header.split('(').next().unwrap();
        assert!(!generic_header.contains("String")&&!generic_header.contains("__JavaTypeParam_"),
            "unused logical binder must have no physical witness (lifetimes are independent): {header}");
        let keep=source_method(&output.rust,"BinderProjection","keep");let header=keep.split('(').next().unwrap();
        assert!(header.contains("Used")&&!header.contains("Unused"),"original ordinal1 remains: {header}");
        let run=source_method(&output.rust,"BinderProjection","run");
        assert!(!run.contains("keep::<i32,"),"removed ordinal0 must not remain in explicit witness vector: {run}");
        assert!(run.contains(&format!("keep::<{expected_witness}>")),
            "exactly original ordinal1's String witness must remain, not ordinal0's Integer: {run}");
        let reference=source_method(&output.rust,"BinderProjection","reference");
        assert!(reference.contains("native_generic"),"actual reference still calls selected source member: {reference}");
        let partial_reference=source_method(&output.rust,"BinderProjection","partial_reference");
        assert!(partial_reference.contains("BinderProjection::keep"),"retained ordinal1 reference uses selected static declaration: {partial_reference}");
        let accessor=source_method(&output.rust,"BinderProjection","accessor_named_reference");
        assert!(accessor.contains("BinderProjection::get_value"),"proved static accessor-named reference stays associated: {accessor}");

        let instance=crate::translate_source("class VirtualProjection {<Unused> int retain(){return 1;}}");
        assert!(!instance.diagnostics.has_errors());
        assert!(source_method(&instance.rust,"VirtualProjection","retain").split('(').next().unwrap().contains("Unused"),"instance contract stays identity");
    }
}

#[cfg(test)]
#[path="method_generic_erased_forwarding_tests.rs"]
mod erased_forwarding_contracts;
