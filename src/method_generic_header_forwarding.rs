//! Exact body/materialization evidence for forwarding an original producer object.
//! A producer's SAM result and the producer object itself are distinct origins.
use super::*;
use crate::binding_id::BindingId;
use crate::{facts::FactSet, representation::RepresentationPlan, signature::{MethodKey, MethodSignaturePlan},
    slot_shape::{RustSlotShape,OwnershipShape,BorrowTarget}};

#[derive(Debug,Clone,PartialEq)]
enum Endpoint {
    Field{owner:TypeDecl,field:FieldDecl,shape:RustSlotShape},
    Parameter{index:usize,shape:RustSlotShape},
    Local{binding:BindingId,shape:RustSlotShape},
    Call{owner:TypeDecl,method:MethodDecl,signature:MethodSignaturePlan,call:ResolvedCall,shape:RustSlotShape},
}
#[derive(Debug,Clone,PartialEq)]
struct Header {
    shape:RustSlotShape,
    invocation:crate::source_callbacks::SourceProducerOriginalReferenceInvocation,
    endpoints:Vec<Endpoint>,
}
#[derive(Debug,Clone,PartialEq)]
enum MaterializationOrigin {OwningHeader(Header),BorrowedProducerHeader(Header),Canonical(RustSlotShape),Null}
#[derive(Debug,Clone,PartialEq)]
struct Materialization {cast:Expr,origin:MaterializationOrigin}
/// A complete physical producer at a certified cast-to-unbounded-method-binder.
#[derive(Debug,Clone,PartialEq)]
pub(crate) enum HeaderMaterialization {OwningHeader(RustSlotShape),BorrowedProducer(RustSlotShape),Canonical(RustSlotShape),Null}
#[derive(Debug,Clone,PartialEq)]
pub(super) struct HeaderForwarding {ordinal:usize,sites:Vec<Materialization>}
impl HeaderForwarding {
    pub(super) fn ordinal(&self)->usize{self.ordinal}
    pub(super) fn origin_for_cast(&self,owner:&TypeDecl,method:&MethodDecl,cast:&Expr,
        program:&Program,reps:&RepresentationPlan,facts:&FactSet,signatures:&SignaturePlan)->Option<HeaderMaterialization>{
        let fresh=analyze(owner,method,self.ordinal,program,reps,facts,signatures).proof?;
        if &fresh!=self{return None;}
        let kind=|site:&Materialization|match &site.origin{
            MaterializationOrigin::OwningHeader(header)=>HeaderMaterialization::OwningHeader(header.shape.clone()),
            MaterializationOrigin::BorrowedProducerHeader(header)=>HeaderMaterialization::BorrowedProducer(header.shape.clone()),
            MaterializationOrigin::Canonical(shape)=>HeaderMaterialization::Canonical(shape.clone()),
            MaterializationOrigin::Null=>HeaderMaterialization::Null,
        };
        let mut found=self.sites.iter().filter(|site|&site.cast==cast);
        let selected=kind(found.next()?);
        // Every identical occurrence has been independently replayed above.
        // A common operation is valid only when all full physical slots agree.
        found.all(|other|kind(other)==selected).then_some(selected)
    }
}
pub(super) struct Analysis {pub(super) saw_header:bool,pub(super) proof:Option<HeaderForwarding>}
#[derive(Clone,PartialEq)]
enum Value {Unknown,Null,Canonical(RustSlotShape),Header(Header)}
#[derive(Clone)]
struct Binding {name:String,ty:JavaType,value:Value,slot:Option<RustSlotShape>}
struct Check<'a>{owner:&'a TypeDecl,method:&'a MethodDecl,binder:&'a str,
    program:&'a Program,reps:&'a RepresentationPlan,facts:&'a FactSet,signatures:&'a SignaturePlan,
    env:Vec<Binding>,sites:Vec<Materialization>,valid:bool,saw_header:bool}
fn bare(ty:&JavaType,binder:&str)->bool{
    matches!(crate::types::without_nullable(ty),JavaType::Named{name,args}if name==binder&&args.is_empty())
}
fn owner<'a>(program:&'a Program,name:&str,reps:&RepresentationPlan,facts:&FactSet)->Option<&'a TypeDecl>{
    let canonical=reps.current_source_owner_in_program(name,facts,program)?;
    fn all<'a>(types:&'a [TypeDecl],name:&str,out:&mut Vec<&'a TypeDecl>){for ty in types{
        if ty.name==name{out.push(ty);}for member in &ty.members{if let Member::Type(child)=member{all(std::slice::from_ref(child),name,out);}}
    }}
    let mut found=Vec::new();all(&program.types,canonical,&mut found);
    (found.len()==1).then(||found[0])
}
fn borrowed_header_geometry_matches(a:&RustSlotShape,b:&RustSlotShape)->bool{
    let mut b=b.clone();b.java_ty=a.java_ty.clone();b.nominal_java_ty=a.nominal_java_ty.clone();
    a==&b
}
impl Check<'_>{
    fn canonical(&self,shape:&RustSlotShape)->Option<RustSlotShape>{
        if crate::erased_reference_storage::canonical_header_slot(shape,self.facts){return Some(shape.clone());}
        erased_forwarding::project_slot(shape,self.binder,&self.method.type_params,self.reps,self.facts)
            .filter(|shape|crate::erased_reference_storage::canonical_header_slot(shape,self.facts))
    }
    fn result(&self)->Option<RustSlotShape>{
        self.canonical(self.signatures.method_signature(self.owner,self.method)?.return_shape()?)
    }
    fn header(&self,mut shape:RustSlotShape,endpoint:Endpoint)->Option<Header>{
        if matches!(crate::types::without_nullable(shape.nominal_java_type()),JavaType::Named{name,..}if self.method.type_params.contains(name)){return None;}
        if !matches!(shape.ownership,OwnershipShape::Owned) && shape.borrow_target!=BorrowTarget::Carrier {
            // A reference to the exact required owning-producer vtable can
            // retain its original owner. It grants no Box copy, concrete
            // payload recovery or allocation-domain upgrade. Keep the actual
            // final borrowed slot and its entire invocation receipt.
            let invocation=crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
                &shape,self.program,self.facts,self.reps,self.signatures)?;
            if !invocation.borrowed_vtable {return None;}
            return Some(Header{shape,invocation,endpoints:vec![endpoint]});
        }
        // Existing owned/carrier-loan copying still uses its separate recipe.
        // Do not convert an arbitrary payload loan into an owning header.
        shape=self.reps.current_source_slot_view(&shape,self.facts).unwrap_or(shape);
        shape.ownership=OwnershipShape::Owned;shape.borrow_target=BorrowTarget::Carrier;
        let invocation=crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
            &shape,self.program,self.facts,self.reps,self.signatures)?;
        if invocation.borrowed_vtable {return None;}
        Some(Header{shape,invocation,endpoints:vec![endpoint]})
    }
    fn selected_call(&self,call:&ResolvedCall)->Option<(&TypeDecl,&MethodDecl,MethodSignaturePlan)>{
        if !call.invocation_is_consistent(){return None;}
        let owner=owner(self.program,&call.declaring_type,self.reps,self.facts)?;
        let mut methods=owner.members.iter().filter_map(|member|match member{
            Member::Method(method)if MethodKey::source_method(owner,method).rust_name==call.rust_name=>Some(method),_=>None});
        let method=methods.next()?;if methods.next().is_some(){return None;}
        let replaced=|p|matches!(p,crate::facts::FactProvenance::UserOverride|crate::facts::FactProvenance::ExternalLibraryPack);
        if self.facts.facade_abi_for_external_call(&call.declaring_type,&method.name,method.params.len(),&call.arg_target_types).is_some_and(|f|replaced(f.provenance))
            ||self.facts.external_rust_result_for_receiver(Some(&call.declaring_type),&method.name,Some(method.params.len())).is_some_and(|f|replaced(f.provenance))
            ||self.facts.external_rust_return_type_for_receiver(Some(&call.declaring_type),&method.name,Some(method.params.len())).is_some_and(|f|replaced(f.provenance))
            ||self.facts.external_crate_api_mapping_for_receiver(&call.declaring_type,&method.name,Some(method.params.len())).is_some_and(|f|replaced(f.provenance)){return None;}
        Some((owner,method,self.signatures.method_signature(owner,method)?.clone()))
    }
    fn receiver_owner(&self,expr:&Expr)->Option<&TypeDecl>{
        match expr{
            Expr::This=>Some(self.owner),
            Expr::Var(name, _)=>{
                if let Some(binding)=self.env.iter().rev().find(|binding|&binding.name==name){
                    let JavaType::Named{name,..}=crate::types::without_nullable(&binding.ty)else{return None;};
                    if self.method.type_params.contains(name){return None;}
                    return owner(self.program,name,self.reps,self.facts);
                }
                if self.method.type_params.contains(name){return None;}
                owner(self.program,name,self.reps,self.facts)
            },
            Expr::Call{resolved:Some(call),..}=>{
                self.selected_call(call)?;
                let JavaType::Named{name,..}=crate::types::without_nullable(&call.return_type)else{return None;};
                if self.method.type_params.contains(name){return None;}
                owner(self.program,name,self.reps,self.facts)
            },
            _=>None,
        }
    }
    fn field(&self,declaring:&TypeDecl,name:&str)->Option<Header>{
        // Direct exact declaration only. Inherited hiding needs an independently
        // selected declaring owner rather than an erased-name ancestor guess.
        let mut fields=declaring.members.iter().filter_map(|member|match member{
            Member::Field(field)if field.name==name||crate::parser::to_snake_case(&field.name)==name=>Some(field),_=>None});
        let field=fields.next()?;if fields.next().is_some()||field.original_type_use.is_none(){return None;}
        let shape=self.signatures.exact_source_field_shape(&declaring.name,&field.name)?;
        self.header(shape.clone(),Endpoint::Field{owner:declaring.clone(),field:field.clone(),shape})
    }
    fn join(&self,a:Value,b:Value)->Value{match(a,b){
        (Value::Canonical(a),Value::Canonical(b))if a==b=>Value::Canonical(a),
        (Value::Null,Value::Null)=>Value::Null,
        (Value::Null,Value::Canonical(mut shape))|(Value::Canonical(mut shape),Value::Null)=>{
            shape.java_ty=crate::types::nullable_java_type(crate::types::without_nullable(&shape.java_ty).clone());Value::Canonical(shape)
        },
        (Value::Header(mut a),Value::Header(b))if a.invocation.original.producer.header.owned_rust_type==b.invocation.original.producer.header.owned_rust_type
            &&a.invocation.original.producer.declaration==b.invocation.original.producer.declaration&&a.shape.native_allocation==b.shape.native_allocation
            &&a.shape.nested_native_allocations==b.shape.nested_native_allocations
            &&a.invocation.borrowed_vtable==b.invocation.borrowed_vtable
            &&(!a.invocation.borrowed_vtable || borrowed_header_geometry_matches(&a.shape,&b.shape))=>{
                if b.shape.optional_element_type().is_some(){a.shape.java_ty=crate::types::nullable_java_type(crate::types::without_nullable(&a.shape.java_ty).clone());}
                a.endpoints.extend(b.endpoints);Value::Header(a)
            },
        (Value::Header(mut a),Value::Null)|(Value::Null,Value::Header(mut a))=>{
            a.shape.java_ty=crate::types::nullable_java_type(crate::types::without_nullable(&a.shape.java_ty).clone());Value::Header(a)
        },
        _=>Value::Unknown,
    }}
    fn expr(&mut self,expr:&Expr)->Value{
        match expr{
            Expr::Literal(Literal::Null)=>Value::Null,
            Expr::Var(name, _)=>self.env.iter().rev().find(|binding|&binding.name==name).map(|binding|binding.value.clone())
                .or_else(||self.field(self.owner,name).map(Value::Header)).unwrap_or(Value::Unknown),
            Expr::FieldAccess(receiver,name, _)=>{
                let header=self.receiver_owner(receiver).and_then(|owner|self.field(owner,name));
                self.expr(receiver);header.map(Value::Header).unwrap_or(Value::Unknown)
            },
            Expr::Cast{ty,expr:inner, .. }=>{
                let value=self.expr(inner);
                if bare(ty,self.binder){
                    let origin=match &value{
                        Value::Header(header)=>{self.saw_header=true;Some(if header.invocation.borrowed_vtable {
                            MaterializationOrigin::BorrowedProducerHeader(header.clone())
                        } else { MaterializationOrigin::OwningHeader(header.clone()) })},
                        Value::Canonical(shape)=>Some(MaterializationOrigin::Canonical(shape.clone())),
                        Value::Null=>Some(MaterializationOrigin::Null),
                        _=>{self.valid=false;None},
                    };
                    if let Some(origin)=origin{self.sites.push(Materialization{cast:expr.clone(),origin});}
                    match value{
                        Value::Header(header)=>{let Some(mut shape)=self.result()else{self.valid=false;return Value::Unknown;};
                            if header.shape.optional_element_type().is_some(){shape.java_ty=crate::types::nullable_java_type(crate::types::without_nullable(&shape.java_ty).clone());}
                            Value::Canonical(shape)
                        },value=>value,
                    }
                }else{
                    // A different concrete cast retains its own body check. It
                    // cannot be treated as a producer-header view by spelling.
                    match value{
                        Value::Header(header)=>{
                            let candidate=crate::shape_projection::storage_shape_for_java_type(self.reps,ty.clone());
                            let candidate=self.reps.current_source_slot_view(&candidate,self.facts).unwrap_or(candidate);
                            crate::source_callbacks::source_producer_original_reference_recipe_for_slot(&candidate,self.program,self.facts,self.reps,self.signatures)
                                .filter(|candidate|candidate.producer.declaration==header.invocation.original.producer.declaration&&candidate.producer.header.owned_rust_type==header.invocation.original.producer.header.owned_rust_type)
                                .map(|_|Value::Header(header)).unwrap_or(Value::Unknown)
                        },_=>Value::Unknown,
                    }
                }
            },
            Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{
                self.expr(condition);let env=self.env.clone();let a=self.expr(then_expr);let after_a=self.env.clone();
                self.env=env;let b=self.expr(else_expr);let after_b=self.env.clone();self.merge_env(after_a,after_b);self.join(a,b)
            },
            Expr::Binary{op:BinaryOp::Assign,left,right}=>{
                let value=self.expr(right);self.assign(left,value.clone());value
            },
            Expr::Call{receiver,args,resolved,..}=>{
                if let Some(receiver)=receiver{self.expr(receiver);}for arg in args{self.expr(arg);}
                let Some(call)=resolved else{return Value::Unknown;};
                if let Some((owner,method,signature))=self.selected_call(call){
                    if let Some(shape)=signature.return_shape().cloned(){
                        if let Some(header)=self.header(shape.clone(),Endpoint::Call{owner:owner.clone(),method:method.clone(),signature:signature.clone(),call:call.clone(),shape:shape.clone()}){return Value::Header(header);}
                        if crate::erased_reference_storage::canonical_header_slot(&shape,self.facts){return Value::Canonical(shape);}
                    }
                }
                Value::Unknown
            },
            Expr::Lambda{..}|Expr::MethodReference{..}=>Value::Unknown,
            Expr::Binary{left,right,..}|Expr::ArrayAccess(left,right)=>{self.expr(left);self.expr(right);Value::Unknown},
            Expr::Unary{expr,..}|Expr::InstanceOf{expr,..}=>{self.expr(expr);Value::Unknown},
            Expr::New{args,qualifier,body,..}=>{if let Some(value)=qualifier{self.expr(value);}for value in args{self.expr(value);}if body.is_some(){self.valid=false;}Value::Unknown},
            Expr::ArrayInitializer(values)=>{for value in values{self.expr(value);}Value::Unknown},
            Expr::ArrayCreation{dimensions,initializer,..}=>{for value in dimensions{self.expr(value);}if let Some(values)=initializer{for value in values{self.expr(value);}}Value::Unknown},
            Expr::Switch{selector,cases}=>{self.expr(selector);self.valid=false;for case in cases{self.expr(&case.value);}Value::Unknown},
            Expr::Raw(_)|Expr::Unsupported{..}=>{self.valid=false;Value::Unknown},
            _=>Value::Unknown,
        }
    }
    fn assign(&mut self,target:&Expr,value:Value){
        if let Expr::Var(name, _)=target{
            if let Some(binding)=self.env.iter_mut().rev().find(|binding|&binding.name==name){
                if bare(&binding.ty,self.binder)&&!matches!(value,Value::Canonical(_)|Value::Null){self.valid=false;}
                binding.value=match(value,binding.slot.as_ref()){
                    (Value::Canonical(_),Some(shape))if bare(&binding.ty,self.binder)=>Value::Canonical(shape.clone()),
                    (value,_)=>value,
                };return;
            }
        }
        self.expr(target);
    }
    fn merge_env(&mut self,a:Vec<Binding>,b:Vec<Binding>){
        for (index,binding) in a.into_iter().enumerate(){
            if let Some(other)=b.get(index){let value=self.join(binding.value,other.value.clone());if let Some(target)=self.env.get_mut(index){target.value=value;}}
        }
    }
    fn block(&mut self,block:&Block)->bool{
        let depth=self.env.len();let mut falls=true;
        for statement in &block.statements{if falls{falls=self.stmt(statement);}}
        self.env.truncate(depth);falls
    }
    fn stmt(&mut self,statement:&Stmt)->bool{
        match statement{
            Stmt::VarDecl{ty,name,initializer,binding,..}=>{
                let mut value=initializer.as_ref().map(|expr|self.expr(expr)).unwrap_or(Value::Unknown);
                if initializer.is_some()&&bare(ty,self.binder)&&!matches!(value,Value::Canonical(_)|Value::Null){self.valid=false;}
                if let Some(binding)=binding{
                    if let Some(shape)=self.signatures.method_signature(self.owner,self.method).and_then(|signature|signature.locals().iter().find(|local|local.binding()==binding)).map(|local|local.shape().clone()){
                        if let Some(header)=self.header(shape.clone(),Endpoint::Local{binding:binding.clone(),shape}){
                            // Typed producer storage has the strict vtable even
                            // after reassignment; initializer execution stays in
                            // ordinary Java lowering, not in this origin proof.
                            value=Value::Header(header);
                        }
                    }
                }
                let slot=binding.as_ref().and_then(|binding|self.signatures.method_signature(self.owner,self.method)
                    .and_then(|signature|signature.locals().iter().find(|local|local.binding()==binding)))
                    .and_then(|local|self.canonical(local.shape()));
                if let(Value::Canonical(_),Some(shape))=(&value,&slot){value=Value::Canonical(shape.clone());}
                self.env.push(Binding{name:name.clone(),ty:ty.clone(),value,slot});true
            },
            Stmt::Assign{target,value}=>{let value=self.expr(value);self.assign(target,value);true},
            Stmt::Expr(expr)=>{self.expr(expr);true},
            Stmt::Return(value)=>{
                if bare(&self.method.return_type,self.binder){let value=value.as_ref().map(|expr|self.expr(expr)).unwrap_or(Value::Unknown);if !matches!(value,Value::Canonical(_)|Value::Null){self.valid=false;}
                    let nullable=match &value{Value::Null=>true,Value::Canonical(shape)=>shape.optional_element_type().is_some(),_=>false};
                    if nullable&&self.result().is_none_or(|shape|shape.optional_element_type().is_none()){self.valid=false;}}
                else if let Some(value)=value{self.expr(value);}false
            },
            Stmt::Throw(expr)=>{self.expr(expr);false},
            Stmt::If{condition,then_block,else_block}=>{
                self.expr(condition);let env=self.env.clone();let a=self.block(then_block);let after_a=self.env.clone();self.env=env;
                let b=else_block.as_ref().is_none_or(|block|self.block(block));let after_b=self.env.clone();
                match(a,b){(true,true)=>self.merge_env(after_a,after_b),(true,false)=>self.env=after_a,(false,true)=>self.env=after_b,_=>{}}a||b
            },
            Stmt::Block(block)=>self.block(block),
            // These constructs need an actual reaching-definition fixed point.
            // Decline the new header tier rather than guessing loop/finally flow.
            Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{self.expr(condition);self.block(body);self.valid=false;true},
            Stmt::For{init,condition,update,body,..}=>{for stmt in init{self.stmt(stmt);}if let Some(value)=condition{self.expr(value);}for value in update{self.expr(value);}self.block(body);self.valid=false;true},
            Stmt::EnhancedFor{iterable,body,..}=>{self.expr(iterable);self.block(body);self.valid=false;true},
            Stmt::Try{resources,body,catches,finally_block}=>{for stmt in resources{self.stmt(stmt);}self.block(body);for catch in catches{self.block(&catch.body);}if let Some(block)=finally_block{self.block(block);}self.valid=false;true},
            Stmt::Switch{selector,cases}=>{self.expr(selector);for case in cases{for stmt in &case.statements{self.stmt(stmt);}}self.valid=false;true},
            _=>{self.valid=false;true},
        }
    }
}
pub(super) fn analyze(owner:&TypeDecl,method:&MethodDecl,ordinal:usize,program:&Program,
    reps:&RepresentationPlan,facts:&FactSet,signatures:&SignaturePlan)->Analysis{
    if owner.kind!=TypeKind::Class||!owner.type_params.is_empty()
        ||method.type_param_bounds.iter().any(Option::is_some)
        ||!crate::source_callbacks::source_producer_original_reference_enabled(facts){return Analysis{saw_header:false,proof:None};}
    let Some(binder)=method.type_params.get(ordinal)else{return Analysis{saw_header:false,proof:None};};
    if !bare(&method.return_type,binder){return Analysis{saw_header:false,proof:None};}
    let Some(signature)=signatures.method_signature(owner,method)else{return Analysis{saw_header:false,proof:None};};
    let mut check=Check{owner,method,binder,program,reps,facts,signatures,env:Vec::new(),sites:Vec::new(),valid:true,saw_header:false};
    for (index,(param,slot)) in method.params.iter().zip(signature.params()).enumerate(){
        let shape=slot.shape().clone();let value=check.header(shape.clone(),Endpoint::Parameter{index,shape}).map(Value::Header)
            .unwrap_or_else(||if bare(&param.ty,binder){check.canonical(slot.shape()).map(Value::Canonical).unwrap_or(Value::Unknown)}else{Value::Unknown});
        check.env.push(Binding{name:param.name.clone(),ty:param.ty.clone(),value,slot:check.canonical(slot.shape())});
    }
    if let Some(body)=method.body.as_ref(){check.block(body);}else{check.valid=false;}
    let proof=(check.valid&&check.saw_header).then(||HeaderForwarding{ordinal,sites:check.sites});
    Analysis{saw_header:check.saw_header,proof}
}

#[cfg(test)]
#[path = "method_generic_header_forwarding_tests.rs"]
mod tests;
