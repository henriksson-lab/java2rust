//! Exact raw-body, source-role and IR-path join. Observations have to cover
//! every role, and every selected role names an actual slot of the exact parser
//! body. No callable declaration or current-body mutation capability is minted.
use super::*;
use crate::java_ir::{Block,Expr,InstanceInitializerDecl,JavaType,Stmt};
use paths::{BodyPath,Site};
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
pub(super) enum TypePosition { Local, Cast, InstanceOf, ArrayElement, NewOwner, ClassLiteral, CallWitness(usize), NewWitness(usize) }
#[derive(Debug,Clone,PartialEq,Eq)]
pub(super) struct SelectedBodyType {pub path:BodyPath,pub position:TypePosition,pub written:JavaType,pub selected:OriginalJavaTypeSelection,pub diamond:bool}
#[derive(Debug,Clone,PartialEq)]
pub(super) struct SelectedQualifier {pub path:BodyPath,pub original:Expr,pub selected:Option<OriginalJavaTypeSelection>,pub type_qualifier:bool,pub package_qualifier:bool,pub reference:bool}
#[derive(Debug,Clone,PartialEq)]
pub(in crate::original_java_authority) struct InitializerSelection {
    pub original:InstanceInitializerDecl,
    pub id:OriginalInitializerId,
    pub binary_owner:String,
    pub lexical_binders:BTreeMap<String,String>,
    pub types:Vec<SelectedBodyType>,
    pub qualifiers:Vec<SelectedQualifier>,
}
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
fn qualifier(expr:&Expr,reference:bool)->Option<&Expr>{match expr {
    Expr::FieldAccess(value,_, _) if !reference=>Some(value),
    Expr::Call{receiver:Some(value),..} if !reference=>Some(value),
    Expr::MethodReference{receiver:Some(value),..} if reference=>Some(value),
    _=>None,
}}
fn selected_graph(row:&OwnedInitializerType,written:&JavaType,diamond:bool)->Option<OriginalJavaTypeSelection>{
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
impl VerifiedOriginalEnvironment {
    pub(in crate::original_java_authority) fn join_initializer(&self,path:&Path,index:&OriginalSyntaxIndex,init:&InstanceInitializerDecl)->Option<InitializerSelection>{
        let id=init.original_initializer.as_deref()?;
        let scopes=self.initializer_observations(path,index)?;
        let mut matching=scopes.iter().filter(|scope|scope.original==id);
        let scope=matching.next()?;if matching.next().is_some(){return None;}
        if init.span().start()!=id.start||init.span().end()!=id.end||init.analysis_frame().original_type_context.is_some(){return None;}
        let syntax=crate::parser::original_initializer_syntax(index,(id.start,id.end))?;
        if !crate::original_java_authority::exact_block_image(&syntax.body,init.body()){return None;}
        // These are distinct callable/class scopes, not initializer TYPE
        // positions. Until their own complete body leases can be composed,
        // fail atomically rather than borrowing the surrounding block proof.
        if !syntax.child_scopes.is_empty(){return None;}
        let mut expressions=Vec::new();let mut locals=Vec::new();
        paths::sites(init.body(),&mut|path,site|match site{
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
            let mut matches=scope.roles.iter().enumerate().filter(|(_,row)|{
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
                let mut matches=scope.roles.iter().enumerate().filter(|(_,row)|row.role==role.role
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
        for (n,row) in scope.roles.iter().enumerate(){if !used.contains(&n){
            let range=byte_range(row.range_utf16)?;let anchor=byte_range(row.anchor_utf16)?;
            if row.role!="QUALIFIER"||!matches!(row.provenance,InitializerTypeProvenance::PackageQualifier|InitializerTypeProvenance::TypeQualifier)
                ||!written_ranges.iter().any(|written|written.0<=anchor.0&&anchor.1<=written.1&&written.0<=range.0&&range.1<=written.1){return None;}
            used.insert(n);
        }}
        if used.len()!=scope.roles.len(){return None;}
        // Complete bijection to actual lexical type-parameter declarations.
        // The owned identity is never reconstructed from method names or erased
        // descriptors; raw syntax only checks its exact declaration/owner span.
        if syntax.binders.len()!=scope.binders.len(){return None;}
        let mut lexical_binders=BTreeMap::new();let mut used_binders=std::collections::BTreeSet::new();
        for raw in &syntax.binders {
            let rows=scope.binders.iter().enumerate().filter(|(_,row)|
                byte_range(row.declaration_utf16)==Some(raw.declaration)&&byte_range(row.owner_utf16)==Some(raw.owner)
                    &&row.owner_kind==raw.owner_kind&&row.name==raw.name).collect::<Vec<_>>();
            let [(index,row)]=rows.as_slice()else{return None;};
            if !used_binders.insert(*index)||lexical_binders.insert(row.identity.clone(),row.name.clone()).is_some(){return None;}
        }
        Some(InitializerSelection{original:init.clone(),id:id.clone(),binary_owner:scope.scope.binary_owner.clone(),lexical_binders,types,qualifiers})
    }
}
