//! Declaration signature imports belong to the original member's unit, not the
//! merged support program or the call site's imports. Capture before rewrites.
use super::*;
use std::sync::Arc;
use crate::original_string_type_binding::{MemberTypePosition, OwnedClassTypeMask, TypeTransportStep};

/// Type names proved in the original constructor's declaration scope.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FormalTypeAtoms {
    canonical: Option<String>,
    source: Option<SourceFormalOwner>,
    children: Vec<(TypeTransportStep, FormalTypeAtoms)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceFormalOwner {
    canonical: String,
    enclosing: Vec<crate::original_java_authority::OriginalDeclarationId>,
}

impl SourceFormalOwner {
    fn new(canonical: &str, symbols: &ProgramSymbols) -> Option<Self> {
        let owner = symbols.current_original_type_owner(canonical)?;
        let enclosing = constructor_owner_frame(symbols, owner)?
            .into_iter()
            .map(|frame| frame.original)
            .collect();
        Some(Self { canonical: canonical.to_owned(), enclosing })
    }

    fn is_current(&self, name: &str, symbols: &ProgramSymbols) -> bool {
        self.canonical == name && Self::new(name, symbols).as_ref() == Some(self)
    }
}

impl FormalTypeAtoms {
    fn capture(value:&JavaType,mask:Option<&OwnedClassTypeMask>)->Self {
        let canonical=mask.and_then(|m|m.canonical_class_name(value)).map(str::to_owned);
        let slots:Vec<(TypeTransportStep,&JavaType)>=match value {
            JavaType::Named{args,..}=>args.iter().enumerate().map(|(i,t)|(TypeTransportStep::Argument(i),t)).collect(),
            JavaType::Array(t)=>vec![(TypeTransportStep::Array,t)],
            JavaType::Nullable(t)=>vec![(TypeTransportStep::Nullable,t)],
            JavaType::Wildcard(Some(WildcardBound::Extends(t)))=>vec![(TypeTransportStep::WildcardExtends,t)],
            JavaType::Wildcard(Some(WildcardBound::Super(t)))=>vec![(TypeTransportStep::WildcardSuper,t)],
            JavaType::Intersection(ts)=>ts.iter().enumerate().map(|(i,t)|(TypeTransportStep::Intersection(i),t)).collect(),
            _=>vec![],
        };
        let children=slots.into_iter().map(|(step,t)|(step,Self::capture(t,mask.and_then(|m|m.child(step))))).collect();
        Self{canonical,source:None,children}
    }
    fn is_empty(&self)->bool {
        self.canonical.is_none() && self.source.is_none() && self.children.iter().all(|(_, child)| child.is_empty())
    }
    pub(super) fn preserves(&self,value:&JavaType,symbols:&ProgramSymbols)->bool {
        matches!(value,JavaType::Named{name,..} if self.canonical.as_ref()==Some(name)
            || self.source.as_ref().is_some_and(|source| source.is_current(name, symbols)))
    }
    pub(super) fn child(&self,step:TypeTransportStep)->Option<&Self>{self.children.iter().find(|(key,_)|*key==step).map(|(_,value)|value)}
    fn child_mut<'a>(atoms: &'a mut Option<&mut Self>, step: TypeTransportStep) -> Option<&'a mut Self> {
        atoms.as_deref_mut()?.children.iter_mut().find(|(key, _)| *key == step).map(|(_, child)| child)
    }
}
struct QualifiedConstructorAtoms {
    owner: crate::java_ir::SourceTypeNames,
    context: Arc<crate::original_java_authority::OriginalSyntaxIndex>,
    span: crate::diagnostics::Span,
    atoms: Vec<FormalTypeAtoms>,
}
#[derive(Default)]
pub(super) struct ConstructorTransports { rows:Vec<QualifiedConstructorAtoms> }
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct ConstructorFormalReceipt {
    expected: Box<ConstructorSymbol>,
    owner_frame: Vec<ConstructorOwnerFrame>,
    atoms: Vec<FormalTypeAtoms>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct ConstructorOwnerFrame {
    owner:String,
    original:crate::original_java_authority::OriginalDeclarationId,
    kind:TypeKind,
    parameters:Vec<String>,
    bounds:Vec<Option<JavaType>>,
    parent:Option<JavaType>,
    interfaces:Vec<JavaType>,
    modifiers:Vec<Modifier>,
    outer:Option<String>,
    members:std::collections::BTreeMap<String,Option<String>>,
}
fn constructor_owner_frame(symbols:&ProgramSymbols,owner:&str)->Option<Vec<ConstructorOwnerFrame>>{
    // Dots in a physical root may delimit its package. Only an authenticated
    // SOURCE enclosing TYPE edge contributes a lexical owner to this receipt.
    let mut owner=symbols.source_type_name(owner).to_owned();
    let mut seen=HashSet::new();let mut frames=Vec::new();
    loop {
        if !seen.insert(owner.clone()){return None}
        let original=symbols.current_unique_original_owner(&owner)?.clone();
        let outer=symbols.outer_by_type.get(&owner).cloned();
        if let Some(parent)=&outer {
            if !original.is_direct_type_child_of(symbols.current_unique_original_owner(parent)?){return None}
        }
        frames.push(ConstructorOwnerFrame{
        original,
        kind:*symbols.kind_by_type.get(&owner)?,
        parameters:symbols.type_params_by_type.get(&owner)?.clone(),
        bounds:symbols.type_param_bounds_by_type.get(&owner)?.clone(),
        parent:symbols.extends_type_by_type.get(&owner).cloned(),
        interfaces:symbols.implements_type_by_type.get(&owner).cloned().unwrap_or_default(),
        modifiers:symbols.declaration_modifiers_by_type.get(&owner)?.clone(),
        outer:outer.clone(),
        members:symbols.member_type_bindings(&owner),owner,
        });
        let Some(parent)=outer else{break};owner=parent;
    }
    Some(frames)
}
impl ConstructorFormalReceipt {
    pub(super) fn atoms_for(&self,constructor:&ConstructorSymbol,index:usize,symbols:&ProgramSymbols)->Option<&FormalTypeAtoms>{
        let mut current=constructor.clone();current.formal_receipt=None;
        (current==*self.expected&&constructor_owner_frame(symbols,&constructor.declaring_type).as_ref()==Some(&self.owner_frame)).then(||self.atoms.get(index)).flatten()
    }
}
impl ConstructorTransports {
    pub(super) fn install(self,program:&Program,symbols:&mut ProgramSymbols){
        fn visit<'a>(ty:&'a TypeDecl,outer:Option<&'a TypeDecl>,out:&mut Vec<(&'a TypeDecl,Option<&'a TypeDecl>)>){
            out.push((ty,outer));for m in &ty.members{if let Member::Type(child)=m{visit(child,Some(ty),out)}}
        }
        let mut owners=Vec::new();for ty in &program.types{visit(ty,None,&mut owners)}
        for row in self.rows {
            let matching=owners.iter().filter(|(ty,_)|ty.source_names.as_ref()==Some(&row.owner)).collect::<Vec<_>>();
            let [(ty,outer)]=matching.as_slice() else{continue};
            if symbols.current_unique_original_owner(&ty.name)!=row.owner.original_declaration.as_ref(){continue}
            let members=owners.iter().flat_map(|(ty,_)|&ty.members).filter_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None})
                .filter(|c|c.span==row.span&&c.original_type_context.as_ref()==Some(&row.context)).collect::<Vec<_>>();
            let [member]=members.as_slice() else{continue};
            if !ty.members.iter().any(|m|matches!(m,Member::Constructor(c) if c==*member)){continue}
            let expected=collect_constructor_symbols(ty,*outer).into_iter().filter(|c|c.params==member.params&&c.type_params==member.type_params&&c.rust_name==member.rust_name.as_deref().unwrap_or("new")).collect::<Vec<_>>();
            let [expected]=expected.as_slice() else{continue};
            let Some(owner_frame)=constructor_owner_frame(symbols,&ty.name)else{continue};
            let Some(candidates)=symbols.constructors_by_type.get_mut(&ty.name)else{continue};
            if candidates.iter().filter(|c|*c==expected).count()!=1{continue}
            let candidate=candidates.iter_mut().find(|c|*c==expected).unwrap();
            candidate.formal_receipt=Some(ConstructorFormalReceipt{expected:Box::new(expected.clone()),owner_frame,atoms:row.atoms});
        }
    }
}

fn type_header(decl:&TypeDecl)->TypeDecl {
    let mut header=decl.clone();header.members.clear();header.static_init_blocks.clear();header
}
struct OwnedMemberTypes {
    headers: Vec<TypeDecl>,
    unit: usize,
    owner: TypeDecl,
    member: Member,
    // Return is slot zero; parameters follow. Constructors have no return slot.
    types: Vec<Option<OwnedClassTypeMask>>,
}
#[derive(Default)]
pub(super) struct MemberScopes {
    units: Vec<(Arc<str>,Vec<crate::java_ir::ImportDecl>,String)>,
    members: HashSet<(usize,usize,usize,bool)>,
    owned_types: Vec<OwnedMemberTypes>,
}
impl MemberScopes {
    pub(super) fn capture(input:&Program,prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>)->Self {
        let mut sources=Vec::<Arc<str>>::new();
        fn sources_for(ty:&TypeDecl,out:&mut Vec<Arc<str>>){
            if let Some(id)=ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()){
                let source=id.original_source_arc();if !out.contains(&source){out.push(source)}
            }
            for m in &ty.members{if let Member::Type(t)=m{sources_for(t,out)}}
        }
        for ty in &input.types{sources_for(ty,&mut sources)}
        if sources.is_empty(){return Self::default()}
        let programs=if prepared.is_some() {
            let parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
            if parsed.iter().any(|p|p.diagnostics.has_errors()){return Self::default()}
            if prepared.is_some_and(|p|input!=p.namespace()){return Self::default()}
            parsed.into_iter().map(|p|p.program).collect::<Vec<_>>()
        } else {
            let Some(units)=crate::original_string_type_binding::exact_raw_unit_images(input,crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) else{return Self::default()};
            let mut programs=Vec::new();
            for source in &sources {let Some((_,program))=units.iter().find(|(text,_)|text==source) else{return Self::default()};programs.push(program.clone());}
            programs
        };
        let mut out=Self{units:sources.into_iter().zip(programs.iter()).map(|(source,p)|(source,p.imports.clone(),p.package.clone().unwrap_or_default())).collect(),members:HashSet::new(),owned_types:Vec::new()};
        fn record(ty:&TypeDecl,unit:usize,out:&mut MemberScopes){
            for member in &ty.members{match member{
                Member::Method(m)=>{out.members.insert((unit,m.span.start(),m.span.end(),false));if let Some(body)=&m.body{locals(body,unit,out)}},
                Member::Constructor(c)=>{out.members.insert((unit,c.span.start(),c.span.end(),true));if let Some(body)=&c.body{locals(body,unit,out)}},
                Member::Type(t)=>record(t,unit,out),_=>{},
            }}
        }
        fn locals(body:&Block,unit:usize,out:&mut MemberScopes){
            crate::semantic_analysis::walk_block_stmts(body,&mut |s|if let Stmt::LocalType(t)=s{record(t,unit,out)});
        }
        for(unit,p)in programs.iter().enumerate(){
            for ty in &p.types{record(ty,unit,&mut out)}
            crate::semantic_analysis::walk_program_exprs(p,&mut |expr|if let Expr::New{body:Some(members),..}=expr{
                for m in members{match m{Member::Method(m)=>{out.members.insert((unit,m.span.start(),m.span.end(),false));},Member::Type(t)=>record(t,unit,&mut out),_=>{}}}
            });
        }
        // The prepared receipt proves original CLASS selections at each exact
        // slot. Retain these before any namespace pass; a spelling alone never
        // bypasses the lexical SOURCE ambiguity checks below.
        if let Some(transport)=prepared.and_then(|prepared|prepared.member_type_transport_scope(input)) {
            fn retain(owner:&TypeDecl,transport:&crate::original_string_type_binding::PreparedMemberTypeTransportScope<'_>,ancestors:&[TypeDecl],out:&mut MemberScopes){
                let mut headers=ancestors.to_vec();headers.push(type_header(owner));
                for member in &owner.members {
                    let (context,span,constructor,positions)=match member {
                        Member::Method(m)=>(m.original_type_context.as_ref(),m.span,false,
                            std::iter::once((MemberTypePosition::MethodReturn,&m.return_type))
                                .chain(m.params.iter().enumerate().map(|(i,p)|(MemberTypePosition::MethodParameter(i),&p.ty))).collect::<Vec<_>>()),
                        Member::Constructor(c)=>(c.original_type_context.as_ref(),c.span,true,
                            c.params.iter().enumerate().map(|(i,p)|(MemberTypePosition::ConstructorParameter(i),&p.ty)).collect()),
                        Member::Type(t)=>{retain(t,transport,&headers,out);continue},
                        _=>continue,
                    };
                    if let Some(unit)=out.unit_for(context,span,constructor) {
                        let types=positions.into_iter().map(|(position,current)|
                            transport.member_type_transport(owner,member,position,current)).collect();
                        out.owned_types.push(OwnedMemberTypes{unit,headers:headers.clone(),owner:type_header(owner),member:member.clone(),types});
                    }
                }
            }
            for owner in &input.types {retain(owner,&transport,&[],&mut out)}
        }
        out
    }
    fn member_site(&self,member:&Member)->Option<(usize,usize,usize,bool)> {
        let (context,span,constructor)=match member {
            Member::Method(m)=>(m.original_type_context.as_ref(),m.span,false),
            Member::Constructor(c)=>(c.original_type_context.as_ref(),c.span,true),
            _=>return None,
        };
        Some((self.unit_for(context,span,constructor)?,span.start(),span.end(),constructor))
    }
    fn owned_types_for(&self,unit:usize,owner:&TypeDecl,member:&Member,headers:&[TypeDecl],unique_owners:&[TypeDecl],unique_members:&HashSet<(usize,usize,usize,bool)>)->Option<&[Option<OwnedClassTypeMask>]> {
        if !unique_members.contains(&self.member_site(member)?) {return None;}
        let mut matches=self.owned_types.iter().filter(|saved|saved.unit==unit && saved.headers==headers && saved.owner.name==owner.name && saved.owner.span==owner.span && saved.owner.source_names==owner.source_names && &saved.member==member && unique_owners.iter().any(|o|o.name==owner.name && o.span==owner.span && o.source_names==owner.source_names));
        let saved=matches.next()?;
        // Duplicate or moved members cannot borrow another declaration's proof.
        matches.next().is_none().then_some(saved.types.as_slice())
    }
    fn unit_for(&self,context:Option<&Arc<crate::original_java_authority::OriginalSyntaxIndex>>,span:crate::diagnostics::Span,constructor:bool)->Option<usize>{
        let context=context?;if !context.valid_original_syntax(){return None}
        let unit=self.units.iter().position(|(source,_,_)|source.as_ref()==context.original_source_text())?;
        self.members.contains(&(unit,span.start(),span.end(),constructor)).then_some(unit)
    }
    fn aliases(&self,unit:usize,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>)->HashMap<String,String>{
        let mut values=HashMap::<String,Option<String>>::new();
        for import in &self.units[unit].1 {
            if import.is_static||import.is_wildcard||symbols.source_type_kind(&import.path).is_none(){continue}
            let name=import.path.rsplit('.').next().unwrap().to_string();let physical=symbols.source_type_name(&import.path);
            let Some(Some(target))=canonical.get(physical)else{continue};let target=target.clone();
            values.entry(name).and_modify(|old|{if old.as_ref()!=Some(&target){*old=None}}).or_insert(Some(target));
        }
        // Single imports have precedence even when their external owner is
        // absent from the source namespace. Never let a same-package source
        // leaf capture an explicitly imported native or external declaration.
        let explicit=self.units[unit].1.iter().filter(|i|!i.is_static&&!i.is_wildcard)
            .filter_map(|i|i.path.rsplit('.').next()).collect::<HashSet<_>>();
        for ((package,leaf),physical) in &symbols.top_level_by_package {
            if package!=&self.units[unit].2||explicit.contains(leaf.as_str()){continue}
            let Some(physical)=physical else{continue};
            let Some(Some(target))=canonical.get(physical)else{continue};
            values.entry(leaf.clone()).or_insert_with(||Some(target.clone()));
        }
        values.into_iter().filter_map(|(n,t)|t.map(|t|(n,t))).collect()
    }
    pub(super) fn qualify(&self,program:&mut Program)->ConstructorTransports{
        if self.units.is_empty(){return ConstructorTransports::default()}
        // A copied owner origin cannot borrow a retained member's CLASS mask.
        fn owners(scopes:&MemberScopes,decl:&TypeDecl,out:&mut Vec<TypeDecl>,sites:&mut HashMap<(usize,usize,usize,bool),usize>){
            out.push(type_header(decl));
            for member in &decl.members {
                if let Some(site)=scopes.member_site(member){*sites.entry(site).or_default()+=1;}
                if let Member::Type(child)=member{owners(scopes,child,out,sites)}
            }
        }
        let mut current_owners=Vec::new();let mut member_counts=HashMap::new();
        for decl in &program.types{owners(self,decl,&mut current_owners,&mut member_counts)}
        let unique_members=member_counts.into_iter().filter_map(|(site,count)|(count==1).then_some(site)).collect::<HashSet<_>>();
        let unique_owners=current_owners.iter().filter(|owner|{
            let Some(id)=owner.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()) else{return false};
            current_owners.iter().filter(|other|other.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())==Some(id)).count()==1
        }).cloned().collect::<Vec<_>>();
        // Build only the declaration namespace on a copy. The real signature
        // slots are qualified BEFORE the broad nested-name pass, retaining a
        // canonical owner so peers a.Outer/b.Outer cannot capture Outer.Item.
        let mut namespace=program.clone();qualify_nested_type_names(&mut namespace);
        let symbols=ProgramSymbols::from_program(&namespace);
        let mut canonical=HashMap::<String,Option<String>>::new();
        let mut source_binaries=HashMap::<String,Option<crate::java_ir::SourceTypeNames>>::new();
        fn names(
            ty:&TypeDecl, symbols:&ProgramSymbols, out:&mut HashMap<String,Option<String>>,
            source_binaries:&mut HashMap<String,Option<crate::java_ir::SourceTypeNames>>,
        ){
            if let Some(names)=&ty.source_names {
                let value=names.canonical.clone();
                out.entry(ty.name.clone()).and_modify(|old|if old.as_ref()!=Some(&value){*old=None}).or_insert(Some(value));
                if !symbols.outer_by_type.contains_key(&ty.name)
                    && names.original_declaration.as_ref().is_some_and(|id|
                        symbols.current_unique_original_owner(&ty.name) == Some(id))
                {
                    source_binaries.entry(names.binary.clone())
                        .and_modify(|old| *old=None)
                        .or_insert(Some(names.clone()));
                }
            }
            for m in &ty.members{if let Member::Type(t)=m{names(t,symbols,out,source_binaries)}}
        }
        for declaration in &namespace.types{
            names(declaration,&symbols,&mut canonical,&mut source_binaries);
        }
        // Unlike a missing name, an ambiguous nearest member must block import
        // fallback. Keep the original identity index's tombstones for this query.
        let identities=source_type_identity_aliases(&namespace);
        fn lexical(name:&str,owner:&str,symbols:&ProgramSymbols,identities:&SourceTypeIdentityAliases)->Option<Option<String>>{
            let mut parts=name.split('.');let first=parts.next()?;
            for scope in symbols.lexical_type_scope(owner){
                let selected=if let Some(member)=symbols.raw_member_types.get(&scope).and_then(|members|members.get(first)){
                    Some(member.clone())
                }else if identities.unknown_inherited.contains(&scope){
                    Some(None)
                }else if let Some(member)=identities.member_bindings.get(&scope).and_then(|members|members.get(first)){
                    Some(member.clone())
                }else if symbols.original_declarations_by_type.get(&scope).is_some_and(|id|id.original_name()==first){
                    Some(Some(scope.clone()))
                }else{None};
                if let Some(selected)=selected{
                    let Some(mut selected)=selected else{return Some(None)};
                    if symbols.current_original_type_owner(&selected).is_none(){return Some(None)}
                    for part in parts{
                        let Some(member)=symbols.member_type_owner(&selected,part)else{return Some(None)};
                        if symbols.current_original_type_owner(&member).is_none(){return Some(None)}
                        selected=member;
                    }
                    return Some(Some(selected));
                }
            }
            None
        }
        fn ty(value:&mut JavaType,mask:Option<&OwnedClassTypeMask>,owner:&str,binders:&[String],aliases:&HashMap<String,String>,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>,source_binaries:&HashMap<String,Option<crate::java_ir::SourceTypeNames>>,identities:&SourceTypeIdentityAliases,mut formal_atoms:Option<&mut FormalTypeAtoms>){
            let selected_source=mask.and_then(|mask|mask.source_target(value));
            let canonical_name=if let Some(saved)=selected_source {
                let current=source_binaries.get(&saved.binary).and_then(Option::as_ref);
                if current != Some(saved) {
                    *value=JavaType::Unknown(format!("unproved original SOURCE type {}",saved.binary));
                    return;
                }
                Some(saved.canonical.clone())
            } else {
                mask.and_then(|mask|mask.canonical_class_name(value)).map(str::to_owned)
            };
            let preserved=canonical_name.is_some();
            match value {
                JavaType::Named{name,args}=>{
                    if let Some(canonical)=canonical_name {*name=canonical;}
                    let first=name.split('.').next().unwrap_or(name).to_string();
                    let mut current=Some(owner);let mut binder=binders.iter().any(|b|b==&first);
                    while let Some(scope)=current {
                        binder|=symbols.type_params_for(scope).is_some_and(|ps|ps.contains(&first));
                        current=symbols.outer_by_type.get(scope).map(String::as_str);
                    }
                    if !binder && !preserved{
                        match lexical(name,owner,symbols,identities){
                            Some(Some(selected))=>{
                                if let Some(Some(selected))=canonical.get(&selected){
                                    if let Some(atoms) = formal_atoms.as_deref_mut() {
                                        // Keep this lexical selection tied to its exact SOURCE
                                        // declaration. Its qualified prefix is not a new lookup.
                                        atoms.source = SourceFormalOwner::new(selected, symbols);
                                    }
                                    *name=selected.clone();
                                }
                                else{*value=JavaType::Unknown(format!("unproved lexical SOURCE type {owner}::{name}"));return;}
                            }
                            Some(None)=>{*value=JavaType::Unknown(format!("ambiguous lexical SOURCE type {owner}::{name}"));return;}
                            None=>if let Some(import)=aliases.get(&first){
                                let candidate=format!("{}{}",import,&name[first.len()..]);
                                if symbols.source_type_kind(&candidate).is_some(){*name=candidate;}
                            },
                        }
                    }
                    for (i,arg) in args.iter_mut().enumerate(){
                        let step=TypeTransportStep::Argument(i);
                        ty(arg,mask.and_then(|m|m.child(step)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,step));
                    }
                }
                JavaType::Array(t)=>ty(t,mask.and_then(|m|m.child(TypeTransportStep::Array)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,TypeTransportStep::Array)),
                JavaType::Nullable(t)=>ty(t,mask.and_then(|m|m.child(TypeTransportStep::Nullable)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,TypeTransportStep::Nullable)),
                JavaType::Wildcard(Some(WildcardBound::Extends(t)))=>ty(t,mask.and_then(|m|m.child(TypeTransportStep::WildcardExtends)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,TypeTransportStep::WildcardExtends)),
                JavaType::Wildcard(Some(WildcardBound::Super(t)))=>ty(t,mask.and_then(|m|m.child(TypeTransportStep::WildcardSuper)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,TypeTransportStep::WildcardSuper)),
                JavaType::Intersection(ts)=>for (i,t) in ts.iter_mut().enumerate(){
                    let step=TypeTransportStep::Intersection(i);
                    ty(t,mask.and_then(|m|m.child(step)),owner,binders,aliases,symbols,canonical,source_binaries,identities,FormalTypeAtoms::child_mut(&mut formal_atoms,step));
                },_=>{},
            }
        }
        fn walk(decl:&mut TypeDecl,scopes:&MemberScopes,ancestors:&[TypeDecl],unique_owners:&[TypeDecl],unique_members:&HashSet<(usize,usize,usize,bool)>,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>,source_binaries:&HashMap<String,Option<crate::java_ir::SourceTypeNames>>,identities:&SourceTypeIdentityAliases,transports:&mut ConstructorTransports){
            let owner=decl.source_names.as_ref().map(|n|symbols.source_type_name(&n.canonical).to_string()).unwrap_or_else(||decl.name.clone());
            let original_owner=decl.clone();
            let mut headers=ancestors.to_vec();headers.push(type_header(&original_owner));
            for member in &mut decl.members{
                let saved=match &*member {
                    Member::Method(m)=>scopes.unit_for(m.original_type_context.as_ref(),m.span,false).and_then(|u|scopes.owned_types_for(u,&original_owner,member,&headers,unique_owners,unique_members)),
                    Member::Constructor(c)=>scopes.unit_for(c.original_type_context.as_ref(),c.span,true).and_then(|u|scopes.owned_types_for(u,&original_owner,member,&headers,unique_owners,unique_members)),
                    _=>None,
                };
                match member{
                Member::Method(m)=>if let Some(unit)=scopes.unit_for(m.original_type_context.as_ref(),m.span,false){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    ty(&mut m.return_type,saved.and_then(|s|s.first()).and_then(Option::as_ref),&owner,&m.type_params,&aliases,symbols,canonical,source_binaries,identities,None);
                    for (i,p) in m.params.iter_mut().enumerate(){ty(&mut p.ty,saved.and_then(|s|s.get(i+1)).and_then(Option::as_ref),&owner,&m.type_params,&aliases,symbols,canonical,source_binaries,identities,None)}
                    for b in m.type_param_bounds.iter_mut().flatten(){ty(b,None,&owner,&m.type_params,&aliases,symbols,canonical,source_binaries,identities,None)}
                },
                Member::Constructor(c)=>if let Some(unit)=scopes.unit_for(c.original_type_context.as_ref(),c.span,true){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    let mut atoms=Vec::with_capacity(c.params.len());
                    for (i,p) in c.params.iter_mut().enumerate(){
                        let mask=saved.and_then(|s|s.get(i)).and_then(Option::as_ref);
                        let mut param_atoms=FormalTypeAtoms::capture(&p.ty,mask);
                        ty(&mut p.ty,mask,&owner,&c.type_params,&aliases,symbols,canonical,source_binaries,identities,saved.map(|_| &mut param_atoms));
                        atoms.push(param_atoms);
                    }
                    for b in c.type_param_bounds.iter_mut().flatten(){ty(b,None,&owner,&c.type_params,&aliases,symbols,canonical,source_binaries,identities,None)}
                    if atoms.iter().any(|a|!a.is_empty())&&let (Some(owner),Some(context))=(&decl.source_names,&c.original_type_context){
                        transports.rows.push(QualifiedConstructorAtoms{owner:owner.clone(),context:context.clone(),span:c.span,atoms});
                    }
                },
                Member::Type(t)=>walk(t,scopes,&headers,unique_owners,unique_members,symbols,canonical,source_binaries,identities,transports),_=>{},
            }}
        }
        let mut transports=ConstructorTransports::default();
        for declaration in &mut program.types{walk(declaration,self,&[],&unique_owners,&unique_members,&symbols,&canonical,&source_binaries,&identities,&mut transports)}
        transports
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_string_type_binding::{bind_raw_units_with_receipt,PreparedNamespaceMerge};
    fn raw(sources:&[&str])->Program {
        let mut parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|p|!p.diagnostics.has_errors()));
        let mut result=parsed.remove(0).program;
        for p in parsed{crate::merge_program_context(&mut result,p.program)}result
    }
    fn prepared(sources:&[&str])->std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>{
        let mut parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        let receipt={let mut units=parsed.iter_mut().zip(sources).map(|(p,s)|(&mut p.program,*s)).collect::<Vec<_>>();bind_raw_units_with_receipt(&mut units).unwrap()};
        let scopes=crate::scoped_type_parameters::original_scopes_for_programs(&parsed.iter().map(|p|&p.program).collect::<Vec<_>>());
        let mut names=std::collections::BTreeSet::new();if let Ok(scopes)=&scopes{scopes.reserve_identifiers(&mut names);}
        for(p,s)in parsed.iter_mut().zip(sources){
            let pending=crate::prepare_program_after_parse_with_scopes(&mut p.program,s,&scopes,&mut names);
            assert!(pending.is_empty(),"actual complete-census preparation: {pending:?}");
        }
        {
            let mut units=parsed.iter_mut().map(|p|&mut p.program).collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units{assert!(binders.normalize(unit).is_empty());}
            crate::resolve::normalize_native_optional_units(&mut units);
        }
        let mut namespace=Program::default();for p in &parsed{crate::merge_program_context(&mut namespace,p.program.clone())}
        let inputs=parsed.iter().map(|p|&p.program).collect::<Vec<_>>();
        receipt.seal_prepared(&namespace,&inputs,PreparedNamespaceMerge::Empty).unwrap()
    }
    fn check(program:&Program,prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>,expected:&str){
        let scopes=MemberScopes::capture(program,prepared);assert!(!scopes.units.is_empty(),"original input authority");
        let mut current=program.clone();scopes.qualify(&mut current);qualify_nested_type_names(&mut current);
        let symbols=ProgramSymbols::from_program(&current);
        let host=current.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="client.Host")).unwrap();
        let method=host.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        for value in [&method.return_type,&method.params[0].ty]{
            let JavaType::Named{name,..}=value else{panic!("source signature {value:?}")};
            assert_eq!(symbols.source_type_name(name),symbols.source_type_name(expected),"actual canonical source identity: {name}");
        }
    }
    #[test]
    fn signature_imports_original_a170_raw_and_prepared_owner_identity(){
        let cases=[
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/a/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/b/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/client/Host.java")],"a.Outer.Item"),
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/a/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/b/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/client/Host.java")],"a.Outer.Item"),
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/a/Container.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/client/Container.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/client/Host.java")],"client.Container"),
        ];
        for(sources,expected)in cases{
            check(&raw(&sources),None,expected);
            let saved=prepared(&sources);check(saved.namespace(),Some(&saved),expected);
        }
    }
    #[test]
    fn signature_imports_prepared_mismatch_and_stale_legacy_have_no_authority(){
        let sources=["package a; public class Item {}","package client; import a.Item; class Host {Item f(Item x){return x;}}"];
        let saved=prepared(&sources);let mut stale=saved.namespace().clone();stale.imports.clear();
        assert!(MemberScopes::capture(&stale,Some(&saved)).units.is_empty());
        // An otherwise valid legacy input must not be used to downgrade a
        // mismatched explicit prepared receipt.
        let other=raw(&["package a; public class Item {int value;}",sources[1]]);
        assert_ne!(&other,saved.namespace());
        assert!(MemberScopes::capture(&other,Some(&saved)).units.is_empty());
        let mut stale=raw(&sources);stale.imports.clear();assert!(MemberScopes::capture(&stale,None).units.is_empty());
    }
    #[test]
    fn signature_imports_external_single_import_blocks_same_package_leaf(){
        let sources=["package client; class List {}","package client; import java.util.List; class Host {List f(List x){return x;}}"];
        let mut program=raw(&sources);let scopes=MemberScopes::capture(&program,None);scopes.qualify(&mut program);
        let host=program.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="client.Host")).unwrap();
        let method=host.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        assert!(!matches!(&method.params[0].ty,JavaType::Named{name,..}if name=="client.List"));
    }
    fn scoped_symbols(sources:&[&str])->SourceSymbols{
        let saved=prepared(sources);
        source_symbols_from_prepared_original_types(saved.namespace(),std::sync::Arc::clone(&saved)).unwrap()
    }
    fn source_method<'a>(symbols:&'a SourceSymbols,owner:&str,name:&str)->&'a MethodSymbol{
        let owner=symbols.symbols.current_original_type_owner(owner).expect("current original owner");
        let selected=symbols.symbols.methods_by_type[owner].iter().filter(|m|m.java_name==name).collect::<Vec<_>>();
        assert_eq!(selected.len(),1);selected[0]
    }
    fn assert_source_type(symbols:&SourceSymbols,ty:&JavaType,expected:&str){
        let JavaType::Named{name,..}=ty else{panic!("expected SOURCE type, got {ty:?}")};
        assert_eq!(symbols.symbols.current_original_type_owner(name),symbols.symbols.current_original_type_owner(expected));
        assert!(symbols.symbols.current_original_type_owner(name).is_some());
    }
    #[test]
    fn scoped_formals_inherited_context_actual_calls_and_qualified_equivalents(){
        for (formal,import) in [("Context",""),("Base.Context",""),("Context","import p.Base.Context;")]{
            let source=format!("package p; {import} class Base {{public static class Context {{int value;}} int hasData(Context c){{return c.value;}}}} class Child extends Base {{private static boolean validateCharacter(long mask,{formal} c){{return mask==c.value;}} int decode(Context c){{return validateCharacter(1L,c)?hasData(c):0;}}}} class Sibling {{private final Base.Context context=new Base.Context(); int call(Child child){{return child.decode(context);}}}}");
            let saved=prepared(&[&source]);let symbols=source_symbols_from_prepared_original_types(saved.namespace(),std::sync::Arc::clone(&saved)).unwrap();
            assert_source_type(&symbols,&source_method(&symbols,"p.Child","validateCharacter").params[1].ty,"p.Base.Context");
            assert_source_type(&symbols,&source_method(&symbols,"p.Child","decode").params[0].ty,"p.Base.Context");
            let resolved=resolve_program_after_original_type_interpretation(saved.namespace().clone(),DiagnosticBag::new(),&symbols,&FactSet::default());
            assert!(!resolved.diagnostics.has_errors(),"actual prepared calls: {:?}",resolved.diagnostics);
            let mut selected=0;
            crate::semantic_analysis::walk_program_exprs(&resolved.program,&mut |e|if let Expr::Call{name,resolved:Some(receipt),..}=e{
                if name=="validateCharacter"||name=="decode"{assert!(receipt.invocation.is_some()&&receipt.invocation_is_consistent());selected+=1;}
            });
            assert_eq!(selected,2,"actual target receipts, not alias-only assertions");
        }
    }
    #[test]
    fn scoped_formals_inherited_member_beats_import_and_unrelated_sameleaf(){
        let sources=["package p; public class Base {public static class Context {}}", "package q; public class Context {}", "package p; import q.Context; class Child extends Base {Context f(Context x){return x;}}"];
        for sources in [sources.to_vec(),sources.into_iter().rev().collect()]{
            let symbols=scoped_symbols(&sources);
            let method=source_method(&symbols,"p.Child","f");
            assert_source_type(&symbols,&method.params[0].ty,"p.Base.Context");
            assert_source_type(&symbols,&method.return_type,"p.Base.Context");
            assert_ne!(symbols.symbols.current_original_type_owner("p.Base.Context"),symbols.symbols.current_original_type_owner("q.Context"));
        }
    }
    #[test]
    fn scoped_formals_nearest_ambiguous_member_blocks_import_fallback(){
        let symbols=scoped_symbols(&["package p; interface Left {class Context{}} interface Right {class Context{}}", "package q; public class Context{}", "package p; import q.Context; class Child implements Left,Right {Context f(Context x){return x;}}"]);
        let method=source_method(&symbols,"p.Child","f");
        assert!(matches!(&method.params[0].ty,JavaType::Unknown(reason)if reason.contains("ambiguous lexical SOURCE type")));
        assert!(matches!(&method.return_type,JavaType::Unknown(_)));
    }
    #[test]
    fn scoped_formals_class_method_and_enclosing_binders_keep_identity(){
        let symbols=scoped_symbols(&["package p; class Base {public static class Context{}} class Child<Context> extends Base {Context f(Context x){return x;}} class Other extends Base {<Context> Context g(Context x){return x;}} class Outer<Context>{class Inner {Context h(Context x){return x;}}}"]);
        for (owner,name,method_binder) in [("p.Child","f",false),("p.Other","g",true),("p.Outer.Inner","h",false)]{
            let method=source_method(&symbols,owner,name);let JavaType::Named{name:parameter,..}=&method.params[0].ty else{panic!("binder")};
            assert_eq!(&method.return_type,&method.params[0].ty);
            assert_ne!(symbols.symbols.current_original_type_owner(parameter),symbols.symbols.current_original_type_owner("p.Base.Context"));
            if method_binder{assert!(method.method_type_params.contains(parameter));}
            else{assert!(method.owner_type_params.contains(parameter)||symbols.symbols.lexical_type_scope(symbols.symbols.current_original_type_owner(owner).unwrap()).iter().any(|scope|symbols.symbols.type_params_for(scope).is_some_and(|ps|ps.contains(parameter))));}
        }
    }
    #[test]
    fn scoped_formals_recurse_arrays_generic_arguments_and_constructor_params(){
        let symbols=scoped_symbols(&["package p; class Box<T>{} class Base {public static class Context{}} class Child extends Base {Child(Context[] xs){} Box<Context[]> f(Box<Context[]> x){return x;} Context[][] g(Context[][] x){return x;}}"]);
        let method=source_method(&symbols,"p.Child","f");
        let JavaType::Named{args,..}=&method.params[0].ty else{panic!("generic")};
        let JavaType::Array(element)=&args[0]else{panic!("array argument")};assert_source_type(&symbols,element,"p.Base.Context");
        let method=source_method(&symbols,"p.Child","g");let JavaType::Array(outer)=&method.return_type else{panic!("array")};let JavaType::Array(inner)=outer.as_ref()else{panic!("nested array")};assert_source_type(&symbols,inner,"p.Base.Context");
        let owner=symbols.symbols.current_original_type_owner("p.Child").unwrap();let ctor=&symbols.symbols.constructors_by_type[owner][0];
        let JavaType::Array(element)=&ctor.params[0].ty else{panic!("constructor array")};assert_source_type(&symbols,element,"p.Base.Context");
    }

    #[test]
    fn scoped_formals_inherited_member_shadows_outer_binder_only_in_body(){
        let symbols=scoped_symbols(&["package p; class Base<T>{public static class Context{}} class Outer<Context>{class Inner extends Base<Context>{Context f(Context x){return x;} <Context> Context own(Context x){return x;}} static class StaticInner extends Base<Object>{Context g(Context x){return x;}}}"]);
        for (owner,name) in [("p.Outer.Inner","f"),("p.Outer.StaticInner","g")]{
            let method=source_method(&symbols,owner,name);assert_source_type(&symbols,&method.params[0].ty,"p.Base.Context");assert_source_type(&symbols,&method.return_type,"p.Base.Context");
        }
        let outer=symbols.symbols.current_original_type_owner("p.Outer").unwrap();let binder=&symbols.symbols.type_params_for(outer).unwrap()[0];
        let inner=symbols.symbols.current_original_type_owner("p.Outer.Inner").unwrap();
        let JavaType::Named{args,..}=&symbols.symbols.extends_type_by_type[inner]else{panic!("generic parent")};
        assert_eq!(&args[0],&JavaType::Named{name:binder.clone(),args:vec![]},"class header still sees enclosing binder");
        let own=source_method(&symbols,"p.Outer.Inner","own");let JavaType::Named{name,..}=&own.params[0].ty else{panic!("method binder")};assert!(own.method_type_params.contains(name));
    }

    fn with_owned_native_formals(check:impl FnOnce(&Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>)) {
        let source=r#"import java.nio.charset.*;
        abstract class Base extends Charset {
            Base(String name,String[] aliases){super(name,aliases);}
            Charset same(Charset value){return value;}
            CharsetEncoder encoder(CharsetEncoder value){return value;}
            java.util.List<? extends Charset[]> nested(java.util.List<? extends Charset[]> value){return value;}
            <String> String binder(String value){return value;}
            CharsetDecoder decoder(CharsetDecoder value){return value;}
        }"#;
        with_owned_native_formals_source(source,check)
    }
    fn with_owned_native_formals_source(source:&str,check:impl FnOnce(&Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>)) {
        with_owned_native_formals_sources(&[("Base.java",source)],check)
    }
    fn with_owned_native_formals_sources(sources:&[(&str,&str)],check:impl FnOnce(&Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>)) {
        use crate::original_java_authority::{OriginalEncoding,OriginalTypeUnitRole,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
        use crate::original_string_type_binding::OriginalTypeContextBinding;
        let root=std::env::temp_dir().join(format!("owned-member-class-atoms-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){std::fs::remove_dir_all(&self.0).unwrap();}}
        let _cleanup=Cleanup(root.clone());
        let paths=sources.iter().map(|(name,source)|{let path=root.join(name);std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(&path,source).unwrap();path}).collect::<Vec<_>>();
        let mut parsed=sources.iter().map(|(_,source)|crate::parser::parse_java_source(source)).collect::<Vec<_>>();assert!(parsed.iter().all(|p|!p.diagnostics.has_errors()));
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:std::env::var_os("JAVA_HOME").map(Into::into).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files:paths.clone(),encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
        }).unwrap());
        let selection_inputs=paths.iter().zip(&parsed).map(|(path,p)|(path.clone(),OriginalTypeUnitRole::Primary,p)).collect::<Vec<_>>();
        let context=environment.type_selection_context(&selection_inputs).unwrap();
        let binding_units=paths.iter().map(|path|(Some(path.as_path()),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut parsed.iter_mut().zip(sources).map(|(p,(_,source))|(&mut p.program,*source)).collect::<Vec<_>>(),Some(OriginalTypeContextBinding{context:&context,units:&binding_units})).unwrap();
        let scopes=crate::scoped_type_parameters::original_scopes_for_programs(&parsed.iter().map(|p|&p.program).collect::<Vec<_>>());
        let mut binders=std::collections::BTreeSet::new();if let Ok(scopes)=&scopes{scopes.reserve_identifiers(&mut binders)}
        for(p,(_,source))in parsed.iter_mut().zip(sources){assert!(crate::prepare_program_after_parse_with_scopes(&mut p.program,source,&scopes,&mut binders).is_empty());}
        let mut units=parsed.iter_mut().map(|p|&mut p.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let catalog=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units{assert!(catalog.normalize(unit).is_empty());}
        normalize_native_optional_units(&mut units);
        let mut namespace=parsed[0].program.clone();for p in &parsed[1..]{crate::merge_program_context(&mut namespace,p.program.clone());}
        let saved=receipt.seal_prepared(&namespace,&parsed.iter().map(|p|&p.program).collect::<Vec<_>>(),PreparedNamespaceMerge::PrimaryInput).unwrap();
        check(&saved);
    }
    #[test]
    fn owned_constructor_class_atoms_use_real_enclosing_types_not_package_prefixes(){
        with_owned_native_formals_sources(&[
            ("p/Probe.java",r#"package p; abstract class Probe extends java.nio.charset.Charset {
                Probe(String name){super(name,null);}
                static abstract class Child extends Probe {Child(String name){super(name);}}
            }"#),
            ("q/Probe.java","package q; class Probe {Probe(String name){}}"),
        ],|saved|{
            let source=source_symbols_from_prepared_original_types(saved.namespace(),Arc::clone(saved)).unwrap();
            let symbols=&source.symbols;
            for (canonical,count) in [("p.Probe",1),("p.Probe.Child",2),("q.Probe",1)]{
                let owner=symbols.current_original_type_owner(canonical).unwrap();
                let frame=constructor_owner_frame(symbols,owner).expect("only actual SOURCE owners form a frame");
                assert_eq!(frame.len(),count,"package prefixes do not introduce owners: {canonical}");
                let candidates=symbols.constructors_for_new(owner,owner);
                assert_eq!(candidates.len(),1);
                if canonical == "q.Probe" {
                    // The ordinary Object-rooted control uses intrinsic
                    // String, so it neither needs nor receives a CLASS mask.
                    assert!(candidates[0].formal_receipt.is_none());
                    assert_eq!(candidates[0].params[0].ty,JavaType::String);
                } else {
                    assert!(candidates[0].formal_receipt.is_some(),"actual owned two-unit packet: {canonical}");
                    assert_eq!(candidates[0].params[0].ty,JavaType::Named{name:"java.lang.String".into(),args:vec![]});
                }
            }
            let mut changed=(**symbols).clone();
            let child=symbols.current_original_type_owner("p.Probe.Child").unwrap();
            let unrelated=symbols.current_original_type_owner("q.Probe").unwrap();
            changed.outer_by_type.insert(child.into(),unrelated.into());
            assert!(constructor_owner_frame(&changed,child).is_none(),"invented SOURCE outer edge has no original TYPE-child authority");
        });
    }
    #[test]
    fn owned_constructor_class_atoms_reach_new_chain_and_generic_refresh(){
        with_owned_native_formals_source(r#"import java.nio.charset.*;
        class Outer {
            static class Probe<T> extends Charset {
                Probe(String name,T value){super(name,null);}
                Probe(String name){this(name,null);}
                public boolean contains(Charset value){return false;}
                public CharsetEncoder newEncoder(){throw new IllegalStateException();}
                public CharsetDecoder newDecoder(){throw new IllegalStateException();}
            }
            // Keep the superclass TYPEVAR explicit. The r4 frozen fixture's
            // Child extends Probe<String> independently fails raw preparation:
            // "original String header/bound binding unresolved in Outer.Child".
            // That header-binding gap remains open; this tests constructor
            // CLASS transport, SOURCE super and generic argument substitution.
            static class Child<T> extends Probe<T>{Child(String name,T value){super(name,value);}}
            static Probe<String> make(){return new Probe<String>("x","y");}
        }"#,|saved|{
            let source=source_symbols_from_prepared_original_types(saved.namespace(),Arc::clone(saved)).unwrap();
            let symbols=&source.symbols;
            let owner=symbols.current_original_type_owner("Outer.Probe").unwrap();
            let caller=symbols.current_original_type_owner("Outer").unwrap();
            let string=JavaType::Named{name:"java.lang.String".into(),args:vec![]};
            let candidates=symbols.constructors_for_new(owner,caller);
            assert_eq!(candidates.len(),2);
            for candidate in &candidates{
                assert!(candidate.formal_receipt.is_some());
                assert_eq!(candidate.params[0].ty,string,"actual new candidates preserve CLASS formals");
            }
            let generic=candidates.iter().find(|c|c.params.len()==2).unwrap();
            let constructed=JavaType::Named{name:owner.into(),args:vec![string.clone()]};
            let facts=crate::effective_external_facts_with_stdlib(&FactSet::default(),None);
            let resolved=resolve_same_class_constructor(&[string.clone(),string.clone()],&[generic.clone()],symbols,&facts,Some(&constructed),&TypeEnv::new()).unwrap().unwrap();
            let refreshed=constructor_params_for_type(&resolved,&constructed,symbols);
            assert_eq!(refreshed.iter().map(|p|p.ty.clone()).collect::<Vec<_>>(),vec![string.clone(),string]);
            let resolved=resolve_prepared_program_with_source_symbols_and_facts(saved.namespace(),DiagnosticBag::new(),&source,&facts);
            assert!(!resolved.diagnostics.iter().any(|d|d.code()=="resolve_constructor_ambiguous"),"new/this/super all retain declaration formals: {:?}",resolved.diagnostics);
        });
    }
    #[test]
    fn owned_constructor_class_atom_receipt_loss_is_conservative(){
        with_owned_native_formals(|saved|{
            let source=source_symbols_from_prepared_original_types(saved.namespace(),Arc::clone(saved)).unwrap();
            let symbols=&source.symbols;
            let owner=symbols.current_original_type_owner("Base").unwrap();
            let original=&symbols.constructors_for(owner)[0];
            assert!(original.formal_receipt.is_some());
            assert_eq!(symbols.constructor_formal_params(original)[0].ty,JavaType::Named{name:"java.lang.String".into(),args:vec![]});
            let mut lost=original.clone();lost.formal_receipt=None;
            assert!(matches!(symbols.constructor_formal_params(&lost)[0].ty,JavaType::Unknown(_)),"canonical spelling is insufficient");
            let mut changed=original.clone();changed.type_params.push("Changed".into());
            assert!(matches!(symbols.constructor_formal_params(&changed)[0].ty,JavaType::Unknown(_)),"changed symbol header loses exact snapshot");
            let mut changed=original.clone();changed.params.swap(0,1);
            assert!(matches!(&symbols.constructor_formal_params(&changed)[1].ty,JavaType::Unknown(_)),"moved CLASS atom cannot change ordinal");
            let mut changed_owner=(**symbols).clone();changed_owner.type_params_by_type.get_mut(owner).unwrap().push("Changed".into());
            assert!(matches!(&changed_owner.constructor_formal_params(original)[0].ty,JavaType::Unknown(_)),"changed current owner frame loses retained atom");
            let scopes=MemberScopes::capture(saved.namespace(),Some(saved));
            let mut changed=saved.namespace().clone();
            let Member::Constructor(c)=&mut changed.types[0].members[0]else{panic!("constructor")};
            c.body=Some(Block{statements:vec![]});
            assert!(scopes.qualify(&mut changed).rows.is_empty(),"changed body cannot mint a constructor receipt");
            let mut duplicate=saved.namespace().clone();let copy=duplicate.types[0].members[0].clone();duplicate.types[0].members.push(copy);
            assert!(scopes.qualify(&mut duplicate).rows.is_empty(),"duplicate constructor site cannot mint a receipt");
        });
        let saved=prepared(&["class String {} class Host<String> {Host(String value){}}"]);
        let source=source_symbols_from_prepared_original_types(saved.namespace(),Arc::clone(&saved)).unwrap();
        let owner=source.symbols.current_original_type_owner("Host").unwrap();
        assert!(source.symbols.constructors_for(owner)[0].formal_receipt.is_none(),"SOURCE/binder spelling never mints CLASS authority");
    }
    #[test]
    fn owned_class_formals_survive_unproved_native_parent_without_lexical_bypass(){
        with_owned_native_formals(|saved|{
            let mut legacy=MemberScopes::capture(saved.namespace(),Some(saved));legacy.owned_types.clear();
            let mut tainted=saved.namespace().clone();legacy.qualify(&mut tainted);
            let Member::Constructor(ctor)=&tainted.types[0].members[0]else{panic!("constructor")};
            assert!(matches!(&ctor.params[0].ty,JavaType::Unknown(reason)if reason.contains("ambiguous lexical SOURCE")),"demonstrate actual pre-repair formal loss");
            let scopes=MemberScopes::capture(saved.namespace(),Some(saved));let mut current=saved.namespace().clone();scopes.qualify(&mut current);
            let Member::Constructor(ctor)=&current.types[0].members[0]else{panic!("constructor")};
            assert_eq!(ctor.params[0].ty,JavaType::Named{name:"java.lang.String".into(),args:vec![]});
            assert_eq!(ctor.params[1].ty,JavaType::Array(Box::new(ctor.params[0].ty.clone())));
            for (name,expected) in [("same",JavaType::Named{name:"java.nio.charset.Charset".into(),args:vec![]}),
                ("encoder",JavaType::Named{name:"java.nio.charset.CharsetEncoder".into(),args:vec![]}),
                ("decoder",JavaType::Named{name:"java.nio.charset.CharsetDecoder".into(),args:vec![]}),
                ("nested",JavaType::Named{name:"java.util.List".into(),args:vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(JavaType::Array(Box::new(JavaType::Named{name:"java.nio.charset.Charset".into(),args:vec![]}))))))]})]{
                let method=current.types[0].members.iter().find_map(|m|match m{Member::Method(m)if m.name==name=>Some(m),_=>None}).unwrap();
                assert_eq!(method.return_type,expected,"owned RETURN publishes selected CLASS owner: {name}");
                assert_eq!(method.params[0].ty,expected,"owned PARAM publishes selected CLASS owner: {name}");
            }
            let symbols=source_symbols_from_prepared_original_types(saved.namespace(),Arc::clone(saved)).unwrap();
            let method=source_method(&symbols,"Base","binder");let JavaType::Named{name,..}=&method.params[0].ty else{panic!("binder")};
            assert!(method.method_type_params.contains(name),"TYPEVAR is not a CLASS-name grant");
            assert_eq!(source_method(&symbols,"Base","same").return_type,JavaType::Named{name:"java.nio.charset.Charset".into(),args:vec![]});
        });
    }
    #[test]
    fn owned_class_formal_masks_refuse_changed_copied_and_cross_member_schemas(){
        with_owned_native_formals(|saved|{
            let scopes=MemberScopes::capture(saved.namespace(),Some(saved));
            let mut changed=saved.namespace().clone();
            let Member::Constructor(ctor)=&mut changed.types[0].members[0]else{panic!("constructor")};
            ctor.params.swap(0,1);scopes.qualify(&mut changed);
            let Member::Constructor(ctor)=&changed.types[0].members[0]else{panic!("constructor")};
            assert!(matches!(&ctor.params[1].ty,JavaType::Unknown(_)),"moved formal cannot reuse another ordinal's CLASS atom");
            let mut copied=saved.namespace().clone();copied.types.push(copied.types[0].clone());scopes.qualify(&mut copied);
            for owner in &copied.types{
                let method=owner.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="same"=>Some(m),_=>None}).unwrap();
                assert!(!matches!(&method.return_type,JavaType::Named{name,..}if name=="java.nio.charset.Charset"),
                    "duplicate owner origin cannot publish the short CLASS alias: {:?}",method.return_type);
            }
            // Qualification must census current member sites, not just saved
            // matches: both identical copies otherwise reuse the one mask.
            for constructor in [false,true] {
                let mut duplicated=saved.namespace().clone();
                let index=if constructor{0}else{1};
                let duplicate=duplicated.types[0].members[index].clone();
                duplicated.types[0].members.push(duplicate);
                scopes.qualify(&mut duplicated);
                for member in [&duplicated.types[0].members[index],duplicated.types[0].members.last().unwrap()] {
                    match member {
                        Member::Constructor(ctor)=>assert!(matches!(&ctor.params[0].ty,JavaType::Unknown(_)),"duplicated constructor site cannot reuse CLASS masks"),
                        Member::Method(method)=>assert!(matches!(&method.return_type,JavaType::Unknown(_)),"duplicated method site cannot reuse CLASS masks"),
                        _=>unreachable!(),
                    }
                }
            }
            let mut crossed=saved.namespace().clone();
            let Member::Method(method)=&mut crossed.types[0].members[1]else{panic!("method")};method.name="encoder".into();
            scopes.qualify(&mut crossed);
            let Member::Method(method)=&crossed.types[0].members[1]else{panic!("method")};assert!(matches!(&method.return_type,JavaType::Unknown(_)),"copied origin with changed member schema declines");
            assert!(MemberScopes::capture(&crossed,Some(saved)).units.is_empty(),"changed prepared input has no receipt");
            let mut header_changed=saved.namespace().clone();header_changed.types[0].type_params.push("Charset".into());scopes.qualify(&mut header_changed);
            let Member::Constructor(ctor)=&header_changed.types[0].members[0]else{panic!("constructor")};
            assert!(matches!(&ctor.params[0].ty,JavaType::Unknown(_)),"changed owner binder header cannot reuse retained CLASS selection");
        });
    }

}
