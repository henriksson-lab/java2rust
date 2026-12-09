//! Existential SOURCE class views retain one original typed Java header.
//! Layout demand is not method/body, construction or original TYPE authority.
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use crate::java_ir::{JavaType,Member,MethodDecl,Modifier,Program,TypeDecl,TypeKind};
use crate::facts::FactSet;
use crate::representation::RepresentationPlan;

#[derive(Clone,Debug)]
struct OwnerSnapshot(Arc<TypeDecl>);
impl PartialEq for OwnerSnapshot {fn eq(&self,other:&Self)->bool{Arc::ptr_eq(&self.0,&other.0)||self.0.as_ref()==other.0.as_ref()}}
impl Eq for OwnerSnapshot {}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct ClassViewLayout {
    pub(crate) owner:String,
    pub(crate) view_name:String,
    pub(crate) type_params:Vec<String>,
    pub(crate) factory_name:String,
    pub(crate) identity_name:String,
    snapshot:OwnerSnapshot,
}
impl ClassViewLayout {
    pub(crate) fn matches(&self,ty:&TypeDecl)->bool {ty==self.snapshot.0.as_ref()}
    pub(crate) fn method(&self,rust_name:&str)->Option<&MethodDecl>{
        let mut matches=self.snapshot.0.members.iter().filter_map(|m|match m{
            Member::Method(m)if crate::java_signature::source_method_rust_name(m)==rust_name=>Some(m),_=>None,
        });
        let one=matches.next()?;matches.next().is_none().then_some(one)
    }
}
fn all_types<'a>(types:&'a[TypeDecl],out:&mut Vec<&'a TypeDecl>){for ty in types{out.push(ty);for m in &ty.members{if let Member::Type(t)=m{all_types(std::slice::from_ref(t),out)}}}}
pub(crate) fn seed(program:&Program,facts:&FactSet,reps:&RepresentationPlan)->BTreeMap<String,ClassViewLayout>{
    let mut types=vec![];all_types(&program.types,&mut types);
    let mut occupied=types.iter().map(|t|crate::java_naming::rust_name_for_java_named_type(&t.name)).collect::<HashSet<_>>();
    let written_demand = body_type_demands(program);
    let demand = written_demand.iter()
        .filter_map(|name| reps.current_source_owner_in_program(name, facts, program))
        .collect::<HashSet<_>>();
    let mut out=BTreeMap::new();
    for ty in types {
        if ty.kind!=TypeKind::Class||ty.type_params.is_empty()||ty.extends.is_some()||ty.compiler_anonymous_origin.is_some()
            || ty.type_param_bounds.iter().any(Option::is_some)
            || !demand.contains(ty.name.as_str()) { continue; }
        if ty.source_names.is_none()||ty.modifiers.contains(&Modifier::Abstract){continue;}
        let stem=format!("__JavaWildcardClassView{}",crate::java_naming::rust_name_for_java_named_type(&ty.name));
        let mut name=stem.clone();let mut index=0;
        while [name.clone(),format!("{name}Ops"),format!("{name}Header")].iter().any(|candidate|occupied.contains(candidate)){index+=1;name=format!("{stem}_{index}");}
        occupied.extend([name.clone(),format!("{name}Ops"),format!("{name}Header")]);
        let mut members=ty.members.iter().filter_map(|member|match member {Member::Method(method)=>Some(crate::java_signature::source_method_rust_name(method)),_=>None}).collect::<HashSet<_>>();
        let factory_name=fresh_member("__java_class_view_from_header",&mut members);
        let identity_name=fresh_member("__java_class_view_identity",&mut members);
        out.insert(ty.name.clone(),ClassViewLayout{owner:ty.name.clone(),view_name:name,type_params:ty.type_params.clone(),factory_name,identity_name,snapshot:OwnerSnapshot(Arc::new(ty.clone()))});
    }
    out
}
pub(crate) fn unbounded_owner<'a>(ty:&'a JavaType)->Option<(&'a str,&'a[JavaType])>{
    match ty{
        JavaType::Nullable(inner)=>unbounded_owner(inner),
        JavaType::Named{name,args}if !args.is_empty()&&args.iter().all(|a|matches!(a,JavaType::Wildcard(None)))=>Some((name,args)),
        _=>None,
    }
}
pub(crate) fn mentions(ty:&JavaType,names:&[String])->bool {
    match ty{
        JavaType::Named{name,args}=>names.contains(name)||args.iter().any(|a|mentions(a,names)),
        JavaType::Array(t)|JavaType::Nullable(t)=>mentions(t,names),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(t)|crate::java_ir::WildcardBound::Super(t)))=>mentions(t,names),
        JavaType::Intersection(ts)=>ts.iter().any(|t|mentions(t,names)),_=>false,
    }
}
pub(crate) fn declaration<'a>(program:&'a Program,owner:&str)->Option<&'a TypeDecl>{
    let mut types=vec![];all_types(&program.types,&mut types);
    let mut matches=types.into_iter().filter(|ty|ty.name==owner);
    let one=matches.next()?;matches.next().is_none().then_some(one)
}

fn fresh_member(stem:&str,occupied:&mut HashSet<String>)->String {
    let mut name=stem.to_string();let mut suffix=0;
    while !occupied.insert(name.clone()){suffix+=1;name=format!("{stem}_{suffix}");}name
}

/// Layout demand only. Walk the actual immutable IR, including independent
/// callable bodies and child scopes. A discovered type spelling grants no
/// owner, TYPE, body, storage or operation authority; seed still joins the
/// existing current SOURCE lease and final emission rechecks the full owner.
fn body_type_demands(program:&Program)->HashSet<String> {
    use crate::java_ir::*;
    fn ty(t:&JavaType,out:&mut HashSet<String>){match t {
        JavaType::Named{name,args}=>{if !args.is_empty()&&args.iter().all(|a|matches!(a,JavaType::Wildcard(None))){out.insert(name.clone());}for a in args{ty(a,out);}},
        JavaType::Array(t)|JavaType::Nullable(t)=>ty(t,out),JavaType::Intersection(ts)=>for t in ts{ty(t,out)},
        JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>ty(t,out),
        JavaType::Primitive(_)|JavaType::String|JavaType::Void|JavaType::Wildcard(None)|JavaType::Unknown(_)=>{},
    }}
    fn block(b:&Block,out:&mut HashSet<String>){for s in &b.statements{stmt(s,out)}}
    fn label(l:&SwitchLabel,out:&mut HashSet<String>){if let SwitchLabel::Expr(e)=l{expr(e,out)}}
    fn stmt(s:&Stmt,out:&mut HashSet<String>){match s {
        Stmt::VarDecl{ty:t,initializer,..}=>{ty(t,out);if let Some(e)=initializer{expr(e,out)}},
        Stmt::Assign{target,value}=>{expr(target,out);expr(value,out)},
        Stmt::Expr(e)|Stmt::Throw(e)|Stmt::Return(Some(e))=>expr(e,out),
        Stmt::If{condition,then_block,else_block}=>{expr(condition,out);block(then_block,out);if let Some(b)=else_block{block(b,out)}},
        Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{expr(condition,out);block(body,out)},
        Stmt::For{init,condition,update,body,..}=>{for s in init{stmt(s,out)}if let Some(e)=condition{expr(e,out)}for e in update{expr(e,out)}block(body,out)},
        Stmt::EnhancedFor{var_type,iterable,body,..}=>{ty(var_type,out);expr(iterable,out);block(body,out)},
        Stmt::Switch{selector,cases}=>{expr(selector,out);for c in cases{for l in &c.labels{label(l,out)}for s in &c.statements{stmt(s,out)}}},
        Stmt::Try{resources,body,catches,finally_block}=>{for s in resources{stmt(s,out)}block(body,out);for c in catches{for t in &c.types{ty(t,out)}block(&c.body,out)}if let Some(b)=finally_block{block(b,out)}},
        Stmt::LocalType(t)=>decl(t,out),Stmt::ConstructorInvocation{args,..}=>for e in args{expr(e,out)},
        Stmt::Block(b)|Stmt::LabeledBlock{body:b,..}=>block(b,out),
        Stmt::Return(None)|Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
    }}
    fn expr(e:&Expr,out:&mut HashSet<String>){match e {
        Expr::FieldAccess(e,_, _)|Expr::Unary{expr:e,..}=>expr(e,out),
        Expr::ArrayAccess(a,i)|Expr::Binary{left:a,right:i,..}=>{expr(a,out);expr(i,out)},
        Expr::ArrayCreation{element_type,dimensions,initializer}=>{ty(element_type,out);for e in dimensions{expr(e,out)}if let Some(es)=initializer{for e in es{expr(e,out)}}},
        Expr::ArrayInitializer(es)=>for e in es{expr(e,out)},
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{expr(condition,out);expr(then_expr,out);expr(else_expr,out)},
        Expr::Switch{selector,cases}=>{expr(selector,out);for c in cases{for l in &c.labels{label(l,out)}expr(&c.value,out)}},
        Expr::Call{receiver,type_args,args,..}=>{if let Some(e)=receiver{expr(e,out)}for t in type_args{ty(t,out)}for e in args{expr(e,out)}},
        Expr::New{ty:t,qualifier,args,body,..}=>{ty(t,out);if let Some(e)=qualifier{expr(e,out)}for e in args{expr(e,out)}if let Some(ms)=body{for m in ms{member(m,out)}}},
        Expr::Cast{ty:t,expr:e, .. }|Expr::InstanceOf{ty:t,expr:e,..}=>{ty(t,out);expr(e,out)},
        Expr::Lambda{params,body, ..}=>{for p in params{if let Some(t)=&p.ty{ty(t,out)}}match body{LambdaBody::Expr(e)=>expr(e,out),LambdaBody::Block(b)=>block(b,out)}},
        Expr::MethodReference{target,method,receiver, ..}=>{
            if let Some(e)=receiver{expr(e,out)}
            // A constructor/array reference stores its written TYPE in this
            // IR field. Parsing it discovers demand only; actual selection
            // still owns lexical lookup, access, reifiability and TYPE proof.
            if method=="new"{ty(&crate::parser::parse_hierarchy_type(target),out)}
        },
        Expr::ClassLiteral(t, _)=>ty(t,out),
        Expr::Literal(_)|Expr::Var(_, _)|Expr::This|Expr::Super|Expr::Raw(_)|Expr::Unsupported{..}=>{},
    }}
    fn method(m:&MethodDecl,out:&mut HashSet<String>){ty(&m.return_type,out);for p in &m.params{ty(&p.ty,out)}for t in m.type_param_bounds.iter().flatten().chain(m.throws.iter()){ty(t,out)}if let Some(b)=&m.body{block(b,out)}}
    fn member(m:&Member,out:&mut HashSet<String>){match m{
        Member::Field(f)=>{ty(&f.ty,out);if let Some(e)=&f.initializer{expr(e,out)}},
        Member::Method(m)=>method(m,out),Member::InstanceInitializer(i)=>block(i.body(),out),
        Member::Constructor(c)=>{for p in &c.params{ty(&p.ty,out)}for t in c.type_param_bounds.iter().flatten().chain(c.throws.iter()){ty(t,out)}if let Some(b)=&c.body{block(b,out)}},
        Member::Type(t)=>decl(t,out),Member::Unsupported{..}=>{},
    }}
    fn decl(t:&TypeDecl,out:&mut HashSet<String>){for b in t.type_param_bounds.iter().flatten(){ty(b,out)}for m in &t.members{member(m,out)}for b in &t.static_init_blocks{block(&b.block,out)}}
    let mut out=HashSet::new();for t in &program.types{decl(t,&mut out)}out
}

/// A physical operation-view element is not a final-reference Any codec.
/// Recurse array ranks only; this grants no erasure or domain conversion.
pub(crate) fn array_contains_view(java:&JavaType,reps:&RepresentationPlan)->bool {
    fn element(java:&JavaType,reps:&RepresentationPlan)->bool{match java{
        JavaType::Nullable(t)|JavaType::Array(t)=>element(t,reps),
        other=>reps.source_class_view_layout(other).is_some(),
    }}
    let java=match java{JavaType::Nullable(t)=>t.as_ref(),other=>other};
    matches!(java,JavaType::Array(t)if element(t,reps))
}
