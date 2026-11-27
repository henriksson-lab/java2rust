//! Purpose-specific source array query ABI. This proof never grants element
//! erasure/copy/store capabilities or changes the original array's domain.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use crate::binding_id::{BindingId, BindingKind};
use crate::java_ir::*;
use crate::original_java_authority::{OriginalSyntaxIndex, OriginalTypeUseId};
use crate::signature::MethodKey;

/// Opaque receipt for a particular original/current source parameter. Merely
/// rendering this view is not admission for an arbitrary Object[] operation.
#[derive(Clone, PartialEq, Eq)]
pub struct ParameterReceipt {
    method: MethodKey,
    index: usize,
    owner: SourceTypeNames,
    origin: OriginalTypeUseId,
    context: Arc<OriginalSyntaxIndex>,
    binding: BindingId,
    parameter_name: String,
    parameter_types: Vec<JavaType>,
    body: String,
}
impl std::fmt::Debug for ParameterReceipt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceArrayQueryParameter").field("method",&self.method)
            .field("index",&self.index).field("origin",&self.origin).finish()
    }
}
impl ParameterReceipt {
    pub(crate) fn method(&self) -> &MethodKey { &self.method }
    pub(crate) fn index(&self) -> usize { self.index }
    pub(crate) fn binding(&self) -> &BindingId { &self.binding }
    pub(crate) fn parameter_name(&self) -> &str { &self.parameter_name }
    pub(crate) fn matches_current(&self, ty: &TypeDecl, method: &MethodDecl) -> bool {
        self.method == MethodKey::source_method(ty,method)
            && ty.source_names.as_ref()==Some(&self.owner)
            && method.original_type_context.as_ref()==Some(&self.context)
            && method.params.iter().map(|p|p.ty.clone()).collect::<Vec<_>>()==self.parameter_types
            && method.params.get(self.index).is_some_and(|param|
                param.binding.as_ref()==Some(&self.binding) && param.name==self.parameter_name)
            && method.original_type_context.as_ref()
                .and_then(|index|index.parameter_at(method.span,self.index))==Some(&self.origin)
            && current_query_body(method,self.index).is_some_and(|body|body==self.body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    entries: HashMap<MethodKey, ParameterReceipt>,
    blocked: HashSet<MethodKey>,
}
impl Catalog {
    pub(crate) fn collect(program:&Program) -> Self {
        // No method-reference argument adapter has this scoped query ABI yet.
        // A same-spelled reference is a conservative veto, never positive
        // Java owner authority. Ordinary direct source calls remain eligible.
        let mut references=Vec::new();
        crate::semantic_analysis::walk_program_exprs(program,&mut |expr|if let Expr::MethodReference{target,method,..}=expr{references.push((target.clone(),method.clone()));});
        fn source_types<'a>(ty:&'a TypeDecl,all:&mut Vec<&'a TypeDecl>){all.push(ty);for member in &ty.members{if let Member::Type(child)=member{source_types(child,all);}}}
        let mut all=Vec::new();for ty in &program.types{source_types(ty,&mut all);}
        fn aliases(ty:&TypeDecl,name:&str)->bool{ty.name==name || ty.source_names.as_ref().is_some_and(|n|n.canonical==name||n.binary==name)}
        fn unique<'a>(all:&[&'a TypeDecl],name:&str)->Option<&'a TypeDecl>{let mut found=all.iter().copied().filter(|t|aliases(t,name));let one=found.next()?;found.next().is_none().then_some(one)}
        fn may_inherit(target:&TypeDecl,owner:&TypeDecl,all:&[&TypeDecl],seen:&mut HashSet<String>)->bool{
            if target.name==owner.name{return true;}
            if !seen.insert(target.name.clone()){return true;}
            let Some(parent)=target.extends.as_ref()else{return false;};
            let JavaType::Named{name,..}=crate::parser::parse_hierarchy_type(parent)else{return true;};
            unique(all,&name).is_none_or(|parent|may_inherit(parent,owner,all,seen))
        }
        let referenced=all.iter().map(|owner|{
            let names=references.iter().filter(|(target,_)|unique(&all,target).is_none_or(|target|may_inherit(target,owner,&all,&mut HashSet::new()))).map(|(_,name)|name.clone()).collect::<HashSet<_>>();
            (owner.name.clone(),names)
        }).collect::<HashMap<_,_>>();
        fn helper_collision(ty:&TypeDecl)->bool{
            matches!(crate::java_naming::rust_name_for_java_named_type(&ty.name).as_str(),"JavaArrayRootQuery"|"JavaArrayRootQueryFn")
                || ty.members.iter().any(|member|matches!(member,Member::Type(child)if helper_collision(child)))
        }
        if program.types.iter().any(helper_collision){return Self::default();}
        fn walk(ty:&TypeDecl, generic_outer:bool, out:&mut Catalog,
                originals:&mut HashMap<usize,Program>, seen:&mut HashSet<MethodKey>, referenced:&HashMap<String,HashSet<String>>) {
            let generic_scope=generic_outer || !ty.type_params.is_empty();
            for member in &ty.members { match member {
                Member::Method(method)=>{
                    let key=MethodKey::source_method(ty,method);
                    // Every declaration observation participates; a bodyless,
                    // conflicting or non-query replay cannot leave old proof.
                    if !seen.insert(key.clone()) {
                        out.entries.remove(&key);out.blocked.insert(key);continue;
                    }
                    let candidate=(!generic_scope && !referenced.get(&ty.name).is_some_and(|names|names.contains(&method.name))).then(||capture(ty,method,originals)).flatten();
                    if let Some(receipt)=candidate {out.entries.insert(key,receipt);}
                },
                Member::Type(child)=>walk(child,generic_scope,out,originals,seen,referenced), _=>{}
            }}
        }
        let mut out=Self::default();let mut originals=HashMap::new();let mut seen=HashSet::new();
        for ty in &program.types {walk(ty,false,&mut out,&mut originals,&mut seen,&referenced);}
        out
    }
    pub(crate) fn collect_for_emission(program:&Program,scope:&crate::source_emission::SourceEmissionPlan)->Self {
        let mut catalog=Self::collect(program);
        fn keep(ty:&TypeDecl,scope:&crate::source_emission::SourceEmissionPlan,keys:&mut HashSet<MethodKey>){
            if scope.contains_declaration(ty){for member in &ty.members{if let Member::Method(method)=member{keys.insert(MethodKey::source_method(ty,method));}}}
            for member in &ty.members{if let Member::Type(child)=member{keep(child,scope,keys);}}
        }
        let mut keys=HashSet::new();for ty in &program.types{keep(ty,scope,&mut keys);}
        catalog.entries.retain(|key,_|keys.contains(key));catalog
    }
    pub(crate) fn parameter(&self, method:&MethodKey, index:usize)->Option<&ParameterReceipt> {
        self.entries.get(method).filter(|receipt|receipt.index==index && !self.blocked.contains(method))
    }
    pub(crate) fn is_empty(&self)->bool {self.entries.is_empty()}
    pub(crate) fn entries(&self)->impl Iterator<Item=&ParameterReceipt> {self.entries.values()}
}

fn scalar_expression(expr:&Expr,array:&str,scalars:&HashSet<&str>,lengths:&mut usize)->bool {
    match expr {
        Expr::Literal(Literal::Bool(_) | Literal::Int(_) | Literal::Long(_)
            | Literal::Char(_) | Literal::CharUtf16(_))=>true,
        Expr::Var(name, _)=>scalars.contains(name.as_str()),
        Expr::FieldAccess(receiver,name, _) if name=="length" && matches!(receiver.as_ref(),Expr::Var(name, _) if name==array)=>{*lengths+=1;true},
        Expr::Binary{op:BinaryOp::Eq|BinaryOp::Ne,left,right}
            if matches!((left.as_ref(),right.as_ref()),(Expr::Var(name, _),Expr::Literal(Literal::Null))|(Expr::Literal(Literal::Null),Expr::Var(name, _))if name==array)=>true,
        Expr::Binary{op,left,right} if *op!=BinaryOp::Assign=>
            scalar_expression(left,array,scalars,lengths) && scalar_expression(right,array,scalars,lengths),
        Expr::Unary{op:UnaryOp::Not|UnaryOp::BitNot|UnaryOp::Neg|UnaryOp::Pos,expr}=>scalar_expression(expr,array,scalars,lengths),
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>scalar_expression(condition,array,scalars,lengths)
            && scalar_expression(then_expr,array,scalars,lengths) && scalar_expression(else_expr,array,scalars,lengths),
        Expr::Cast{ty:JavaType::Primitive(_),expr, .. }=>scalar_expression(expr,array,scalars,lengths),
        _=>false,
    }
}
fn query_block(block:&Block,array:&str,scalars:&HashSet<&str>,lengths:&mut usize)->bool {
    block.statements.iter().all(|stmt|match stmt {
        Stmt::Return(Some(expr))=>scalar_expression(expr,array,scalars,lengths),
        Stmt::If{condition,then_block,else_block}=>scalar_expression(condition,array,scalars,lengths)
            && query_block(then_block,array,scalars,lengths)
            && else_block.as_ref().is_none_or(|block|query_block(block,array,scalars,lengths)),
        _=>false,
    })
}
fn current_query_body(method:&MethodDecl,index:usize)->Option<String> {
    if !method.modifiers.contains(&Modifier::Static)
        || method.modifiers.iter().any(|m|matches!(m,Modifier::Abstract|Modifier::Native|Modifier::Synchronized|Modifier::InheritedContract))
        || !method.type_params.is_empty() || method.return_type!=JavaType::Primitive(PrimitiveType::Int)
        || method.params.iter().any(|p|p.is_varargs) {return None;}
    let parameter=method.params.get(index)?;
    let JavaType::Array(element)=&parameter.ty else{return None};
    if matches!(element.as_ref(),JavaType::Primitive(_)|JavaType::Void|JavaType::Unknown(_)) {return None;}
    if method.params.iter().enumerate().any(|(n,p)|n!=index && !matches!(p.ty,JavaType::Primitive(_))) {return None;}
    let scalars=method.params.iter().enumerate().filter(|(n,_)|*n!=index)
        .map(|(_,p)|p.name.as_str()).collect::<HashSet<_>>();
    let body=method.body.as_ref()?;let mut lengths=0;
    (query_block(body,&parameter.name,&scalars,&mut lengths)&&lengths>0).then(||format!("{body:?}"))
}
fn original_method<'a>(program:&'a Program,owner:&str,method:&MethodDecl)->Option<(&'a TypeDecl,&'a MethodDecl)> {
    fn walk<'a>(ty:&'a TypeDecl,prefix:&str,owner:&str,method:&MethodDecl,out:&mut Vec<(&'a TypeDecl,&'a MethodDecl)>) {
        let canonical=if prefix.is_empty(){ty.name.clone()}else{format!("{prefix}.{}",ty.name)};
        let identity=ty.source_names.as_ref().map(|n|n.canonical.as_str()).unwrap_or(&canonical);
        if identity==owner {
            for member in &ty.members {if let Member::Method(candidate)=member {
                if candidate.name==method.name && candidate.span==method.span {out.push((ty,candidate));}
            }}
        }
        for member in &ty.members {if let Member::Type(child)=member {walk(child,&canonical,owner,method,out);}}
    }
    let mut matches=Vec::new();for ty in &program.types {walk(ty,program.package.as_deref().unwrap_or(""),owner,method,&mut matches);}
    (matches.len()==1).then(||matches[0])
}
fn capture(ty:&TypeDecl,method:&MethodDecl,originals:&mut HashMap<usize,Program>)->Option<ParameterReceipt> {
    let candidates=method.params.iter().enumerate().filter_map(|(n,_)|current_query_body(method,n).map(|body|(n,body))).collect::<Vec<_>>();
    let [(index,body)]=candidates.as_slice()else{return None};
    let parameter=method.params.get(*index)?;let binding=parameter.binding.as_ref()?;
    if binding.kind()!=BindingKind::Param || binding.name()!=parameter.name {return None;}
    let owner=ty.source_names.as_ref()?;let context=method.original_type_context.as_ref()?;
    if !context.valid_original_syntax() {return None;}
    let origin=context.parameter_at(method.span,*index)?;
    let original=originals.entry(Arc::as_ptr(context)as usize)
        .or_insert_with(||crate::parser::parse_java_source(context.original_source_text()).program);
    let (original_owner,original_method)=original_method(original,&owner.canonical,method)?;
    if !original_owner.type_params.is_empty() {return None;}
    if original_owner.source_names.as_ref().is_some_and(|names|names!=owner) {return None;}
    current_query_body(original_method,*index)?;
    if original_method.params.len()!=method.params.len()
        || original_method.original_type_context.as_ref()?.parameter_at(original_method.span,*index)!=Some(origin)
        || original_method.params[*index].source_name!=parameter.source_name {return None;}
    Some(ParameterReceipt{method:MethodKey::source_method(ty,method),index:*index,owner:owner.clone(),
        origin:origin.clone(),context:context.clone(),binding:binding.clone(),parameter_name:parameter.name.clone(),parameter_types:method.params.iter().map(|p|p.ty.clone()).collect(),body:body.clone()})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resolved(source:&str)->Program {let parsed=crate::parser::parse_java_source(source);let r=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);r.program}
    fn receipt<'a>(program:&'a Program,catalog:&'a Catalog)->&'a ParameterReceipt {let ty=&program.types[0];let method=ty.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();catalog.parameter(&MethodKey::source_method(ty,method),0).unwrap()}
    #[test]fn source_array_query_source_body_not_method_name_admits_guarded_and_unguarded_length(){
        for source in ["class Q {static int arbitrary(Object[] items){return items==null?0:items.length;}}","class Q {static int renamed(Object[] items){return items.length;}}","class Q {static int more(Object[] items,int tag){if(items==null)return tag;return items.length+tag;}}"]{
            let p=resolved(source);let c=Catalog::collect(&p);let r=receipt(&p,&c);let ty=&p.types[0];let m=ty.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();assert!(r.matches_current(ty,m));
        }
    }
    #[test]fn source_array_query_element_escape_mutation_and_virtual_are_not_query_proofs(){
        for source in ["class Q {static int f(Object[] a){return a[0]==null?0:1;}}","class Q {static Object[] f(Object[] a){return a;}}","class Q {static int f(Object[] a){a[0]=null;return a.length;}}","class Q {int f(Object[] a){return a.length;}}","class Q {static<T>int f(T[] a){return a.length;}}","class Q {static int f(Object... a){return a.length;}}","class Q {static int f(Object[] a){Object[] b=a;return b.length;}}"] {assert!(Catalog::collect(&resolved(source)).is_empty(),"{source}");}
    }
    #[test]fn source_array_query_receipt_rejects_changed_body_origin_binding_and_duplicate_replay(){
        let p=resolved("class Q {static int f(Object[] a){return a==null?0:a.length;}}");let c=Catalog::collect(&p);let r=receipt(&p,&c).clone();
        let mut changed=p.clone();let ty=&mut changed.types[0];let m=ty.members.iter_mut().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();m.body=Some(Block{statements:vec![Stmt::Return(Some(Expr::Literal(Literal::Int(0))))]});assert!(!r.matches_current(&changed.types[0],changed.types[0].members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap()));
        let mut changed=p.clone();let Member::Method(m)=&mut changed.types[0].members[0]else{panic!()};m.original_type_context=None;assert!(Catalog::collect(&changed).is_empty());
        let mut changed=p.clone();let Member::Method(m)=&mut changed.types[0].members[0]else{panic!()};m.params[0].binding=None;assert!(Catalog::collect(&changed).is_empty());
        let mut changed=p.clone();changed.types.push(changed.types[0].clone());assert!(Catalog::collect(&changed).is_empty());
    }
    #[test]fn source_array_query_original_owner_scope_and_genuine_nonarray_remain_distinct(){
        for source in ["package p; class Q {static int f(String[] a){return a.length;}}","class Q {static class Object{} static int f(Object[] a){return a.length;}}"]{assert!(!Catalog::collect(&resolved(source)).is_empty());}
        assert!(Catalog::collect(&resolved("class Q{static int f(java.util.Optional<Object[]> a){return 1;}}")).is_empty());
        let mut p=resolved("package p; class Q {static int f(Object[] a){return a.length;}}");p.types[0].source_names.as_mut().unwrap().canonical="q.Q".into();assert!(Catalog::collect(&p).is_empty());
    }
}

#[cfg(test)]
mod runtime_contracts {
    include!("java_array_root_query.rs");
    #[test] fn source_array_query_runtime_has_no_clone_send_or_payload_guard_contract(){
        struct NoClone(std::rc::Rc<std::cell::Cell<i32>>);
        let value=std::rc::Rc::new(std::cell::Cell::new(1));
        let owner=std::rc::Rc::new(std::cell::RefCell::new(vec![NoClone(value.clone())]));
        let query:&dyn JavaArrayRootQuery=&owner;
        assert_eq!(query.java_array_root_length(),1);
        owner.borrow_mut()[0].0.set(7);assert_eq!(value.get(),7);
        assert_eq!(query.java_array_root_length(),1);
        assert!(std::rc::Rc::ptr_eq(&owner,&owner.clone()));
        struct SendNoClone(i32);
        let owner=std::sync::Arc::new(std::sync::Mutex::new(vec![SendNoClone(1),SendNoClone(2)]));
        let query:&dyn JavaArrayRootQuery=&owner;
        assert_eq!(query.java_array_root_length(),2);
        owner.lock().unwrap()[0].0=9;assert_eq!(query.java_array_root_length(),2);
        assert_eq!(owner.lock().unwrap()[0].0,9);
    }
    #[test] fn source_array_query_runtime_mutable_slice_loan_remains_usable(){
        let mut values=vec![1,2];let loan=&mut values[..];
        let query:&dyn JavaArrayRootQuery=&loan;
        assert_eq!(query.java_array_root_length(),2);
        loan[0]=8;assert_eq!(loan[0],8);
        let query:&dyn JavaArrayRootQuery=&loan;
        assert_eq!(query.java_array_root_length(),2);
    }
}

#[cfg(test)]
mod activation_contracts {
    #[test]
    fn source_array_query_selected_source_call_emits_scoped_owner_adapter() {
        let translated=crate::translate_source("import java.io.File;class Query{static int inspect(Object[] a){return a==null?0:a.length;}static int invoke(File[] files){return inspect(files);}}");
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let rust=translated.rust;
        let owner=rust.split("impl Query {").nth(1).expect("source owner");
        assert!(owner.contains("Option<&dyn JavaArrayRootQuery>"),"{owner}");
        assert!(owner.contains("java_array_root_length()"),"{owner}");
        assert!(owner.contains("java_array_root_query(move ||"),"{owner}");
        assert!(owner.contains(".as_deref()"),"{owner}");
        assert!(!owner.contains("unstaged")&&!owner.contains("compile_error!"),"{owner}");
    }
    #[test]
    fn source_array_query_unrelated_resolved_reference_does_not_veto_length_body(){
        let source="class Mark{int length(){return 1;}} class Q{static int length(Object[] a){return a.length;} java.util.function.ToIntFunction<Mark> other=Mark::length;}";
        let p=crate::parser::parse_java_source(source);let r=crate::resolve::resolve_program(&p.program,p.diagnostics);
        assert!(!super::Catalog::collect(&r.program).is_empty(),"a known unrelated instance method is not this static array method");
    }
    #[test]
    fn source_array_query_method_reference_and_helper_collision_keep_existing_abi(){
        for source in ["class Q{static int f(Object[] a){return a.length;} java.util.function.ToIntFunction<Object[]> ref=Q::f;}","class JavaArrayRootQuery{} class Q{static int f(Object[] a){return a.length;}}"]{
            let p=crate::parser::parse_java_source(source);let r=crate::resolve::resolve_program(&p.program,p.diagnostics);
            assert!(super::Catalog::collect(&r.program).is_empty());
        }
    }
}

#[cfg(test)]
mod fresh_birth_contracts {
    #[test]
    fn source_array_query_static_erased_array_birth_keeps_actual_facade_receipt(){
        let translated=crate::translate_source("class Birth{static Object[] values;static void replace(){values=new Object[2];}}");
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let owner=translated.rust.split("impl Birth {").nth(1).expect("source owner");
        assert!(owner.contains("__java_fresh_array_owner"),"{owner}");
        assert!(!owner.contains("compile_error!"),"{owner}");
    }
}

#[cfg(test)]
mod emission_scope_contracts {
    #[test]
    fn source_array_query_nonemitted_context_and_summary_cannot_publish_query_abi(){
        let use_source="package p; class Use{static int apply(java.io.File[] a){return Q.measure(a);}}";
        let context="package p; class Q{static int measure(Object[] a){return a==null?0:a.length;}}".to_string();
        for batch in [false,true] {
            for emitted in [false,true] {
                let rust=if batch {
                    crate::translate_batch_sources_with_context_sources_and_summary_sources(
                        &[crate::BatchSource::new("p/Use.java",use_source)],&[context.clone()],&[],emitted,&crate::facts::FactSet::default()).remove(0).rust().to_string()
                }else{crate::translate_source_with_context_sources_and_summary_sources(use_source,&[context.clone()],&[],emitted,&crate::facts::FactSet::default()).rust};
                assert_eq!(rust.contains("JavaArrayRootQuery"),emitted,"batch={batch} emitted={emitted}\n{rust}");
            }
        }
        let summary=crate::translate_source_with_context_summary_sources(use_source,&[context],&crate::facts::FactSet::default());
        assert!(!summary.rust.contains("JavaArrayRootQuery"),"bodyless summary must not be reanimated");
    }
    #[test]
    fn source_array_query_fresh_initializer_requires_reference_copy_recipe(){
        let java="import java.io.File;class Unproved{static Object[] values;static void set(){File f=new File(\"entry\");values=new Object[]{f,f};}}";
        let translated=crate::translate_source(java);
        let owner=translated.rust.split("impl Unproved {").nth(1).expect("actual source owner");
        let setter=owner.split("pub fn set()").nth(1).expect("actual source setter").split("pub fn __static_values").next().unwrap();
        assert!(setter.contains("compile_error!"),"unproved owning initializer must reject: {setter}");
        assert!(!setter.contains("JavaSyncErasedReference::new") && !setter.contains("Clone::clone")
            && !setter.contains("Default::default"),"rejection must neither value-clone nor substitute defaults: {setter}");
        let java="class Proved{static Object[] values;static void set(){values=new Object[]{null,\"text\"};}}";
        let translated=crate::translate_source(java);
        assert!(!translated.rust.contains("no proved owning element-erasure recipe"),"{}",translated.rust);
    }
}
