//! Per-site named method/constructor body TYPE selection from actual owned
//! Javac observations. This protocol does not borrow initializer identities.
use super::*;
use crate::java_ir::*;
#[path="callable_types/paths.rs"]
mod paths;
#[path="callable_types/mut_paths.rs"]
mod mut_paths;
use paths::{BodyPath,Site};
use initializer_types::{OwnedInitializerType as OwnedType,OwnedInitializerBinder as OwnedBinder,InitializerTypeProvenance};
#[derive(Clone,PartialEq,Eq)]
pub(super) struct OwnedCallableScope {source:PathBuf,callable:(usize,usize),body:(usize,usize),kind:String,owner:String,slice:String}

pub(super) fn parse_observation(kind:&str,fields:&[String],sources:&BTreeMap<PathBuf,String>,
    scopes:&mut Vec<OwnedCallableScope>,types:&mut Vec<OwnedType>,binders:&mut Vec<OwnedBinder>)->Result<(),String>{
    if kind!="CALLABLE_SCOPE" {
        let tag=match kind{"CALLABLE_TYPE"=>"INIT_TYPE","CALLABLE_BINDER"=>"INIT_BINDER",_=>return Err("unknown callable TYPE channel".into())};
        // Reuse the exact checked UTF16/range/graph observational schema only;
        // these rows remain in distinct named-callable collections.
        return initializer_types::parse_observation(tag,fields,sources,&mut Vec::new(),types,binders);
    }
    if fields.len()!=8{return Err("malformed callable scope".into());}
    let uri=fields[0].strip_prefix("file://").filter(|s|!s.contains('%')).ok_or("invalid callable URI")?;
    let path=PathBuf::from(uri).canonicalize().map_err(|e|e.to_string())?;
    let text=sources.get(&path).ok_or("unlisted callable source")?;
    let boundary=OriginalUtf16BoundaryIndex::new(text);
    let pos=|i:usize|fields[i].parse::<usize>().map_err(|_|"bad callable position".to_string());
    let callable=(pos(1)?,pos(2)?);let body=(pos(3)?,pos(4)?);
    let raw=(boundary.byte(body.0).ok_or("body start not scalar boundary")?,boundary.byte(body.1).ok_or("body end not scalar boundary")?);
    if callable.0>body.0||body.0>=body.1||body.1>callable.1
        ||boundary.byte(callable.0).is_none()||boundary.byte(callable.1).is_none()
        ||!matches!(fields[5].as_str(),"METHOD"|"CONSTRUCTOR")||fields[6].is_empty()||text[raw.0..raw.1]!=fields[7]
    {return Err("callable original scope mismatch".into());}
    scopes.push(OwnedCallableScope{source:path,callable,body,kind:fields[5].clone(),owner:fields[6].clone(),slice:fields[7].clone()});Ok(())
}
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
enum TypePosition { Local, Cast, InstanceOf, ArrayElement, NewOwner, ClassLiteral, CallWitness(usize), NewWitness(usize) }
#[derive(Debug,Clone,PartialEq,Eq)]
struct SelectedBodyType {path:BodyPath,position:TypePosition,written:JavaType,selected:OriginalJavaTypeSelection,diamond:bool}
#[derive(Debug,Clone,PartialEq)]
struct SelectedQualifier {path:BodyPath,original:Expr,selected:Option<OriginalJavaTypeSelection>,type_qualifier:bool,package_qualifier:bool,reference:bool}
#[derive(Debug,Clone,PartialEq)]
struct BodySelection {lexical_binders:BTreeMap<String,String>,types:Vec<SelectedBodyType>,qualifiers:Vec<SelectedQualifier>}
#[derive(Debug,Clone,PartialEq)]
pub(super) struct CallableBodySelection {original:Member,origin:OriginalDeclarationId,selected:BodySelection}
fn expression_type<'a>(expr:&'a Expr,role:&str,index:usize)->Option<(&'a JavaType,TypePosition,bool)> {
    match (expr,role) {
        (Expr::Cast{ty,..},"CAST")=>Some((ty,TypePosition::Cast,false)),
        (Expr::InstanceOf{ty,..},"INSTANCEOF")=>Some((ty,TypePosition::InstanceOf,false)),
        (Expr::ArrayCreation{element_type,..},"ARRAY_ELEMENT")=>Some((element_type,TypePosition::ArrayElement,false)),
        (Expr::New{ty,infer_type_arguments,..},"NEW_WRITTEN")=>Some((ty,TypePosition::NewOwner,*infer_type_arguments)),
        (Expr::ClassLiteral(ty, _),"CLASS_LITERAL")=>Some((ty,TypePosition::ClassLiteral,false)),
        (Expr::Call{type_args,..},"CALL_TYPE_ARGUMENT")=>Some((type_args.get(index)?,TypePosition::CallWitness(index),false)),
        // The current IR stores explicit method witnesses but not separate
        // constructor/reference witnesses. Their observations cannot borrow
        // another TYPE slot: the complete initializer stays Pending.
        _=>None,
    }
}
fn qualifier(expr:&Expr,reference:bool)->Option<Expr>{match expr {
    Expr::FieldAccess(value,_, _) if !reference=>Some(value.as_ref().clone()),
    Expr::Call{receiver:Some(value),..} if !reference=>Some(value.as_ref().clone()),
    Expr::MethodReference{receiver:Some(value),..} if reference=>Some(value.as_ref().clone()),
    Expr::MethodReference{receiver:None,target,..} if reference&&!target.is_empty()=>Some(Expr::Var(target.clone(), Default::default())),
    _=>None,
}}
fn selected_graph(row:&OwnedType,written:&JavaType,diamond:bool)->Option<OriginalJavaTypeSelection>{
    let mut graph=decode_original_type_selection(&row.selected)?;
    if diamond {
        if row.provenance!=InitializerTypeProvenance::WrittenDiamond{return None;}
        let OriginalJavaTypeSelection::Declared{arguments,..}=&mut graph else{return None;};
        let JavaType::Named{args,..}=written else{return None;};
        if !args.is_empty(){return None;}
        // The exact raw diamond writes the owner, not javac's inferred args.
        // Keeping the raw zero-argument graph preserves diamond inference as
        // an independent constructor-selection obligation.
        arguments.clear();
    } else if row.provenance!=InitializerTypeProvenance::Written{return None;}
    selected_type_matches_declared_shape(written,&graph).then_some(graph)
}
fn join_body(index:&OriginalSyntaxIndex,body:&Block,syntax:&crate::parser::InitializerSyntax,
    roles:&[&OwnedType],binders:&[&OwnedBinder])->Option<BodySelection>{
        let mut expressions=Vec::new();let mut locals=Vec::new();
        paths::sites(body,&mut|path,site|match site{
            Site::Expression(value) if paths::role_expression(value)=>expressions.push((path,value)),
            Site::Local(value)=>locals.push((path,value)),_=>{},
        });
        if expressions.len()!=syntax.expressions.len()||locals.len()!=syntax.locals.len(){return None;}
        let boundaries=OriginalUtf16BoundaryIndex::new(&index.unit);
        let byte_range=|r:(usize,usize)|Some((boundaries.byte(r.0)?,boundaries.byte(r.1)?));
        let mut used=std::collections::BTreeSet::new();let mut types=Vec::new();let mut qualifiers=Vec::new();let mut written_ranges=Vec::new();
        for ((path,current),raw) in locals.into_iter().zip(&syntax.locals) {
            if current!=&raw.declaration{return None;}
            let Stmt::VarDecl{original_span,ty,..}=current else{return None;};
            let mut matches=roles.iter().enumerate().filter(|(_,row)|{
                let Some(anchor)=byte_range(row.anchor_utf16)else{return false;};
                let role=if raw.inferred{"LOCAL_INFERRED"}else{"LOCAL"};
                row.role==role&&anchor.0>=raw.container.0&&anchor.1<=raw.container.1
                    &&anchor.0<=original_span.start()&&anchor.1>=original_span.end()
                    &&(raw.inferred||byte_range(row.range_utf16)==Some(raw.written))
                    &&index.unit[original_span.end()..anchor.1].trim().chars().all(|c|matches!(c,';'|','))
            });
            let (n,row)=matches.next()?;if matches.next().is_some()||!used.insert(n){return None;}
            if raw.inferred {
                if row.provenance!=InitializerTypeProvenance::Inferred{return None;}
                // Actual variable inference is retained as an observation only.
                // This does not manufacture a written TYPE permission.
                continue;
            }
            let graph=selected_graph(row,ty,false)?;
            types.push(SelectedBodyType{path,position:TypePosition::Local,written:ty.clone(),selected:graph,diamond:false});
            written_ranges.push(raw.written);
        }
        for ((path,current),raw) in expressions.into_iter().zip(&syntax.expressions) {
            // This equality plus whole-block equality and complete path/site
            // census prevents repeated type spellings or identical subtrees
            // from donating observations to another canonical occurrence.
            if current!=&raw.expression{return None;}
            let mut witnesses=std::collections::BTreeMap::<&str,usize>::new();
            for role in &raw.roles {
                let mut matches=roles.iter().enumerate().filter(|(_,row)|row.role==role.role
                    &&byte_range(row.range_utf16)==Some(role.written)&&byte_range(row.anchor_utf16)==Some(role.anchor));
                let(n,row)=matches.next()?;if matches.next().is_some()||!used.insert(n){return None;}
                if matches!(role.role,"QUALIFIER"|"REFERENCE_QUALIFIER") {
                    let reference=role.role=="REFERENCE_QUALIFIER";
                    let original=qualifier(current,reference)?.clone();
                    let type_qualifier=row.provenance==InitializerTypeProvenance::TypeQualifier;
                    let package_qualifier=row.provenance==InitializerTypeProvenance::PackageQualifier;
                    if !type_qualifier&&!package_qualifier&&row.provenance!=InitializerTypeProvenance::ValueQualifier{return None;}
                    let selected=if type_qualifier{Some(decode_original_type_selection(&row.selected)?)}else{None};
                    qualifiers.push(SelectedQualifier{path:path.clone(),original,selected,type_qualifier,package_qualifier,reference});
                }else{
                    let index=witnesses.entry(role.role).or_default();
                    let(written,position,diamond)=expression_type(current,role.role,*index)?;*index+=1;
                    let graph=selected_graph(row,written,diamond)?;
                    types.push(SelectedBodyType{path:path.clone(),position,written:written.clone(),selected:graph,diamond});
                    written_ranges.push(role.written);
                }
            }
        }
        // Package/type qualifier fragments inside an already selected written
        // TYPE graph are ancillary syntax, never expression TYPE owners. The
        // full graph and exact enclosing source interval own their projection.
        for (n,row) in roles.iter().enumerate(){if !used.contains(&n){
            let range=byte_range(row.range_utf16)?;let anchor=byte_range(row.anchor_utf16)?;
            if row.role!="QUALIFIER"||!matches!(row.provenance,InitializerTypeProvenance::PackageQualifier|InitializerTypeProvenance::TypeQualifier)
                ||!written_ranges.iter().any(|written|written.0<=anchor.0&&anchor.1<=written.1&&written.0<=range.0&&range.1<=written.1){return None;}
            used.insert(n);
        }}
        if used.len()!=roles.len(){return None;}
        // Complete bijection to actual lexical type-parameter declarations.
        // The owned identity is never reconstructed from method names or erased
        // descriptors; raw syntax only checks its exact declaration/owner span.
        if syntax.binders.len()!=binders.len(){return None;}
        let mut lexical_binders=BTreeMap::new();let mut used_binders=std::collections::BTreeSet::new();
        for raw in &syntax.binders {
            let rows=binders.iter().enumerate().filter(|(_,row)|
                byte_range(row.declaration_utf16)==Some(raw.declaration)&&byte_range(row.owner_utf16)==Some(raw.owner)
                    &&row.owner_kind==raw.owner_kind&&row.name==raw.name).collect::<Vec<_>>();
            let [(index,row)]=rows.as_slice()else{return None;};
            if !used_binders.insert(*index)||lexical_binders.insert(row.identity.clone(),row.name.clone()).is_some(){return None;}
        }
    Some(BodySelection{lexical_binders,types,qualifiers})
}
fn member_body(member:&Member)->Option<(&Arc<OriginalSyntaxIndex>,crate::diagnostics::Span,&Block,&str)>{
    match member {
        Member::Method(m)=>Some((m.original_type_context.as_ref()?,m.span,m.body.as_ref()?,"method_declaration")),
        Member::Constructor(c)=>Some((c.original_type_context.as_ref()?,c.span,c.body.as_ref()?,"constructor_declaration")),_=>None,
    }
}
fn body_mut(member:&mut Member)->Option<&mut Block>{match member{Member::Method(m)=>m.body.as_mut(),Member::Constructor(c)=>c.body.as_mut(),_=>None}}
pub(super) fn collect(environment:&VerifiedOriginalEnvironment,path:&Path,index:&OriginalSyntaxIndex,program:&Program)->Vec<CallableBodySelection>{
    let boundary=OriginalUtf16BoundaryIndex::new(&index.unit);
    let bytes=|r:(usize,usize)|Some((boundary.byte(r.0)?,boundary.byte(r.1)?));
    // Orphan observations cannot donate a role to an unrelated scope.
    if environment.callable_types.iter().filter(|r|r.source==path).any(|r|
        !environment.callable_scopes.iter().any(|s|s.source==path&&s.body==r.block_utf16))
        ||environment.callable_binders.iter().filter(|r|r.source==path).any(|r|
        !environment.callable_scopes.iter().any(|s|s.source==path&&s.body==r.block_utf16)) {return Vec::new();}
    fn visit<'a>(types:&'a [TypeDecl],out:&mut Vec<(&'a TypeDecl,&'a Member)>){for ty in types{for m in &ty.members{match m{Member::Type(n)=>visit(std::slice::from_ref(n),out),Member::Method(_)|Member::Constructor(_)=>out.push((ty,m)),_=>{}}}}}
    let mut members=Vec::new();visit(&program.types,&mut members);let mut selections=Vec::new();
    for (declaring,member) in members {
        let Some((context,span,body,kind))=member_body(member)else{continue};
        if context.as_ref()!=index {continue;}
        let Some(origin)=index.named_declaration_at(span,kind)else{continue};
        let rows=environment.callable_scopes.iter().filter(|s|s.source==path&&bytes(s.callable)==Some((span.start(),span.end()))).collect::<Vec<_>>();
        let [scope]=rows.as_slice()else{continue};
        if scope.kind!=(if kind=="method_declaration"{"METHOD"}else{"CONSTRUCTOR"}) {continue;}
        let Some((range,syntax))=crate::parser::original_callable_body_syntax(index,(span.start(),span.end()),kind)else{continue};
        if bytes(scope.body)!=Some(range)||scope.slice!=index.unit[range.0..range.1]||syntax.body!=*body {continue;}
        if declaring.source_names.as_ref().is_none_or(|names| names.binary != scope.owner
            || names.original_declaration.as_ref().is_none_or(|owner| !owner.matches_type_declaration(declaring))) {continue;}
        let roles=environment.callable_types.iter().filter(|r|r.source==path&&r.block_utf16==scope.body).collect::<Vec<_>>();
        let binders=environment.callable_binders.iter().filter(|r|r.source==path&&r.block_utf16==scope.body).collect::<Vec<_>>();
        if let Some(selected)=join_body(index,body,&syntax,&roles,&binders){selections.push(CallableBodySelection{original:member.clone(),origin:origin.clone(),selected});}
    }
    selections
}
fn string_demand(ty:&JavaType)->bool{match ty{JavaType::String=>true,JavaType::Named{name,args}=>matches!(name.as_str(),"String"|"java.lang.String")||args.iter().any(string_demand),JavaType::Array(t)|JavaType::Nullable(t)=>string_demand(t),JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>string_demand(t),JavaType::Intersection(ts)=>ts.iter().any(string_demand),_=>false}}
impl CallableBodySelection {
    pub(super) fn local_type(&self, declaration:&OriginalDeclarationId, span:crate::diagnostics::Span, source_name:&str)
        -> Option<OriginalJavaTypeSelection> {
        if &self.origin!=declaration {return None;}
        let (_,_,body,_)=member_body(&self.original)?;
        let mut candidates=Vec::new();
        paths::sites(body,&mut |path,site| {
            if let Site::Local(Stmt::VarDecl {original_span,source_name:name,..})=site {
                if *original_span==span && name==source_name {
                    candidates.extend(self.selected.types.iter().filter(|role|
                        role.path==path && role.position==TypePosition::Local).map(|role|role.selected.clone()));
                }
            }
        });
        if candidates.len()==1 {candidates.pop()}else{None}
    }
    pub(super) fn matches_original(&self,member:&Member)->bool{self.original==*member&&member_body(member).and_then(|(index,span,_,kind)|index.named_declaration_at(span,kind))==Some(&self.origin)}
    pub(super) fn bind(&self,current:&mut Member,names:&std::collections::HashMap<String,Option<String>>)->Option<Member>{
        if !self.matches_original(current){return None;}
        let names=names.iter().map(|(a,b)|(a.clone(),b.clone())).collect::<BTreeMap<_,_>>();
        let mut changes=BTreeMap::new();
        for role in &self.selected.types {
            if role.position==TypePosition::Local||!string_demand(&role.written){continue;}
            let projected=initializer_types::project_body_type(&role.written,&role.selected,&self.selected.lexical_binders,&names)?;
            if changes.insert((role.path.clone(),role.position.clone()),(role.written.clone(),projected)).is_some(){return None;}
        }
        let mut qualifiers=BTreeMap::new();
        for q in &self.selected.qualifiers {
            let string=matches!(&q.original,Expr::Var(name, _)if name=="String")||matches!(&q.original,Expr::FieldAccess(_,leaf, _)if leaf=="String");
            if !string{continue;}
            let owner=if q.type_qualifier {Some(initializer_types::selected_qualifier_owner(q.selected.as_ref()?,&names)?)}else{None};
            // A canonical SOURCE qualifier may be intercepted by a VALUE
            // prefix after rewriting. Keep its original spelling and legacy
            // lexical gate until it has its own durable qualifier transport.
            if owner.as_deref().is_some_and(|owner| owner!="java.lang.String") {continue;}
            qualifiers.insert(q.path.clone(),(q.original.clone(),owner));
        }
        let mut bound=current.clone();let mut probe=current.clone();
        for(mask,candidate)in [(false,&mut bound),(true,&mut probe)] {
            let body=body_mut(candidate)?;let mut used=std::collections::BTreeSet::new();let mut used_q=std::collections::BTreeSet::new();let mut good=true;
            mut_paths::sites_mut(body,&mut|path,site|if let mut_paths::SiteMut::Expression(expr)=site{
                let mut apply=|position:TypePosition,slot:&mut JavaType|if let Some((written,selected))=changes.get(&(path.clone(),position.clone())){
                    if slot!=written||!used.insert((path.clone(),position.clone())){good=false;}else{*slot=if mask{JavaType::Unknown("__CoveredOriginalCallableType".into())}else{selected.clone()};}
                };
                match expr{Expr::Cast{ty,..}=>apply(TypePosition::Cast,ty),Expr::InstanceOf{ty,..}=>apply(TypePosition::InstanceOf,ty),Expr::ArrayCreation{element_type,..}=>apply(TypePosition::ArrayElement,element_type),Expr::New{ty,..}=>apply(TypePosition::NewOwner,ty),Expr::ClassLiteral(ty, _)=>apply(TypePosition::ClassLiteral,ty),Expr::Call{type_args,..}=>for(i,t)in type_args.iter_mut().enumerate(){apply(TypePosition::CallWitness(i),t)},_=>{}}
                if let Some((original,owner))=qualifiers.get(&path){
                    if let Expr::MethodReference{receiver:None,target,..}=expr {
                        if original!=&Expr::Var(target.clone(), Default::default())||!used_q.insert(path.clone()){good=false;}
                        else if mask{*target="__CoveredOriginalCallableQualifier".into();}
                        else if let Some(owner)=owner{if owner!="java.lang.String"{*target=owner.clone();}}
                        return;
                    }
                    let receiver=match expr{Expr::Call{receiver:Some(r),..}|Expr::FieldAccess(r,_, _)=>Some(r.as_mut()),Expr::MethodReference{receiver:Some(r),..}=>Some(r.as_mut()),_=>None};
                    if let Some(receiver)=receiver {
                        if receiver!=original||!used_q.insert(path.clone()){good=false;}
                        else if mask{*receiver=Expr::Var("__CoveredOriginalCallableQualifier".into(), receiver.value_origin().cloned().unwrap_or_default());}
                        else if let Some(owner)=owner {if owner!="java.lang.String"{*receiver=Expr::Var(owner.clone(), receiver.value_origin().cloned().unwrap_or_default());}}
                    }else{good=false;}
                }
            });
            if !good||used.len()!=changes.len()||used_q.len()!=qualifiers.len(){return None;}
        }
        *current=bound;Some(probe)
    }
}

#[cfg(test)]
#[path="callable_types/tests.rs"]
mod contracts;
