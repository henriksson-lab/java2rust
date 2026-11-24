//! Declared source naming parameters are a projection of an owned emitted
//! declaration view. Canonical Java matching parameters remain in the symbols.
use super::*;
use crate::original_java_authority::OriginalDeclarationId;

#[derive(Clone, PartialEq)]
struct Owner { id: OriginalDeclarationId, canonical: String, binary: String }
#[derive(Clone, PartialEq)]
struct Key { owner: Owner, member: OriginalDeclarationId, constructor: bool }
#[derive(Clone, PartialEq)]
struct Header {
    name:String, params:Vec<Param>, binders:Vec<String>, bounds:Vec<Option<JavaType>>,
    result:Option<JavaType>, throws:Vec<JavaType>, modifiers:Vec<Modifier>,
}
impl Header {
    fn params(params:&[Param])->Vec<Param>{params.iter().map(|p|{let mut p=p.clone();p.binding=None;p}).collect()}
    fn from_member(m:&Member)->Option<Self>{match m{
        Member::Method(m)=>Some(Self{name:m.name.clone(),params:Self::params(&m.params),binders:m.type_params.clone(),bounds:m.type_param_bounds.clone(),result:Some(m.return_type.clone()),throws:m.throws.clone(),modifiers:m.modifiers.clone()}),
        Member::Constructor(c)=>Some(Self{name:c.name.clone(),params:Self::params(&c.params),binders:c.type_params.clone(),bounds:c.type_param_bounds.clone(),result:None,throws:c.throws.clone(),modifiers:c.modifiers.clone()}),_=>None,
    }}
}
fn owner(ty:&TypeDecl)->Option<Owner>{let n=ty.source_names.as_ref()?;Some(Owner{id:n.original_declaration.clone()?,canonical:n.canonical.clone(),binary:n.binary.clone()})}
fn key(ty:&TypeDecl,m:&Member)->Option<Key>{
    let owner=owner(ty)?;
    let(context,span,constructor,kind)=match m{
        Member::Method(m)=>(m.original_type_context.as_ref()?,m.span,false,"method_declaration"),
        Member::Constructor(c)=>(c.original_type_context.as_ref()?,c.span,true,"constructor_declaration"),_=>return None,
    };
    if !context.valid_original_syntax(){return None}
    Some(Key{owner,member:context.named_declaration_at(span,kind)?.clone(),constructor})
}
fn visit(program:&Program,mut f:impl FnMut(&TypeDecl,&Member)){
    fn ty(t:&TypeDecl,f:&mut impl FnMut(&TypeDecl,&Member)){
        for m in &t.members {f(t,m);if let Member::Type(t)=m{ty(t,f)}}
    }
    for t in &program.types{ty(t,&mut f)}
}
/// This authority contains only real declared members in parser-owned units.
/// Compiler-inherited/native materializations never mint source member IDs.
pub(super) struct InputMembers { keys:Vec<Key>, owners:Vec<Owner> }
impl InputMembers {
    pub(super) fn capture(input:&Program,prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>)->Self{
        let mut texts=Vec::<Arc<str>>::new();
        fn sources(ty:&TypeDecl,texts:&mut Vec<Arc<str>>){
            if let Some(id)=ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()){
                let text=id.original_source_arc();if !texts.contains(&text){texts.push(text)}
            }
            for m in &ty.members{if let Member::Type(t)=m{sources(t,texts)}}
        }
        for t in &input.types{sources(t,&mut texts)}
        if texts.is_empty()||prepared.is_some_and(|p|p.namespace()!=input){return Self{keys:vec![],owners:vec![]}}
        let programs=if prepared.is_some() {
            let parsed=texts.iter().map(|t|crate::parser::parse_java_source(t)).collect::<Vec<_>>();
            if parsed.iter().any(|p|p.diagnostics.has_errors()){return Self{keys:vec![],owners:vec![]}}
            parsed.into_iter().map(|p|p.program).collect::<Vec<_>>()
        } else {
            let Some(units)=crate::original_string_type_binding::exact_raw_unit_images(input,crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) else{return Self{keys:vec![],owners:vec![]}};
            let mut programs=Vec::new();
            for source in &texts {let Some((_,program))=units.iter().find(|(text,_)|text==source) else{return Self{keys:vec![],owners:vec![]}};programs.push(program.clone());}
            programs
        };
        fn owners_in(ty:&TypeDecl,out:&mut Vec<Owner>){if let Some(o)=owner(ty){out.push(o)}for m in &ty.members{if let Member::Type(t)=m{owners_in(t,out)}}}
        let mut keys=Vec::new();let mut owners=Vec::new();for p in &programs{
            visit(p,|t,m|if let Some(k)=key(t,m){keys.push(k)});
            for t in &p.types{owners_in(t,&mut owners)}
        }
        if keys.iter().enumerate().any(|(i,k)|keys[..i].contains(k))||owners.iter().enumerate().any(|(i,o)|owners[..i].iter().any(|p|p.id==o.id)){keys.clear();owners.clear()}
        Self{keys,owners}
    }
}
#[derive(Clone)]
struct Entry { key:Key, naming:Header, semantic:Header, naming_params:Vec<Param> }
#[derive(Clone,Default)]
pub(super) struct Naming { entries:Vec<Entry> }
impl std::fmt::Debug for Naming {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("SourceAbiNaming").field("declared_members",&self.entries.len()).finish()}
}
impl Naming {
    /// Both views are outputs of the same controlled preparation. Only the
    /// semantic view received original-unit signature owner qualification.
    pub(super) fn from_views(authority:InputMembers,naming:&Program,semantic:&Program)->Self{
        let mut names=Vec::new();visit(naming,|t,m|if let(Some(k),Some(h))=(key(t,m),Header::from_member(m)){
            if authority.keys.contains(&k){names.push((k,h))}
        });
        let mut meanings=Vec::new();visit(semantic,|t,m|if let(Some(k),Some(h))=(key(t,m),Header::from_member(m)){
            if authority.keys.contains(&k){meanings.push((k,h))}
        });
        let symbols=ProgramSymbols::from_program(semantic);
        fn owned_declarations(ty:&TypeDecl,out:&mut Vec<(Owner,String)>){
            if let Some(o)=owner(ty){out.push((o,ty.name.clone()))}
            for m in &ty.members{if let Member::Type(t)=m{owned_declarations(t,out)}}
        }
        let mut declarations=Vec::new();for t in &semantic.types{owned_declarations(t,&mut declarations)}
        let mut wires=HashMap::<String,Option<String>>::new();
        for(o,wire)in &declarations{
            if !authority.owners.contains(o)||declarations.iter().filter(|(other,_)|other.id==o.id).count()!=1{continue}
            for alias in [&o.canonical,&o.binary]{
                wires.entry(alias.clone()).and_modify(|entry|if entry.as_ref()!=Some(wire){*entry=None}).or_insert_with(||Some(wire.clone()));
            }
        }
        fn project_source_owner(naming:&mut JavaType,semantic:&JavaType,wires:&HashMap<String,Option<String>>,binders:&HashSet<String>){
            match(naming,semantic){
                (JavaType::Named{name,args},JavaType::Named{name:source,args:source_args})=>{
                    if !binders.contains(source)&&let Some(Some(wire))=wires.get(source){*name=wire.clone();}
                    for(a,b)in args.iter_mut().zip(source_args){project_source_owner(a,b,wires,binders)}
                }
                (JavaType::Array(a),JavaType::Array(b))|(JavaType::Nullable(a),JavaType::Nullable(b))=>project_source_owner(a,b,wires,binders),
                (JavaType::Wildcard(Some(WildcardBound::Extends(a))),JavaType::Wildcard(Some(WildcardBound::Extends(b))))
                |(JavaType::Wildcard(Some(WildcardBound::Super(a))),JavaType::Wildcard(Some(WildcardBound::Super(b))))=>project_source_owner(a,b,wires,binders),
                (JavaType::Intersection(a),JavaType::Intersection(b))=>for(a,b)in a.iter_mut().zip(b){project_source_owner(a,b,wires,binders)},_=>{},
            }
        }
        let mut entries=Vec::new();
        for(k,naming)in &names{
            if names.iter().filter(|(candidate,_)|candidate==k).count()!=1{continue}
            let mut found=meanings.iter().filter(|(candidate,_)|candidate==k);
            let Some((_,semantic))=found.next()else{continue};if found.next().is_some(){continue}
            // Signature qualification preserves declaration shape. This is a
            // naming projection, never permission to change Java applicability.
            if naming.name!=semantic.name||naming.params.len()!=semantic.params.len()
                ||naming.binders!=semantic.binders||naming.modifiers!=semantic.modifiers
                ||naming.params.iter().zip(&semantic.params).any(|(a,b)|a.name!=b.name||a.is_varargs!=b.is_varargs){continue}
            // A Java override can write the very same source owner as Value
            // or p.Value. Both name the one current physical declaration; do
            // not let parameter spelling invent different override ABI names.
            // Native spelling and declared binder identities remain untouched.
            let mut binders=semantic.binders.iter().cloned().collect::<HashSet<_>>();
            binders.extend(symbols.erasure_bounds_for_type(symbols.source_type_name(&k.owner.canonical)).into_keys());
            let mut naming_params=naming.params.clone();
            for(a,b)in naming_params.iter_mut().zip(&semantic.params){project_source_owner(&mut a.ty,&b.ty,&wires,&binders)}
            entries.push(Entry{key:k.clone(),naming:naming.clone(),semantic:semantic.clone(),naming_params});
        }
        Self{entries}
    }
    /// Per-emission programs may contain a genuine subset of the batch, but
    /// copying the same physical declaration twice cannot mint two leases.
    pub(super) fn for_program(&self,program:&Program)->Self {
        fn collect(ty:&TypeDecl,out:&mut Vec<OriginalDeclarationId>){
            if let Some(owner)=owner(ty){out.push(owner.id)}
            for m in &ty.members{if let Member::Type(t)=m{collect(t,out)}}
        }
        let mut owners=Vec::new();for t in &program.types{collect(t,&mut owners)}
        Self{entries:self.entries.iter().filter(|e|owners.iter().filter(|id|**id==e.key.owner.id).count()==1).cloned().collect()}
    }
    /// The complete current header must be one of the two actual controlled
    /// views. A copied ID, changed binder/arity/kind or duplicate member cannot
    /// select naming parameters just by retaining its span.
    pub(super) fn params_for_type(&self,ty:&TypeDecl)->Vec<Option<Vec<Param>>>{
        let keys=ty.members.iter().map(|m|key(ty,m)).collect::<Vec<_>>();
        ty.members.iter().enumerate().map(|(i,m)|{
            let k=keys[i].as_ref()?;
            if keys.iter().filter(|other|other.as_ref()==Some(k)).count()!=1{return None}
            let h=Header::from_member(m)?;
            let mut entries=self.entries.iter().filter(|e|&e.key==k);
            let entry=entries.next()?;if entries.next().is_some(){return None}
            (h==entry.naming||h==entry.semantic).then(||entry.naming_params.clone())
        }).collect()
    }
}
