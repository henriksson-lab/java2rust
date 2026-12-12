//! Per-site named method/constructor body TYPE selection from actual owned
//! Javac observations. This protocol does not borrow initializer identities.
use super::*;
use crate::java_ir::*;
#[path="callable_types/paths.rs"]
mod paths;
#[path="callable_types/mut_paths.rs"]
mod mut_paths;
use paths::{BodyPath,Site};
use std::collections::BTreeSet;
use initializer_types::{OwnedInitializerType as OwnedType,OwnedInitializerBinder as OwnedBinder,InitializerTypeProvenance};
#[derive(Clone,PartialEq,Eq)]
pub(super) struct OwnedCallableScope {source:PathBuf,callable:(usize,usize),body:(usize,usize),kind:String,owner:String,slice:String}

impl VerifiedOriginalEnvironment {
    /// Join an existing written TYPE observation to its exact raw operator in
    /// the named callable. This neither adds an observation nor grants a cast.
    pub(crate) fn written_type_operation_target_snapshot(
        &self,
        site: &OriginalTypeOperationSiteId,
    ) -> Option<OriginalJavaTypeSelection> {
        let OriginalExecutableContext::NamedCallable(declaration) = site.executable_context()
        else { return None; };
        let source = site.original_source();
        let mut sources = self.sources.iter().filter(|(_, text)| text.as_str() == source);
        let (path, _) = sources.next()?;
        if sources.next().is_some() {
            return None;
        }
        let boundaries = OriginalUtf16BoundaryIndex::new(source);
        let span = |(start, end)| Some(crate::diagnostics::Span::new(
            boundaries.byte(start)?, boundaries.byte(end)?,
        ));
        let role = match site.kind() {
            TypeOperationKind::Cast => "CAST",
            TypeOperationKind::InstanceOf => "INSTANCEOF",
        };
        let mut scopes = self.callable_scopes.iter().filter(|scope| {
            &scope.source == path && span(scope.callable)
                .is_some_and(|span| declaration.matches_declaration_span(span))
        });
        let scope = scopes.next()?;
        if scopes.next().is_some() {
            return None;
        }
        let mut rows = self.callable_types.iter().filter(|row| {
            &row.source == path && row.block_utf16 == scope.body
                && row.role == role && row.provenance == InitializerTypeProvenance::Written
                && span(row.anchor_utf16) == Some(site.whole_span())
                && span(row.range_utf16) == Some(site.written_type_span())
        });
        let row = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        decode_original_type_selection(&row.selected)
    }
}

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
enum TypePosition { Local, EnhancedVariable, Cast, InstanceOf, ArrayElement, NewOwner, ClassLiteral, CallWitness(usize), NewWitness(usize) }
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
macro_rules! type_stage {($trace:ident,$($arg:tt)*)=>{#[cfg(test)]{$trace.stage=format!($($arg)*);}};}
fn join_body(index:&OriginalSyntaxIndex,body:&Block,syntax:&crate::parser::InitializerSyntax,
    roles:&[&OwnedType],binders:&[&OwnedBinder],context:&OriginalExecutableContext,
    ancillary_catch_ranges:&[(usize,usize)])->Option<BodySelection>{
        #[cfg(test)] let mut trace=TypeTrace::new(format!("raw callable {context:?}"));
        let mut expressions=Vec::new();let mut locals=Vec::new();let mut enhanced=Vec::new();
        paths::sites(body,&mut|path,site|match site{
            Site::Expression(value) if paths::role_expression(value)=>expressions.push((path,value)),
            Site::Local(value)=>locals.push((path,value)),Site::EnhancedVariable(value)=>enhanced.push((path,value)),_=>{},
        });
        type_stage!(trace,"site census AST expr={} syntax={} locals={} syntax={}",expressions.len(),syntax.expressions.len(),locals.len(),syntax.locals.len());
        if expressions.len()!=syntax.expressions.len()||locals.len()!=syntax.locals.len(){return None;}
        let boundaries=OriginalUtf16BoundaryIndex::new(&index.unit);
        let byte_range=|r:(usize,usize)|Some((boundaries.byte(r.0)?,boundaries.byte(r.1)?));
        let mut used=std::collections::BTreeSet::new();let mut types=Vec::new();let mut qualifiers=Vec::new();let mut written_ranges=ancillary_catch_ranges.to_vec();
        for ((path,current),raw) in locals.into_iter().zip(&syntax.locals) {
            type_stage!(trace,"local raw image path={path:?} written={:?}",raw.written);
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
            type_stage!(trace,"local candidates path={path:?} span={original_span:?} written={:?} rows={:?}",raw.written,matches.clone().map(|(n,r)|(n,r.range_utf16,r.anchor_utf16)).collect::<Vec<_>>());
            let (n,row)=matches.next()?;if matches.next().is_some()||!used.insert(n){return None;}
            if raw.inferred {
                if row.provenance!=InitializerTypeProvenance::Inferred{return None;}
                // Actual variable inference is retained as an observation only.
                // This does not manufacture a written TYPE permission.
                continue;
            }
            type_stage!(trace,"local selected graph path={path:?} row={n}");
            let graph=selected_graph(row,ty,false)?;
            types.push(SelectedBodyType{path,position:TypePosition::Local,written:ty.clone(),selected:graph,diamond:false});
            written_ranges.push(raw.written);
        }
        // A foreach variable is not an ordinary local declaration. Its own
        // immutable syntax site consumes the existing LOCAL observation even
        // when its primitive TYPE needs no platform projection.
        let mut enhanced_sites=index.enhanced_for_sites.iter().filter(|site|site.executable_context()==context).collect::<Vec<_>>();
        enhanced_sites.sort_by_key(|site|site.whole_span().start());
        type_stage!(trace,"foreach site census AST={} syntax={}",enhanced.len(),enhanced_sites.len());
        if enhanced_sites.len()!=enhanced.len()||enhanced_sites.windows(2).any(|p|p[0].whole_span()==p[1].whole_span()){return None;}
        for ((path,statement),site) in enhanced.into_iter().zip(enhanced_sites){
            type_stage!(trace,"foreach raw header path={path:?} site={:?}",site.whole_span());
            let Stmt::EnhancedFor{origin,var_type,source_var_name,var_name,binding,..}=statement else{unreachable!()};
            if binding.is_some()||origin.original_site().is_some_and(|s|s!=site)
                ||index.unit.get(site.name_span().start()..site.name_span().end())!=Some(source_var_name.as_str())
                ||crate::parser::to_snake_case(source_var_name)!=*var_name
                ||crate::parser::parse_type(index.unit.get(site.written_type_span().start()..site.written_type_span().end())?)!=*var_type{return None;}
            let mut rows=roles.iter().enumerate().filter(|(_,r)|r.role=="LOCAL"
                &&byte_range(r.range_utf16)==Some((site.written_type_span().start(),site.written_type_span().end()))
                &&byte_range(r.anchor_utf16)==Some((site.variable_span().start(),site.variable_span().end())));
            type_stage!(trace,"foreach rows path={path:?} name={source_var_name} written={:?} variable={:?} rows={:?}",site.written_type_span(),site.variable_span(),rows.clone().map(|(n,r)|(n,r.range_utf16,r.anchor_utf16)).collect::<Vec<_>>());
            let(n,row)=rows.next()?;if rows.next().is_some()||!used.insert(n){return None;}
            let graph=selected_graph(row,var_type,false)?;
            types.push(SelectedBodyType{path,position:TypePosition::EnhancedVariable,written:var_type.clone(),selected:graph,diamond:false});
            written_ranges.push((site.written_type_span().start(),site.written_type_span().end()));
        }
        for ((path,current),raw) in expressions.into_iter().zip(&syntax.expressions) {
            // This equality plus whole-block equality and complete path/site
            // census prevents repeated type spellings or identical subtrees
            // from donating observations to another canonical occurrence.
            type_stage!(trace,"expression raw image path={path:?} span={:?}",raw.span);
            if current!=&raw.expression{return None;}
            let mut witnesses=std::collections::BTreeMap::<&str,usize>::new();
            for role in &raw.roles {
                let mut matches=roles.iter().enumerate().filter(|(_,row)|row.role==role.role
                    &&byte_range(row.range_utf16)==Some(role.written)&&byte_range(row.anchor_utf16)==Some(role.anchor));
                type_stage!(trace,"expression role path={path:?} role={} written={:?} anchor={:?} rows={:?}",role.role,role.written,role.anchor,matches.clone().map(|(n,r)|(n,r.role.clone(),r.range_utf16,r.anchor_utf16)).collect::<Vec<_>>());
                let(n,row)=matches.next()?;if matches.next().is_some()||!used.insert(n){return None;}
                if matches!(role.role,"QUALIFIER"|"REFERENCE_QUALIFIER") {
                    let reference=role.role=="REFERENCE_QUALIFIER";
                    let original=qualifier(current,reference)?.clone();
                    let type_qualifier=row.provenance==InitializerTypeProvenance::TypeQualifier;
                    let package_qualifier=row.provenance==InitializerTypeProvenance::PackageQualifier;
                    if !type_qualifier&&!package_qualifier&&row.provenance!=InitializerTypeProvenance::ValueQualifier{return None;}
                    type_stage!(trace,"qualifier graph path={path:?} type={type_qualifier} package={package_qualifier}");
                    let selected=if type_qualifier{Some(decode_original_type_selection(&row.selected)?)}else{None};
                    qualifiers.push(SelectedQualifier{path:path.clone(),original,selected,type_qualifier,package_qualifier,reference});
                }else{
                    let index=witnesses.entry(role.role).or_default();
                    type_stage!(trace,"expression TYPE path={path:?} role={} witness={}",role.role,*index);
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
        type_stage!(trace,"leftover roles {:?}",roles.iter().enumerate().filter(|(n,_)|!used.contains(n)).map(|(n,r)|(n,r.role.clone(),r.range_utf16,r.anchor_utf16)).collect::<Vec<_>>());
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
        type_stage!(trace,"binder census raw={} observed={}",syntax.binders.len(),binders.len());
        if syntax.binders.len()!=binders.len(){return None;}
        let mut lexical_binders=BTreeMap::new();let mut used_binders=std::collections::BTreeSet::new();
        for raw in &syntax.binders {
            let rows=binders.iter().enumerate().filter(|(_,row)|
                byte_range(row.declaration_utf16)==Some(raw.declaration)&&byte_range(row.owner_utf16)==Some(raw.owner)
                    &&row.owner_kind==raw.owner_kind&&row.name==raw.name).collect::<Vec<_>>();
            let [(index,row)]=rows.as_slice()else{return None;};
            if !used_binders.insert(*index)||lexical_binders.insert(row.identity.clone(),row.name.clone()).is_some(){return None;}
        }
    #[cfg(test)] {trace.success=true;}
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
        #[cfg(test)] let mut trace=TypeTrace::new(format!("collect callable {span:?}"));
        type_stage!(trace,"raw context/scope/source/body agreement");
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
        // Catch TYPEs have a separate exact TYPE_BIND proof. Only that
        // product can cover package fragments absent from the executable AST.
        let catch_ranges=super::catch_types::ancillary_type_ranges(environment,path,member,&scope.owner).unwrap_or_default();
        if let Some(selected)=join_body(index,body,&syntax,&roles,&binders,&OriginalExecutableContext::NamedCallable(origin.clone()),&catch_ranges){selections.push(CallableBodySelection{original:member.clone(),origin:origin.clone(),selected});#[cfg(test)]{trace.success=true;}}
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
    /// Only the already admitted immutable callable can certify an empty
    /// catch normalization. This is not a current-body or TYPE permission.
    pub(super) fn certifies_zero_named_catches(&self)->bool {
        let Some((index,span,body,kind))=member_body(&self.original)else{return false;};
        if index.named_declaration_at(span,kind)!=Some(&self.origin){return false;}
        let context=OriginalExecutableContext::NamedCallable(self.origin.clone());
        if index.catch_sites.iter().any(|site|site.executable_context()==&context){return false;}
        let mut has_catch=false;
        // Same named-callable boundary as catch_types::catches: nested class
        // and lambda bodies cannot donate an enclosing callable's TYPE sites.
        crate::semantic_analysis::walk_block_stmts(body,&mut|stmt|{
            if matches!(stmt,Stmt::Try{catches,..}if !catches.is_empty()){has_catch=true;}
        });
        !has_catch
    }
    pub(super) fn matches_original(&self,member:&Member)->bool{
        // Separately reparsed units carry equal but distinct whole-unit syntax
        // indexes. These necessary header keys reject unrelated candidates
        // before their expensive context equality; they grant no authority.
        let same_header=match (&self.original,member){
            (Member::Method(raw),Member::Method(actual))=>raw.name==actual.name&&raw.span==actual.span,
            (Member::Constructor(raw),Member::Constructor(actual))=>raw.name==actual.name&&raw.span==actual.span,
            _=>false,
        };
        same_header&&self.original==*member&&member_body(member).and_then(|(index,span,_,kind)|index.named_declaration_at(span,kind))==Some(&self.origin)
    }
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
            mut_paths::sites_mut(body,&mut|path,site|{
                if let mut_paths::SiteMut::EnhancedVariable(Stmt::EnhancedFor{var_type,..})=site {
                    if let Some((written,selected))=changes.get(&(path.clone(),TypePosition::EnhancedVariable)) {
                        if var_type!=written||!used.insert((path,TypePosition::EnhancedVariable)){good=false;}else{*var_type=if mask{JavaType::Unknown("__CoveredOriginalCallableType".into())}else{selected.clone()};}
                    }
                    return;
                }
                if let mut_paths::SiteMut::Expression(expr)=site{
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
            }});
            if !good||used.len()!=changes.len()||used_q.len()!=qualifiers.len(){return None;}
        }
        *current=bound;Some(probe)
    }
}

#[cfg(test)]
#[path="callable_types/tests.rs"]
mod contracts;

// A current TYPE atom may still have its raw spelling or the independently
// selected spelling installed by an earlier finite-family pass. Mixed generic
// children are checked individually; no arbitrary rendered alias is accepted.
fn projection_image(current:&JavaType,raw:&JavaType,selected:&JavaType)->bool {
    match (current,raw,selected) {
        (JavaType::Named{name,args},JavaType::Named{name:raw,args:ra},JavaType::Named{name:chosen,args:sa})=>
            (name==raw||name==chosen)&&args.len()==ra.len()&&ra.len()==sa.len()
                &&args.iter().zip(ra).zip(sa).all(|((c,r),s)|projection_image(c,r,s)),
        (JavaType::Array(c),JavaType::Array(r),JavaType::Array(s))
        |(JavaType::Nullable(c),JavaType::Nullable(r),JavaType::Nullable(s))=>projection_image(c,r,s),
        (JavaType::Wildcard(Some(WildcardBound::Extends(c))),JavaType::Wildcard(Some(WildcardBound::Extends(r))),JavaType::Wildcard(Some(WildcardBound::Extends(s))))
        |(JavaType::Wildcard(Some(WildcardBound::Super(c))),JavaType::Wildcard(Some(WildcardBound::Super(r))),JavaType::Wildcard(Some(WildcardBound::Super(s))))=>projection_image(c,r,s),
        (JavaType::Intersection(c),JavaType::Intersection(r),JavaType::Intersection(s))=>c.len()==r.len()&&r.len()==s.len()&&c.iter().zip(r).zip(s).all(|((c,r),s)|projection_image(c,r,s)),
        _=>current==raw||current==selected,
    }
}
fn finite_family(canonical:&str)->bool {
    matches!(canonical,"java.util.HashSet"|"java.util.Properties"|"java.util.Date"|"java.net.URL"|"java.util.Random")
        ||crate::original_string_type_binding::qualified_only_throwable_nominal_families().chain(crate::original_string_type_binding::coder_value_nominal_families()).any(|name|name==canonical)
}
fn family_demand(ty:&JavaType,canonical:&str)->bool {
    match ty {JavaType::Named{name,args}=>name==canonical||Some(name.as_str())==canonical.rsplit('.').next()||args.iter().any(|t|family_demand(t,canonical)),
        JavaType::Array(t)|JavaType::Nullable(t)=>family_demand(t,canonical),
        JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>family_demand(t,canonical),
        JavaType::Intersection(ts)=>ts.iter().any(|t|family_demand(t,canonical)),_=>false}
}
fn qualifier_text(expr:&Expr)->Option<String>{match expr{Expr::Var(n,_)=>Some(n.clone()),Expr::FieldAccess(p,n,_)=>Some(format!("{}.{}",qualifier_text(p)?,n)),_=>None}}
fn qualifier_slot(expr:&mut Expr)->Option<&mut Expr>{match expr{Expr::Call{receiver:Some(r),..}|Expr::FieldAccess(r,_,_)=>Some(r.as_mut()),Expr::MethodReference{receiver:Some(r),..}=>Some(r.as_mut()),_=>None}}
fn visit_type_slots(expr:&mut Expr,mut apply:impl FnMut(TypePosition,&mut JavaType)){
    match expr{Expr::Cast{ty,..}=>apply(TypePosition::Cast,ty),Expr::InstanceOf{ty,..}=>apply(TypePosition::InstanceOf,ty),
        Expr::ArrayCreation{element_type,..}=>apply(TypePosition::ArrayElement,element_type),Expr::New{ty,..}=>apply(TypePosition::NewOwner,ty),
        Expr::ClassLiteral(ty,_)=>apply(TypePosition::ClassLiteral,ty),Expr::Call{type_args,..}=>for(i,t)in type_args.iter_mut().enumerate(){apply(TypePosition::CallWitness(i),t)},_=>{}}
}
#[derive(Clone)]
struct PlatformBodyPlan {types:BTreeMap<(BodyPath,TypePosition),(JavaType,JavaType)>,qualifiers:BTreeMap<BodyPath,(Expr,Expr)>}
impl CallableBodySelection {
    pub(super) fn rewind_declared_type(&self,current:&mut JavaType,raw:&JavaType,graph:&OriginalJavaTypeSelection,names:&std::collections::HashMap<String,Option<String>>)->bool{
        let names=names.iter().map(|(a,b)|(a.clone(),b.clone())).collect();
        let Some(selected)=initializer_types::project_body_type(raw,graph,&self.selected.lexical_binders,&names)else{return false;};
        if !projection_image(current,raw,&selected){return false;}*current=raw.clone();true
    }
    /// Header declaration TYPEs and catches are rewound by their separate
    /// products in the parent wrapper before this full current-image check.
    pub(super) fn platform_current_matches(&self,current:&Member,names:&std::collections::HashMap<String,Option<String>>)->bool{
        let names=names.iter().map(|(a,b)|(a.clone(),b.clone())).collect::<BTreeMap<_,_>>();
        let Some((index,span,_,kind))=member_body(current)else{return false;};
        if index.named_declaration_at(span,kind)!=Some(&self.origin){return false;}
        #[cfg(test)] let mut trace=TypeTrace::new(format!("current image {:?}",self.origin));
        let mut normalized=current.clone();let Some(body)=body_mut(&mut normalized)else{return false;};
        let mut seen=BTreeSet::new();let mut seen_q=BTreeSet::new();let mut good=true;
        mut_paths::sites_mut(body,&mut|path,site|{
            let mut apply=|position:TypePosition,ty:&mut JavaType|{
                let mut roles=self.selected.types.iter().filter(|r|r.path==path&&r.position==position);
                let Some(row)=roles.next()else{return;};
                let Some(selected)=initializer_types::project_body_type(&row.written,&row.selected,&self.selected.lexical_binders,&names)else{good=false;return;};
                type_stage!(trace,"TYPE projection path={path:?} position={position:?} current={ty:?} raw={:?} projected={selected:?}",row.written);
                if roles.next().is_some()||!seen.insert((path.clone(),position))||!projection_image(ty,&row.written,&selected){good=false;}else{*ty=row.written.clone();}
            };
            match site{mut_paths::SiteMut::Local(Stmt::VarDecl{ty,..})=>apply(TypePosition::Local,ty),mut_paths::SiteMut::EnhancedVariable(Stmt::EnhancedFor{var_type,..})=>apply(TypePosition::EnhancedVariable,var_type),mut_paths::SiteMut::Expression(expr)=>{
                visit_type_slots(expr,&mut apply);
                let mut rows=self.selected.qualifiers.iter().filter(|q|q.path==path&&q.type_qualifier&&!q.reference);
                if let Some(q)=rows.next(){
                    if rows.next().is_some()||!seen_q.insert(path.clone()){good=false;return;}
                    let Some(slot)=qualifier_slot(expr)else{good=false;return;};
                    let projected=match q.selected.as_ref(){
                        Some(OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,..})
                            if module=="java.base"&&finite_family(binary_name)
                                &&qualifier_text(&q.original).is_some_and(|written|written==*binary_name||Some(written.as_str())==binary_name.rsplit('.').next())=>
                            Some(Expr::Var(binary_name.clone(),q.original.value_origin().cloned().unwrap_or_default())),
                        _=>None,
                    };
                    if !exact_expr_image(slot,&q.original)&&projected.as_ref().is_none_or(|p|!exact_expr_image(slot,p)){good=false;}else{*slot=q.original.clone();}
                }
            },_=>{}}
        });
        let matches=good&&normalized==self.original&&match(member_body(&normalized),member_body(&self.original)){(Some((_,_,a,_)),Some((_,_,b,_)))=>exact_block_image(a,b),_=>false};
        type_stage!(trace,"full current image good={} member_equal={} first_stmt_difference={:?}",good,normalized==self.original,member_body(&normalized).zip(member_body(&self.original)).and_then(|((_,_,a,_),(_,_,b,_))|a.statements.iter().zip(&b.statements).position(|(a,b)|a!=b)));
        #[cfg(test)] {trace.success=matches;}
        matches
    }
    fn platform_plan(&self,names:&std::collections::HashMap<String,Option<String>>,canonical:&str)->Option<PlatformBodyPlan>{
        if !finite_family(canonical){return None;}
        let names=names.iter().map(|(a,b)|(a.clone(),b.clone())).collect::<BTreeMap<_,_>>();
        let mut plan=PlatformBodyPlan{types:BTreeMap::new(),qualifiers:BTreeMap::new()};
        for row in &self.selected.types {
            if !matches!(row.position,TypePosition::Cast|TypePosition::InstanceOf|TypePosition::EnhancedVariable)||!family_demand(&row.written,canonical){continue;}
            let selected=initializer_types::project_body_type(&row.written,&row.selected,&self.selected.lexical_binders,&names)?;
            if plan.types.insert((row.path.clone(),row.position.clone()),(row.written.clone(),selected)).is_some(){return None;}
        }
        for q in &self.selected.qualifiers {
            if !q.type_qualifier||q.reference{continue;}
            let Some(written)=qualifier_text(&q.original)else{continue;};
            if written!=canonical&&Some(written.as_str())!=canonical.rsplit('.').next(){continue;}
            // Preserve SOURCE/foreign/binder spelling: a canonical SOURCE
            // prefix can be a VALUE here. Only the exact native CLASS owner
            // is rewritten; every choice still has its own original graph.
            let selected=match q.selected.as_ref(){Some(OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,..})if binary_name==canonical&&module=="java.base"=>Expr::Var(canonical.into(),q.original.value_origin().cloned().unwrap_or_default()),Some(_)=>q.original.clone(),None=>return None};
            if plan.qualifiers.insert(q.path.clone(),(q.original.clone(),selected)).is_some(){return None;}
        }
        Some(plan)
    }
    /// Parent-only application after its separate catch/header normalization
    /// and platform_current_matches. Masks never constitute a published type.
    pub(super) fn bind_platform_after_validation(&self,current:&mut Member,names:&std::collections::HashMap<String,Option<String>>,canonical:&str)->Option<Member>{
        let plan=self.platform_plan(names,canonical)?;let mut candidate=current.clone();let mut coverage=self.original.clone();
        if !platform_masks(&mut candidate,&plan,canonical,false,false)||!platform_masks(&mut coverage,&plan,canonical,false,false){return None;}
        *current=candidate;Some(coverage)
    }
    pub(super) fn restore_platform(&self,current:&mut Member,names:&std::collections::HashMap<String,Option<String>>,canonical:&str,complete:bool)->bool{
        let Some(plan)=self.platform_plan(names,canonical)else{return false;};platform_masks(current,&plan,canonical,true,complete)
    }
}
fn type_mask(canonical:&str,path:&BodyPath,position:&TypePosition)->JavaType{JavaType::Unknown(format!("\0platform-body-type:{canonical}:{path:?}:{position:?}"))}
fn qualifier_mask(canonical:&str,path:&BodyPath,raw:&Expr)->Expr{Expr::Var(format!("\0platform-body-qualifier:{canonical}:{path:?}"),raw.value_origin().cloned().unwrap_or_default())}
fn platform_masks(member:&mut Member,plan:&PlatformBodyPlan,canonical:&str,restore:bool,complete:bool)->bool{
    let Some(body)=body_mut(member)else{return false;};let mut seen=BTreeSet::new();let mut seen_q=BTreeSet::new();let mut good=true;
    mut_paths::sites_mut(body,&mut|path,site|{
        let mut apply=|position:TypePosition,ty:&mut JavaType|if let Some((raw,selected))=plan.types.get(&(path.clone(),position.clone())){
            let mask=type_mask(canonical,&path,&position);
            if !seen.insert((path.clone(),position))||if restore{*ty!=mask}else{!projection_image(ty,raw,selected)}{good=false;}else{*ty=if restore{if complete{selected.clone()}else{crate::java_type_substitution::unproved_original_named_type()}}else{mask};}
        };
        let expr=match site {
            mut_paths::SiteMut::EnhancedVariable(Stmt::EnhancedFor{var_type,..})=>{apply(TypePosition::EnhancedVariable,var_type);return;},
            mut_paths::SiteMut::Expression(expr)=>expr,_=>return,
        };
        visit_type_slots(expr,&mut apply);
        if let Some((raw,selected))=plan.qualifiers.get(&path){
            let Some(slot)=qualifier_slot(expr)else{good=false;return;};let mask=qualifier_mask(canonical,&path,raw);
            if !seen_q.insert(path.clone())||if restore{!exact_expr_image(slot,&mask)}else{!exact_expr_image(slot,raw)&&!exact_expr_image(slot,selected)}{good=false;}else{*slot=if restore{if complete{selected.clone()}else{Expr::Unsupported{reason:"unproved original platform TYPE qualifier".into(),span:crate::diagnostics::Span::default()}}}else{mask};}
        }
    });
    good&&seen.len()==plan.types.len()&&seen_q.len()==plan.qualifiers.len()
}

#[cfg(test)]
thread_local! { static TYPE_DIAGNOSTICS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) }; }
#[cfg(test)]
pub(super) fn take_diagnostics()->Vec<String>{TYPE_DIAGNOSTICS.with(|d|std::mem::take(&mut *d.borrow_mut()))}
#[cfg(test)]
pub(super) fn note(message:String){TYPE_DIAGNOSTICS.with(|d|d.borrow_mut().push(message));}
#[cfg(test)]
struct TypeTrace { label:String,stage:String,success:bool }
#[cfg(test)]
impl TypeTrace {fn new(label:String)->Self{Self{label,stage:"entry".into(),success:false}}}
#[cfg(test)]
impl Drop for TypeTrace{fn drop(&mut self){if !self.success{note(format!("{} rejected at {}",self.label,self.stage));}}}

#[cfg(test)]
pub(super) fn test_without_callable_observation(
    environment:&VerifiedOriginalEnvironment,path:&Path,callable:(usize,usize),role:Option<&str>,
)->Option<VerifiedOriginalEnvironment>{
        let scope=environment.callable_scopes.iter().find(|row|row.source==path&&row.callable==callable)?;
        let mut damaged=environment.clone();
        if let Some(role)=role {
            let index=damaged.callable_types.iter().position(|row|row.source==path&&row.block_utf16==scope.body&&row.role==role)?;
            damaged.callable_types.remove(index);
        }else{
            let index=damaged.callable_scopes.iter().position(|row|row.source==path&&row.callable==callable)?;
            damaged.callable_scopes.remove(index);
        }
        Some(damaged)
    }
