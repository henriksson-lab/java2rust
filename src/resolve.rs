#[path = "resolve_unit_imports.rs"]
mod unit_imports;
#[path = "resolve_source_abi.rs"]
mod source_abi;
#[path = "resolve_invocation.rs"]
mod invocation;
#[path = "resolve_native_object_clone.rs"]
mod native_object_clone;
#[path = "resolve_native_object_text.rs"]
mod native_object_text;
#[path = "resolve_native_throwable_text.rs"]
mod native_throwable_text;
pub(crate) use native_throwable_text::{selected_operation as native_throwable_text_operation, resolved_operation as resolved_native_throwable_text_operation};
#[cfg(test)]
#[path = "resolve_native_spliterator_contracts.rs"]
mod native_spliterator_contracts;
pub(crate) use native_object_clone::NativeObjectSuperCloneSelection;
pub(crate) use native_object_text::{NativeObjectSuperTextSelection, resolved_native_object_super_text_call};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

mod inference_capture;
mod native_optional;
pub(crate) use native_optional::{normalize_units as normalize_native_optional_units,normalize_units_implementation as normalize_native_optional_units_implementation};

use crate::binding_id::{BindingId, BindingKind};
use crate::diagnostics::DiagnosticBag;
use crate::facts::{
    Capture, CaptureFacts, CaptureOrigin, CaptureOwner, CaptureOwnerKind, CaptureSource,
    ClosedHierarchyFact, ExternalFactLookupIndex, ExternalFieldFact, ExternalFieldKind,
    FactProvenance, FactSet, FieldKey, MethodEffectFact, MethodKey, NodeId, NullabilityState,
    ObjectSafetyFact, ObjectSafetyViolation, ReceiverMutabilityFact, SealedPermitsFact,
    TypeCapabilityOverride, UnresolvedTargetFact, UnresolvedTargetKind,
};
use crate::java_ir::{
    Block, CallKind, ConstructorDecl, ConstructorInvocationKind, Expr, JavaCoercionEvidence,
    JavaCoercionKind, JavaType, LambdaBody, Member, MethodDecl, Modifier, Param, PrimitiveType,
    Program, ResolvedCall, ResolvedConstructor, Stmt, SwitchLabel, TypeDecl, TypeKind,
    WildcardBound,
};
use crate::java_signature::{JavaCallableSlotKey, JavaOwnerKey};
use crate::types::{TypeEnv, infer_expr_type};

#[derive(Debug, Clone)]
pub struct ResolvedProgram {
    pub program: Program,
    pub diagnostics: DiagnosticBag,
    pub facts: FactSet,
}

/// Original source owners and inherited member-type spellings share one
/// declaration identity. This inventory never admits a qualified external
/// name by its leaf, and it says nothing about an inner constructor's outer
/// instance or generic argument bindings.
/// A body-local TYPE selected at an actual declaration statement. This does
/// not certify its Rust body, representation, or native backend.
#[derive(Debug,Clone)]
pub(crate) struct ActiveLocalTypeBinding { raw:String, owner:String }
impl ActiveLocalTypeBinding {
    pub(crate) fn raw(&self)->&str{&self.raw}
    pub(crate) fn owner(&self)->&str{&self.owner}
}

/// Caller-specific Java TYPE prefixes, separate from emission/convenience aliases.
/// Only the source symbol selector can construct this namespace product.
#[derive(Debug,Clone)]
pub(crate) struct ScopedTypePrefixBindings {
    selected: std::collections::BTreeMap<String,Option<String>>,
    value_prefixes: HashSet<String>,
    // Immutable declaration metadata only; ProgramSymbols never retains a TypeEnv.
    symbols: std::sync::Arc<ProgramSymbols>,
    lexical_owner: String,
}
impl ScopedTypePrefixBindings {
    pub(crate) fn get(&self,name:&str)->Option<Option<&str>> {
        self.selected.get(name).map(|owner|owner.as_deref())
    }
    pub(crate) fn is_value_prefix(&self,name:&str)->bool{self.value_prefixes.contains(name)}
    pub(crate) fn is_source_owner(&self,owner:&str)->bool{self.symbols.current_original_type_owner(owner).is_some()}
    pub(crate) fn source_type_owner(&self,receiver:&Expr,env:&TypeEnv)->Option<String>{
        source_static_type_receiver(receiver,&self.lexical_owner,&self.symbols,env)
    }
    pub(crate) fn committed_source_static_call(&self,call:&ResolvedCall)->bool{
        call.kind==CallKind::Static && call.invocation.is_some()
            && call.invocation_is_consistent() && self.is_source_owner(&call.declaring_type)
    }
    pub(crate) fn source_static_field(&self,receiver:&Expr,name:&str,env:&TypeEnv)->Option<SourceStaticFieldSelection>{
        self.symbols.select_source_static_field(receiver,name,&self.lexical_owner,env)
    }
}

/// Exact selected SOURCE VALUE field. This grants declaration/type authority,
/// never an allocation, header, or copy permission.
#[derive(Debug,Clone)]
pub(crate) struct SourceStaticFieldSelection {
    pub(crate) declaring_owner:String,
    pub(crate) java_name:String,
    pub(crate) java_type:JavaType,
    pub(crate) storage_key_unique:bool,
}

pub(crate) struct SourceTypeIdentityAliases {
    pub aliases: std::collections::BTreeMap<String, Option<String>>,
    pub inherited: HashMap<String, String>,
    pub member_bindings: HashMap<String, std::collections::BTreeMap<String, Option<String>>>,
    pub unknown_inherited: HashSet<String>,
}

/// An actual SOURCE binary owner may differ from its canonical dots. Only
/// this exact platform collision needs a distinct internal symbol spelling;
/// original source owner/identity metadata is retained without alteration.
fn source_string_platform_collision_binary(ty:&TypeDecl)->Option<&str> {
    let names=ty.source_names.as_ref()?;
    (names.original_declaration.is_some() && names.canonical=="java.lang.String" && names.binary!=names.canonical).then_some(names.binary.as_str())
}
fn source_nested_simple_name(ty:&TypeDecl)->&str {
    if source_string_platform_collision_binary(ty).is_some() {
        ty.source_names.as_ref().unwrap().canonical.rsplit('.').next().unwrap()
    }else{ty.name.rsplit('.').next().unwrap_or(&ty.name)}
}
fn source_owned_raw_member_name<'a>(parent:&TypeDecl,child:&'a TypeDecl)->Option<&'a str>{
    let names=child.source_names.as_ref()?;let parent_names=parent.source_names.as_ref()?;
    let id=names.original_declaration.as_ref()?;let parent_id=parent_names.original_declaration.as_ref()?;
    (id.matches_declaration_span(child.span)&&parent_id.matches_declaration_span(parent.span)&&id.is_direct_type_child_of(parent_id)
        &&names.canonical.strip_suffix(&format!(".{}",id.original_name()))==Some(parent_names.canonical.as_str()))
        .then(||id.original_name())
}

fn nested_source_symbol_key(parent:&str,ty:&TypeDecl)->String {
    source_string_platform_collision_binary(ty).map(str::to_owned).unwrap_or_else(||format!("{parent}.{}",source_nested_simple_name(ty)))
}

pub(crate) fn source_type_identity_aliases(program: &Program) -> SourceTypeIdentityAliases {
    use std::collections::{BTreeMap, BTreeSet};
    #[derive(Clone)]
    struct Decl {
        name: String,
        original: Option<crate::original_java_authority::OriginalDeclarationId>,
        kind: TypeKind,
        modifiers: Vec<Modifier>,
        current_parameters: Vec<String>,
        current_bounds: Vec<Option<JavaType>>,
        source_identity: Option<(String,String)>,
        enclosing_wire: Option<String>,
        aliases: Vec<String>,
        package: String,
        lexical_name: String,
        parents: Vec<JavaType>,
        members: BTreeMap<String, String>,
        private: bool,
        package_only: bool,
        descriptor_rewrite_safe: bool,
        platform_string_collision:bool,
    }
    fn add(map: &mut BTreeMap<String, Option<String>>, alias: String, target: Option<String>) {
        map.entry(alias).and_modify(|old| { if *old != target { *old = None; } }).or_insert(target);
    }
    fn collect(ty: &TypeDecl, outer: &[String], package: &str, implicit_public: bool, descriptor_rewrite_safe: bool, enclosing_wire: Option<&str>, decls: &mut Vec<Decl>, aliases: &mut BTreeMap<String, Option<String>>) {
        if ty.compiler_anonymous_origin.is_some(){return;}
        let mut own = vec![ty.name.clone()];
        if let Some(names) = &ty.source_names { own.extend([names.canonical.clone(), names.binary.clone()]); }
        for prefix in outer { own.push(format!("{prefix}.{}", ty.name.rsplit('.').next().unwrap_or(&ty.name))); }
        if source_string_platform_collision_binary(ty).is_some(){own.retain(|name|name!="java.lang.String");}
        own.sort(); own.dedup();
        for alias in &own { add(aliases, alias.clone(), Some(ty.name.clone())); }
        let members = ty.members.iter().filter_map(|m| match m { Member::Type(t) if t.compiler_anonymous_origin.is_none() => source_owned_raw_member_name(ty,t).map(|raw|(raw.to_string(),t.name.clone())), _=>None }).collect();
        decls.push(Decl {enclosing_wire:enclosing_wire.map(str::to_owned),source_identity:ty.source_names.as_ref().map(|names|(names.canonical.clone(),names.binary.clone())),current_parameters:ty.type_params.clone(),current_bounds:ty.type_param_bounds.clone(),kind:ty.kind,modifiers:ty.modifiers.clone(),original:ty.original_declaration.as_ref().filter(|id|id.matches_type_declaration(ty)).cloned(),platform_string_collision:source_string_platform_collision_binary(ty).is_some(),lexical_name:ty.source_names.as_ref().map(|n|n.canonical.clone()).unwrap_or_else(||ty.name.clone()),descriptor_rewrite_safe,name:ty.name.clone(),aliases:own.clone(),package:package.into(),parents:ty.extends.iter().chain(&ty.implements).map(|p|crate::parser::parse_hierarchy_type(p)).collect(),members,private:ty.modifiers.contains(&Modifier::Private),package_only:!implicit_public && !ty.modifiers.iter().any(|m|matches!(m,Modifier::Public|Modifier::Protected|Modifier::Private))});
        for m in &ty.members {if let Member::Type(t)=m {collect(t,&own,package,ty.kind==TypeKind::Interface,!t.has_enclosing_instance_in(ty.kind) || (descriptor_rewrite_safe && ty.type_params.is_empty()),Some(&ty.name),decls,aliases);}}
    }
    // Deduplicate exact parser-owned unit bytes, not current names/imports.
    let mut originals = BTreeMap::new();
    fn original_units(types:&[TypeDecl],out:&mut BTreeMap<Arc<str>,Program>){
        for ty in types {
            if let Some(id)=ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()).filter(|id|id.matches_declaration_span(ty.span)){
                let source=id.original_source_arc();out.entry(source).or_insert_with_key(|source|crate::parser::parse_java_source(source).program);
            }
            for member in &ty.members {if let Member::Type(child)=member{original_units(std::slice::from_ref(child),out);}}
        }
    }
    original_units(&program.types,&mut originals);
    let mut decls=Vec::new();let mut aliases=BTreeMap::new();
    for ty in &program.types {
        let package=ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())
            .and_then(|id|originals.get(&id.original_source_arc())).and_then(|unit|unit.package.as_deref())
            .or(program.package.as_deref()).unwrap_or("");
        collect(ty,&[],package,false,true,None,&mut decls,&mut aliases);
    }
    // Parent selection uses each exact ORIGINAL declaring unit. A merged
    // unit's imports or a globally unique source leaf cannot select a parent.
    // This is a NAME-only product, never a TYPE/backend/header certificate.
    let mut wire_counts=HashMap::new();
    for decl in &decls{*wire_counts.entry(decl.name.clone()).or_insert(0usize)+=1;}
    for target in aliases.values_mut(){if target.as_ref().is_some_and(|name|wire_counts.get(name)!=Some(&1)){*target=None;}}
    decls.retain(|decl|wire_counts.get(&decl.name)==Some(&1));
    let raw_units=originals.values().collect::<Vec<_>>();
    let original_scopes=crate::instantiated_native_ancestry::OriginalTypeNameScopes::from_original_units(&raw_units).ok();
    fn raw_declaration<'a>(types:&'a[TypeDecl],id:&crate::original_java_authority::OriginalDeclarationId)->Option<&'a TypeDecl>{
        for ty in types {
            if ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())==Some(id){return Some(ty);}
            for member in &ty.members {if let Member::Type(child)=member {
                if let Some(found)=raw_declaration(std::slice::from_ref(child),id){return Some(found);}
            }}
        }
        None
    }
    let mut invalid_metadata=decls.iter().filter(|decl|{
        let Some(id)=decl.original.as_ref()else{return true};
        let Some(raw)=raw_units.iter().find_map(|unit|raw_declaration(&unit.types,id))else{return true};
        raw.kind!=decl.kind||raw.modifiers!=decl.modifiers
            || raw.source_names.as_ref().map(|names|(names.canonical.clone(),names.binary.clone()))!=decl.source_identity
            || decls.iter().filter(|peer|peer.original.as_ref()==Some(id)).count()!=1
    }).map(|decl|decl.name.clone()).collect::<HashSet<_>>();
    fn raw_parent<'a>(types:&'a[TypeDecl],id:&crate::original_java_authority::OriginalDeclarationId)->Option<&'a TypeDecl>{
        for parent in types{for member in &parent.members{if let Member::Type(child)=member{
            if child.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())==Some(id){return Some(parent);}
            if let Some(found)=raw_parent(std::slice::from_ref(child),id){return Some(found);}
        }}}None
    }
    // NAME identity supports both actual producer surfaces: own declaration
    // binders before layout, and the exact enclosing-derived capture suffix
    // appended by materialize_non_static_inner_type_params. Neither grants an
    // ABI, call argument or construction readiness certificate.
    fn valid_parameter_surface(
        name:&str,decls:&HashMap<String,&Decl>,raw_units:&[&Program],
        metadata_invalid:&HashSet<String>,states:&mut HashMap<String,u8>,
    )->bool {
        match states.get(name){Some(2)=>return true,Some(1)|Some(3)=>return false,_=>{}}
        states.insert(name.to_string(),1);
        let valid=(||{
            let decl=*decls.get(name)?;if metadata_invalid.contains(name){return None;}
            let id=decl.original.as_ref()?;let raw=raw_units.iter().find_map(|unit|raw_declaration(&unit.types,id))?;
            let own=raw.type_params.len();
            let expected_parent=raw_units.iter().find_map(|unit|raw_parent(&unit.types,id));
            let Some(parent_name)=decl.enclosing_wire.as_ref()else{
                return (expected_parent.is_none()&&crate::scoped_type_parameters::declared_or_captured_parameter_surface(own,&decl.current_parameters,&decl.current_bounds,None,false)).then_some(());
            };
            let parent=*decls.get(parent_name)?;let parent_id=parent.original.as_ref()?;
            let original_parent=expected_parent?;
            if original_parent.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())!=Some(parent_id)
                || !id.is_direct_type_child_of(parent_id)||!valid_parameter_surface(parent_name,decls,raw_units,metadata_invalid,states){return None;}
            let captures=raw.has_enclosing_instance_in(original_parent.kind);
            crate::scoped_type_parameters::declared_or_captured_parameter_surface(own,&decl.current_parameters,&decl.current_bounds,Some(&parent.current_parameters),captures).then_some(())
        })().is_some();
        states.insert(name.to_string(),if valid{2}else{3});valid
    }
    let parameter_decls=decls.iter().map(|decl|(decl.name.clone(),decl)).collect::<HashMap<_,_>>();
    let metadata_invalid=invalid_metadata.clone();let mut parameter_states=HashMap::new();
    for decl in &decls{if !valid_parameter_surface(&decl.name,&parameter_decls,&raw_units,&metadata_invalid,&mut parameter_states){invalid_metadata.insert(decl.name.clone());}}
    loop {
        let children=decls.iter().filter(|decl|decl.enclosing_wire.as_ref().is_some_and(|parent|invalid_metadata.contains(parent))).map(|decl|decl.name.clone()).collect::<Vec<_>>();
        let mut changed=false;for child in children{changed|=invalid_metadata.insert(child);}if !changed{break;}
    }
    for target in aliases.values_mut(){if target.as_ref().is_some_and(|target|invalid_metadata.contains(target)){*target=None;}}
    let declarations=decls.iter().map(|d|(d.name.clone(),d)).collect::<HashMap<_,_>>();
    enum Parent { Source(String), External(BTreeMap<String,String>), Unproved }
    let selected_parents=decls.iter().map(|decl| {
        let selected=(|| {
            if invalid_metadata.contains(&decl.name){return None;}
            let id=decl.original.as_ref()?;
            if decls.iter().filter(|peer|peer.original.as_ref()==Some(id)).count()!=1{return None;}
            let original=raw_units.iter().find_map(|unit|raw_declaration(&unit.types,id))?;
            let written=original.extends.iter().chain(&original.implements).collect::<Vec<_>>();
            if written.len()!=decl.parents.len(){return None;}
            Some(written.iter().zip(&decl.parents).map(|(written,current)| {
                let selected=(|| {
                    let JavaType::Named{name:raw_name,..}=crate::parser::parse_hierarchy_type(written)else{return None};
                    let JavaType::Named{name:current_name,..}=current else{return None};
                    let scopes=original_scopes.as_ref()?;
                    match scopes.bind_name(&decl.lexical_name,None,None,&raw_name,crate::instantiated_native_ancestry::OriginalTypeNameRole::Header).ok()? {
                        crate::instantiated_native_ancestry::OriginalTypeNameBinding::Source(owner)=>{
                            let target=aliases.get(&owner)?.as_ref()?;
                            if current_name!=&raw_name && aliases.get(current_name).and_then(Option::as_ref)!=Some(target){return None;}
                            declarations.contains_key(target).then(||Parent::Source(target.clone()))
                        }
                        crate::instantiated_native_ancestry::OriginalTypeNameBinding::External(owner)=>{
                            if current_name!=&raw_name && current_name!=&owner{return None;}
                            let (inventory,unknown)=scopes.inheritable_member_types(&owner,&decl.lexical_name).ok()?;
                            if unknown{return None;}
                            let inventory=inventory.into_iter().map(|(raw,target)|Some((raw,target?))).collect::<Option<BTreeMap<_,_>>>()?;
                            Some(Parent::External(inventory))
                        }
                        crate::instantiated_native_ancestry::OriginalTypeNameBinding::Binder(_)=>None,
                    }
                })();
                selected.unwrap_or(Parent::Unproved)
            }).collect::<Vec<_>>())
        })().unwrap_or_else(||if decl.parents.is_empty(){Vec::new()}else{vec![Parent::Unproved]});
        (decl.name.clone(),selected)
    }).collect::<HashMap<_,_>>();
    // Preserve every original candidate until EACH inheritance edge filters
    // access. An ambiguity can become unique in another package; an already
    // lost package-private candidate can never resurrect on a later edge.
    let mut members=decls.iter().map(|d|(d.name.clone(),d.members.iter().map(|(n,t)|(n.clone(),BTreeSet::from([t.clone()]))).collect::<BTreeMap<_,_>>())).collect::<HashMap<_,_>>();
    let mut unknown_inherited=invalid_metadata.clone();
    loop {
        let mut changed=false;
        for decl in &decls {
            let mut unknown=false;
            let mut visible=decl.members.iter().map(|(n,t)|(n.clone(),BTreeSet::from([t.clone()]))).collect::<BTreeMap<_,_>>();
            for parent in &selected_parents[&decl.name] {
                let external;
                let inherited=match parent {
                    Parent::Unproved=>{unknown=true;continue;}
                    Parent::Source(parent)=>{
                        unknown|=unknown_inherited.contains(parent);
                        let Some(inherited)=members.get(parent)else{unknown=true;continue};inherited
                    }
                    Parent::External(inventory)=>{
                        external=inventory.iter().map(|(raw,target)|(raw.clone(),BTreeSet::from([target.clone()]))).collect::<BTreeMap<_,_>>();&external
                    }
                };
                for (name,targets)in inherited {
                    if decl.members.contains_key(name){continue;}
                    for target in targets {
                        if invalid_metadata.contains(target){unknown=true;continue;}
                        if let Some(member)=declarations.get(target) {
                            if member.private||(member.package_only&&member.package!=decl.package){continue;}
                        }else{
                            // Only the closed original JDK NAME inventory may
                            // transport an external member; never a SOURCE leaf.
                            let visible=target.rsplit_once('.').and_then(|(parent,_)|original_scopes.as_ref()?.inheritable_member_types(parent,&decl.lexical_name).ok())
                                .is_some_and(|(inventory,u)|!u&&inventory.values().any(|member|member.as_ref()==Some(target)));
                            if !visible {unknown=true;continue;}
                        }
                        visible.entry(name.clone()).or_default().insert(target.clone());
                    }
                }
            }
            if unknown&&unknown_inherited.insert(decl.name.clone()){changed=true;}
            if members.get(&decl.name)!=Some(&visible){members.insert(decl.name.clone(),visible);changed=true;}
        }
        if !changed{break;}
    }
    let direct=aliases.clone();
    for decl in &decls {for (name,targets) in &members[&decl.name] {
        let target=((!unknown_inherited.contains(&decl.name)||decl.members.contains_key(name))&&targets.len()==1).then(||targets.iter().next().unwrap().clone()).filter(|target|declarations.contains_key(target)&&!invalid_metadata.contains(target));
        for owner in &decl.aliases {
        let alias=format!("{owner}.{name}");
        if alias=="java.lang.String"&&target.as_ref().and_then(|key|declarations.get(key)).is_some_and(|decl|decl.platform_string_collision){continue;}
        add(&mut aliases,alias,target.clone());
    }}}
    let inherited=aliases.iter().filter(|(alias,_)|!direct.contains_key(*alias)).filter_map(|(alias,target)|target.as_ref().filter(|target|declarations.get(*target).is_some_and(|decl|decl.descriptor_rewrite_safe)).map(|target|(alias.clone(),target.clone()))).collect();
    let member_bindings=members.into_iter().map(|(owner,members)|{
        let unproved=unknown_inherited.contains(&owner);
        let bindings=members.into_iter().map(|(raw,targets)|{
            let target=((!unproved||declarations.get(&owner).is_some_and(|decl|decl.members.contains_key(&raw)))&&targets.len()==1).then(||targets.into_iter().next().unwrap()).filter(|target|declarations.contains_key(target)&&!invalid_metadata.contains(target));(raw,target)
        }).collect();
        (owner,bindings)
    }).collect();
    SourceTypeIdentityAliases{aliases,inherited,member_bindings,unknown_inherited}
}

pub(crate) fn resolve_qualified_source_alias<'a>(name: &str, lookup: &impl Fn(&str)->Option<&'a str>) -> Option<&'a str> {
    if let Some(target)=lookup(name) {return Some(target);}
    let (prefix,member)=name.rsplit_once('.')?;
    let owner=resolve_qualified_source_alias(prefix,lookup)?;
    lookup(&format!("{owner}.{member}"))
}

// Diagnostic-only shared sink. It never participates in owner selection.
pub(crate) fn trace_field_owner_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(||
        std::env::var_os("NEW_JAVA2RUST_TRACE_FIELD_RECEIVERS").is_some());
    *ENABLED
}
pub(crate) fn trace_field_owner_stage(stage: &str, details: std::fmt::Arguments<'_>) {
    if !trace_field_owner_enabled() { return; }
    static RECORDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let index = RECORDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if index < 128 {
        eprintln!("new_java2rust_field_owner\t{stage}\t{details}");
    } else if index == 128 {
        eprintln!("new_java2rust_field_owner\ttruncated\tlimit=128");
    }
}
fn compact_field_owner_name(name: &str) -> String { name.chars().take(160).collect() }
std::thread_local! {
    // Match only the next real membership query on this thread. No SourceSymbols
    // or source Arc is retained; unmatched next queries discard the observation.
    static FIELD_OWNER_NEXT_MEMBERSHIP: std::cell::RefCell<Option<(usize, String)>> = const { std::cell::RefCell::new(None) };
}

#[derive(Debug, Clone)]
pub struct SourceSymbols {
    native_optional_units_canonical: bool,
    replay_source_diamond_targets: bool,
    prepared_original_types: Option<std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>>,
    symbols: std::sync::Arc<ProgramSymbols>,
    type_parameter_catalog: crate::scoped_type_parameters::BinderCatalog,
    abi_naming: source_abi::Naming,
}

/// An immutable lease on this exact resolved source program. Only the
/// original-source preparation catalogue plus the resolver's scoped binder
/// catalogue can publish aliases for representation consumers. Raw symbol
/// and representation APIs do not acquire this authority.
pub(crate) struct CurrentPreparedSourceAliases<'a> {
    program: &'a Program,
    aliases: std::collections::BTreeMap<String, Option<String>>,
    original: std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>,
}
/// Structured reasons for the existing exact-current alias admission gates.
/// This describes proof failure; it is never an alternative source of proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CurrentPreparedSourceAliasRejection {
    MissingPrepared,
    NamespaceMismatch { package_changed: bool, imports_changed: bool },
    BinderFixedPoint { current_catalog_changed: bool, changed_owner: Option<String> },
    NoOriginalMapping { owner: String, canonical: String, binary: String },
    ReusedOriginal { owner: String },
    AmbiguousOriginal { owner: String },
    MissingSymbolOwner { owner: String },
    ChangedWireOwner { owner: String, saved_owner: String },
    ChangedDeclarationParent { owner: String },
    MissingOriginal { owner: String },
}

impl CurrentPreparedSourceAliases<'_> {
    pub(crate) fn aliases_for(&self, program: &Program)
        -> Option<&std::collections::BTreeMap<String, Option<String>>>
    {
        std::ptr::eq(self.program, program).then_some(&self.aliases)
    }

    pub(crate) fn original_forwarded_interface_parent(
        &self, program: &Program, names: &crate::java_ir::SourceTypeNames,
    ) -> Option<&crate::original_java_authority::OriginalHierarchySelectedOwner> {
        self.aliases_for(program)?;
        self.original.original_forwarded_interface_parent(names)
    }
}

impl SourceSymbols {
    pub(crate) fn prepared_original_types(&self) -> Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay> {
        self.prepared_original_types.as_ref()
    }
    /// Retain only the compiler-sealed original TYPE baseline. This does not
    /// certify a current body or turn a raw symbol table into prepared symbols.
    pub(crate) fn prepared_original_type_replay(
        &self,
    ) -> Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay> {
        self.prepared_original_types.as_ref()
    }
    pub(crate) fn current_prepared_source_aliases<'a>(
        &self, current: &'a Program,
    ) -> Option<CurrentPreparedSourceAliases<'a>> {
        self.current_prepared_source_aliases_diagnostic(current).ok()
    }

    /// Expose the first existing admission failure for focused diagnostics.
    /// This preserves the Option API's authority and does not publish aliases
    /// on a failed check or reinterpret an unproved program.
    pub(crate) fn current_prepared_source_aliases_diagnostic<'a>(
        &self, current: &'a Program,
    ) -> Result<CurrentPreparedSourceAliases<'a>, CurrentPreparedSourceAliasRejection> {
        use CurrentPreparedSourceAliasRejection as Rejection;
        let prepared = self.prepared_original_types.as_ref()
            .ok_or(Rejection::MissingPrepared)?;
        if current.package != prepared.namespace().package
            || current.imports != prepared.namespace().imports
        { return Err(Rejection::NamespaceMismatch {
            package_changed: current.package != prepared.namespace().package,
            imports_changed: current.imports != prepared.namespace().imports,
        }); }
        // Resolution must already have applied the very same scoped binder
        // identities. Do not reinterpret a raw or subsequently shadowed AST.
        let mut checked = current.clone();
        // Also validate binders newly present in this exact current AST. An
        // older owned catalogue must not let a post-publication raw binder
        // evade its fast-path merely because that binder did not exist yet.
        let current_binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut checked);
        current_binders.normalize(&mut checked);
        let current_catalog_changed = checked != *current;
        self.type_parameter_catalog.normalize(&mut checked);
        if checked != *current {
            let changed_owner = current.types.iter().zip(&checked.types)
                .find(|(before, after)| before != after)
                .map(|(before, _)| before.name.clone());
            return Err(Rejection::BinderFixedPoint { current_catalog_changed, changed_owner });
        }
        fn declarations<'a>(
            types: &'a [TypeDecl], parent: Option<usize>,
            out: &mut Vec<(&'a TypeDecl, Option<usize>)>,
        ) {
            for ty in types {
                let index = out.len();
                out.push((ty, parent));
                for member in &ty.members {
                    if let Member::Type(nested) = member {
                        declarations(std::slice::from_ref(nested), Some(index), out);
                    }
                }
            }
        }
        let mut originals = Vec::new();
        declarations(&prepared.namespace().types, None, &mut originals);
        let mut used = vec![false; originals.len()];
        let mut declarations_now = Vec::new();
        declarations(&current.types, None, &mut declarations_now);
        let current_owners = declarations_now.iter().map(|(ty, _)| ty.name.clone())
            .collect::<Vec<_>>();
        let mut admitted_originals = vec![None; declarations_now.len()];
        let mut aliases = std::collections::BTreeMap::new();
        for (current_index, (ty, current_parent)) in declarations_now.into_iter().enumerate() {
            if ty.compiler_anonymous_origin.is_some() { continue; }
            let Some(names) = &ty.source_names else {
                // Derived/unproved declarations do not certify aliases, and
                // cannot silently capture one owned by an original source.
                aliases.insert(ty.name.clone(), None);
                continue;
            };
            let Some(original) = &names.original_declaration else {
                for alias in [&ty.name, &names.canonical, &names.binary] {
                    aliases.insert(alias.clone(), None);
                }
                continue;
            };
            let mut matching = originals.iter().enumerate().filter(|(_, (saved, _))| {
                saved.compiler_anonymous_origin.is_none()
                    && saved.source_names.as_ref().is_some_and(|saved| {
                        saved.original_declaration.as_ref() == Some(original)
                            && saved.canonical == names.canonical
                            && saved.binary == names.binary
                    })
            });
            let (saved_index, (saved, saved_parent)) = matching.next()
                .ok_or_else(|| Rejection::NoOriginalMapping {
                    owner: ty.name.clone(), canonical: names.canonical.clone(),
                    binary: names.binary.clone(),
                })?;
            if used[saved_index] {
                return Err(Rejection::ReusedOriginal { owner: ty.name.clone() });
            }
            if matching.next().is_some() {
                return Err(Rejection::AmbiguousOriginal { owner: ty.name.clone() });
            }
            if !self.has_source_type(&ty.name) {
                return Err(Rejection::MissingSymbolOwner { owner: ty.name.clone() });
            }
            // Declaration identity alone cannot authorize moving a saved
            // member into another source owner. Both traversals retain the
            // actual parent relation, and parent admission precedes children.
            let parent_matches=match(current_parent,*saved_parent){
                (None,None)=>true,
                (Some(current),Some(saved))=>admitted_originals[current]==Some(saved),
                _=>false,
            };
            if !parent_matches {
                return Err(Rejection::ChangedDeclarationParent { owner: ty.name.clone() });
            }
            // The resolver deliberately uses an emitted enclosing-owner path
            // for nested declarations (Outer.Inner), while the sealed Java
            // canonical/binary identities retain their package. Admit exactly
            // that same transformation under the already-proven parent; no
            // leaf/suffix or package-stripping comparison grants identity.
            let resolved_nested_owner = current_parent
                .map(|parent| nested_source_symbol_key(&current_owners[parent], saved));
            if ty.name != saved.name
                && ![names.canonical.as_str(), names.binary.as_str()]
                    .contains(&ty.name.as_str())
                && resolved_nested_owner.as_deref() != Some(ty.name.as_str())
            {
                return Err(Rejection::ChangedWireOwner {
                    owner: ty.name.clone(), saved_owner: saved.name.clone(),
                });
            }
            // A packaged top-level declaration can retain its simple emitted
            // name. Only this exact sealed declaration's saved name is another
            // valid wire owner; do not synthesize aliases from matching leaves.
            used[saved_index] = true;
            admitted_originals[current_index] = Some(saved_index);
            for alias in [&ty.name, &names.canonical, &names.binary] {
                // A real source nested java.lang.String has a binary identity
                // distinct from the platform class. Preserve that distinction.
                if alias == "java.lang.String"
                    && source_string_platform_collision_binary(ty).is_some()
                { continue; }
                aliases.entry(alias.clone()).and_modify(|old| {
                    if old.as_ref() != Some(&ty.name) { *old = None; }
                }).or_insert_with(|| Some(ty.name.clone()));
            }
        }
        if let Some((_, (missing, _))) = originals.iter().enumerate().find(|(index, (ty, _))|
            ty.compiler_anonymous_origin.is_none()
                && ty.source_names.as_ref().is_some_and(|names| names.original_declaration.is_some())
                && !used[*index])
        { return Err(Rejection::MissingOriginal { owner: missing.name.clone() }); }
        Ok(CurrentPreparedSourceAliases { program: current, aliases, original: prepared.clone() })
    }

    /// Exact direct member TYPE bindings in the caller's lexical source frame.
    /// Imported aliases and unrelated nested declarations do not enter this map.
    pub(crate) fn lexical_source_type_aliases(&self, current_type: &str) -> Vec<(String, String)> {
        self.symbols.lexical_source_type_aliases(current_type)
    }

    pub(crate) fn scoped_type_prefix_bindings(&self,current_type:&str,imports:&[crate::java_ir::ImportDecl])->Option<std::sync::Arc<ScopedTypePrefixBindings>> {
        self.symbols.scoped_type_prefix_bindings(current_type,imports)
    }

    /// Lexical VALUE/TYPE environment for one exact current instance initializer.
    /// This publishes no operation, body, constructor, or representation authority.
    pub(crate) fn construction_initializer_type_env(
        &self, owner: &TypeDecl, init: &crate::java_ir::InstanceInitializerDecl,
        current: &Program,
    ) -> Option<TypeEnv> {
        let scope = crate::original_java_authority::current_initializer_scope(current, owner, init)?;
        let selected = self.symbols.current_original_type_owner(&owner.name)?;
        if selected != owner.name { return None; }
        let original = crate::parser::parse_java_source(&scope.source());
        let mut env = collect_field_env(owner, &self.symbols);
        env.bind_this_type(owner);
        insert_scoped_type_param_bounds(&mut env, &owner.type_params, &owner.type_param_bounds);
        // Import syntax comes from the exact scope's original unit, never a
        // merged Program or an enclosing method/constructor frame.
        let bindings = self.symbols.scoped_type_prefix_bindings(&owner.name, &original.program.imports)?;
        env.set_scoped_type_prefix_bindings(bindings);
        scope.install_aliases(&mut env);
        Some(env)
    }

    /// Declaration identity for a tree already admitted by its emission recipe.
    /// This publishes no body, allocation, constructor, or Java lookup permission.
    pub(crate) fn emitted_local_declaration_identity(&self,ty:&TypeDecl)->Option<crate::original_java_authority::OriginalDeclarationId>{
        let owner=self.symbols.current_original_type_owner(&ty.name)?;
        if self.symbols.kind_by_type.get(owner)!=Some(&ty.kind)
            || self.symbols.type_params_by_type.get(owner)!=Some(&ty.type_params)
            || self.symbols.type_param_bounds_by_type.get(owner)!=Some(&ty.type_param_bounds){return None;}
        self.symbols.original_declarations_by_type.get(owner).filter(|id|id.matches_declaration_span(ty.span)).cloned()
    }

    pub(crate) fn active_local_type_binding(&self,local:&TypeDecl,current_type:&str,callable:Option<(usize,usize)>)->Option<ActiveLocalTypeBinding>{
        self.symbols.active_local_type_binding(local,current_type,callable?)
    }

    pub(crate) fn has_source_type(&self, owner: &str) -> bool {
        let result = self.symbols.source_type_kind(owner).is_some();
        if trace_field_owner_enabled() {
            let pending = FIELD_OWNER_NEXT_MEMBERSHIP.with(|pending| pending.borrow_mut().take());
            if pending.is_some_and(|(symbols, name)| symbols == self as *const Self as usize && name == owner) {
                trace_field_owner_stage("has-source-type", format_args!("owner={:?} result={result}", compact_field_owner_name(owner)));
            }
        }
        result
    }

    pub(crate) fn normalize_type_parameters(&self,program:&mut Program)->Vec<String>{
        self.type_parameter_catalog.normalize(program)
    }

    /// Constructor references use the same candidate visibility, overload
    /// ranking and generic substitutions as an ordinary `new` expression.
    pub(crate) fn constructor_reference_with_input_types(
        &self,
        target: &str,
        inputs: &[JavaType],
        current_type: &str,
        env: &TypeEnv,
        facts: &FactSet,
    ) -> Option<ResolvedConstructor> {
        let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(target) else {
            return None;
        };
        let owner=self.symbols.source_type_name_in_body(&name,current_type,env)?;
        let ty = JavaType::Named {name:owner.clone(),args};
        let constructors=self.symbols.constructors_for_new_in_body(&name,current_type,env);
        resolve_same_class_constructor(inputs, &constructors, &self.symbols, facts, Some(&ty), env)
            .ok()
            .flatten()
    }

    /// Java-only constructor-reference proof. Allocation and callback ABI are
    /// still selected by the ordinary typed New consumer.
    pub(crate) fn constructor_reference_for_functional_target(
        &self, target: &str, functional: &JavaType, inputs: &[JavaType],
        current_type: &str, env: &TypeEnv, facts: &FactSet,
    ) -> Result<Option<invocation::SourceConstructorReferenceSelection>, String> {
        invocation::source_constructor_reference_selection(target, functional, inputs,
            current_type, &self.symbols, env, facts)
    }

    pub(crate) fn array_constructor_reference_for_functional_target(
        &self, target:&str, functional:&JavaType, inputs:&[JavaType], current:&str,
        env:&TypeEnv, facts:&FactSet,
    )->Result<Option<invocation::ArrayConstructorReferenceSelection>,String>{
        invocation::array_constructor_reference_selection(target,functional,inputs,current,&self.symbols,env,facts)
    }

    /// The source SAM's declaration identity and specialized Java signature.
    /// Semantic consumers must not replace a co-translated interface with a
    /// similarly named native functional facade.
    pub(crate) fn source_functional_interface_call(&self, ty: &JavaType) -> Option<ResolvedCall> {
        let method = self.symbols.source_functional_interface_method(ty)?;
        let substitutions = functional_interface_type_substitutions(ty, &self.symbols);
        Some(ResolvedCall {
            invocation: None,
            declaring_type: method.declaring_type.clone(),
            rust_name: method.rust_name.clone(),
            kind: CallKind::Instance,
            type_args: Vec::new(),
            return_type: substitute_method_type_variables(&method.return_type, &substitutions),
            arg_target_types: method
                .params
                .iter()
                .map(|param| substitute_method_type_variables(&param.ty, &substitutions))
                .collect(),
            arg_coercions: Vec::new(),
        })
    }

    pub(crate) fn source_type_name<'a>(&'a self, type_name: &'a str) -> &'a str {
        self.symbols.source_type_name(type_name)
    }

    /// Conservative absence proof for a bare static-import method name.
    /// Unknown inherited declarations cannot donate the imported owner.
    pub(crate) fn unqualified_source_method_name_present(
        &self, lexical_owner: &str, name: &str,
    ) -> Option<bool> {
        self.symbols.current_unique_original_owner(lexical_owner)?;
        if self.symbols.methods_for_unqualified_call(lexical_owner).iter()
            .any(|method| method.java_name == name) {
            return Some(true);
        }
        let mut pending = self.symbols.lexical_type_scope(lexical_owner);
        let mut seen = HashSet::new();
        while let Some(owner) = pending.pop() {
            let owner = self.symbols.source_type_name(&owner).to_string();
            if !seen.insert(owner.clone()) { continue; }
            if !self.symbols.kind_by_type.contains_key(&owner) { return None; }
            for parent in self.symbols.extends_by_type.get(&owner).into_iter()
                .chain(self.symbols.implements_by_type.get(&owner).into_iter().flatten()) {
                if self.symbols.source_type_kind(parent).is_some() {
                    pending.push(parent.clone());
                } else if !matches!(parent.as_str(), "Object" | "java.lang.Object") {
                    return None;
                }
            }
        }
        Some(false)
    }

    /// Select a SOURCE declaration in a Java TYPE position. VALUE locals and
    /// fields with the same spelling do not shadow a cast/new type name.
    /// This grants declaration identity only, never a header or conversion.
    pub(crate) fn selected_source_type_in_body(
        &self, name: &str, lexical_owner: &str, env: &TypeEnv,
    ) -> Option<String> {
        let prefix = name.split('.').next()?;
        if env.is_type_parameter_name(name) || env.is_type_parameter_name(prefix) {
            return None;
        }
        let lexical = self.symbols.source_type_name(lexical_owner);
        self.symbols.current_unique_original_owner(lexical)?;
        let owner = self.symbols.source_type_name_in_body(name, lexical, env)?;
        self.symbols.current_unique_original_owner(&owner)?;
        Some(owner)
    }

    // Nested TYPE selector pseudo-fields share the legacy symbol table, but
    // never the Java VALUE namespace. Exact spelling is required here; a
    // compatibility snake-case match cannot hide an imported type owner.
    fn has_exact_source_value_field(&self, owner: &str, name: &str) -> bool {
        let mut pending = vec![self.symbols.source_type_name(owner).to_string()];
        let mut seen = HashSet::new();
        while let Some(owner) = pending.pop() {
            if !seen.insert(owner.clone()) { continue; }
            if self.symbols.fields_by_type.get(&owner).into_iter().flatten()
                .any(|field| !field.is_type_selector && field.java_name == name)
            { return true; }
            for parent in self.symbols.extends_by_type.get(&owner).into_iter()
                .chain(self.symbols.implements_by_type.get(&owner).into_iter().flatten())
            { pending.push(self.symbols.source_type_name(parent).to_string()); }
        }
        false
    }

    /// Select a type-expression owner in its actual Java lexical namespace.
    /// Inventory leaf-name uniqueness is deliberately not a lookup rule here.
    /// The caller supplies imports from the original callable's unit.
    pub(crate) fn selected_type_expression_owner(
        &self, receiver: &Expr, current_type: &str, env: &TypeEnv,
        imports: &[crate::java_ir::ImportDecl],
    ) -> Option<String> {
        self.selected_type_expression_owner_in_declaring_scope(receiver, current_type, current_type, env, imports)
    }

    pub(crate) fn selected_type_expression_owner_in_declaring_scope(
        &self, receiver: &Expr, current_type: &str, field_environment_owner: &str,
        env: &TypeEnv, imports: &[crate::java_ir::ImportDecl],
    ) -> Option<String> {
        let mut trace_written = None;
        let mut trace_reason = "no-type-owner";
        let selected = (|| {
        let parts = field_access_segments(receiver)?;
        let written = parts.join(".");
        if trace_field_owner_enabled() { trace_written = Some(compact_field_owner_name(&written)); }
        let root = written.split('.').next()?;
        let lexical_field = self.symbols.lexical_type_scope(current_type).iter()
            .any(|owner| self.has_exact_source_value_field(owner, root));
        let same_field_scope = self.symbols.source_type_name(current_type)
            == self.symbols.source_type_name(field_environment_owner);
        let mut pending = self.symbols.lexical_type_scope(current_type);
        let mut visited = HashSet::new();
        let mut complete_field_scope = true;
        while let Some(owner) = pending.pop() {
            let owner = self.symbols.source_type_name(&owner).to_string();
            if !visited.insert(owner.clone()) { continue; }
            if !self.symbols.kind_by_type.contains_key(&owner) { continue; }
            for parent in self.symbols.extends_by_type.get(&owner).into_iter()
                .chain(self.symbols.implements_by_type.get(&owner).into_iter().flatten())
            {
                if self.symbols.source_type_kind(parent).is_some() { pending.push(parent.clone()); }
                else if !matches!(parent.as_str(), "Object" | "java.lang.Object") { complete_field_scope = false; }
            }
        }
        // An emitted child may add fields to the physical environment of a
        // copied default body. Ignore only a positively identified child field
        // when the declaring lexical source field scope is complete.
        let child_only_field = !same_field_scope && complete_field_scope
            && self.has_exact_source_value_field(field_environment_owner, root);
        if env.scoped_type_prefix_bindings().is_some_and(|scope|scope.is_value_prefix(root)) || env.local_type(root).is_some() || lexical_field
            || (env.field_type_exact(root).is_some() && !child_only_field)
            || env.is_type_parameter_name(root) { trace_reason = "value-or-binder-prefix"; return None; }
        // A member type of the current/enclosing declaration shadows imports.
        // The symbol table includes only certified inherited member aliases.
        let lexical = env.active_local_type_owner(root).map(str::to_string).or_else(||self.symbols.lexical_source_type_name(root,current_type));
        if env.local_type_prefix_blocks(root) && env.active_local_type_owner(root).is_none(){trace_reason="unproved-local-type-prefix";return None;}
        let imported = imports.iter().filter(|import| !import.is_static
            && !import.is_wildcard && import.path.rsplit('.').next() == Some(root))
            .map(|import| import.path.as_str()).collect::<std::collections::BTreeSet<_>>();
        if lexical.is_none() && imported.len() > 1 { trace_reason = "ambiguous-imports"; return None; }
        let scoped=env.scoped_type_prefix_bindings().and_then(|scope|scope.get(root));
        if scoped==Some(None){trace_reason="ambiguous-scoped-type-prefix";return None;}
        let selected_root=env.active_local_type_owner(root).map(str::to_string)
            .or_else(||scoped.flatten().map(str::to_string)).or(lexical)
            .or_else(|| imported.first().map(|owner|(*owner).to_string()))
            .or_else(||{
                let owner=self.symbols.source_type_name(current_type);let package=self.symbols.package_by_owner.get(owner)?;
                self.symbols.top_level_by_package.get(&(package.clone(),root.to_string()))?.clone()
            }).or_else(||(env.scoped_type_prefix_bindings().is_none()).then(||env.static_type_alias(root)).flatten()
                .filter(|owner|self.symbols.source_type_kind(owner).is_none()).map(str::to_string));
        let mut package_prefix=selected_root.is_none();
        let mut selected=if let Some(owner)=selected_root{self.symbols.source_type_name(&owner).to_string()}
            else if written.contains('.'){root.to_string()}else{return None;};
        for segment in written.split('.').skip(1){
            if !package_prefix&&self.has_exact_source_value_field(&selected,segment){trace_reason="selected-value-field-prefix";return None;}
            let source_prefix=!package_prefix&&self.symbols.source_type_kind(&selected).is_some();
            let written_next=format!("{selected}.{segment}");
            let candidate=(!package_prefix).then(||self.symbols.member_type_owner(&selected,segment)).flatten()
                .unwrap_or_else(||self.symbols.source_type_name(&written_next).to_string());
            if package_prefix&&self.symbols.is_body_local_type(&candidate){selected=written_next;continue;}
            if source_prefix&&self.symbols.source_type_kind(&candidate).is_none(){trace_reason="missing-nested-source-type";return None;}
            if self.symbols.source_type_kind(&candidate).is_some(){package_prefix=false;}
            selected=candidate;
        }
        trace_reason = "selected";
        Some(selected)
        })();
        if trace_field_owner_enabled() {
            trace_field_owner_stage("selected-owner", format_args!(
                "lexical={:?} physical={:?} written={trace_written:?} imports={} static_imports={} result={:?} reason={trace_reason}",
                compact_field_owner_name(current_type), compact_field_owner_name(field_environment_owner),
                imports.len(), imports.iter().filter(|i| i.is_static).count(),
                selected.as_deref().map(compact_field_owner_name),
            ));
            FIELD_OWNER_NEXT_MEMBERSHIP.with(|pending| *pending.borrow_mut() = selected.as_ref()
                .map(|owner| (self as *const Self as usize, owner.clone())));
        }
        selected
    }

    /// Relate a SAM invocation value to its declaring interface's type
    /// arguments before substituting concrete types. Equal instantiations of
    /// independent binders must not collapse their storage domains.
    pub(crate) fn source_functional_value_projections(
        &self,
        ty: &JavaType,
        input: Option<usize>,
    ) -> Option<Vec<(usize, Vec<usize>)>> {
        let method = self.symbols.source_functional_interface_method(ty)?;
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
            return None;
        };
        let parameters = self.symbols.type_params_for(name).unwrap_or(&[]);
        let value = match input {
            Some(index) => &method.params.get(index)?.ty,
            None => &method.return_type,
        };
        Some(crate::types::type_parameter_paths(
            value,
            parameters,
            &method.method_type_params,
        ))
    }

    /// Prove the receiver of an unqualified instance call in an anonymous
    /// body. A scoped implementation/helper or inherited member binds before
    /// an enclosing instance. Share this proof between captures and emission.
    pub(crate) fn anonymous_enclosing_call_receiver(
        &self,
        expr: &Expr,
        base: &JavaType,
        methods: &[&MethodDecl],
        enclosing: &[JavaType],
        env: &TypeEnv,
        facts: &FactSet,
    ) -> Option<JavaType> {
        let Expr::Call {
            receiver: None,
            name,
            args,
            resolved: Some(call),
            ..
        } = expr
        else {
            return None;
        };
        if call.kind != CallKind::Instance
            || crate::stdlib::is_known_object_inherited_method(name, args.len())
        {
            return None;
        }
        let arg_types = args
            .iter()
            .map(|arg| infer_expr_type(arg, env))
            .collect::<Vec<_>>();
        let base_name = java_type_simple_name(base);
        if select_scoped_instance_method(methods, name, &arg_types, &base_name, self, env, facts)
            .is_some()
        {
            return None;
        }
        if resolve_same_class_call(
            name,
            &arg_types,
            &self.symbols.methods_for_hierarchy(&base_name),
            &self.symbols,
            facts,
            Some(base),
            env,
        )
        .ok()
        .flatten()
        .is_some()
        {
            return None;
        }
        enclosing
            .iter()
            .rev()
            .find(|outer| {
                self.symbols
                    .source_subtype_distance(
                        &java_type_simple_name(outer),
                        &call.declaring_type,
                        facts,
                    )
                    .is_some()
            })
            .cloned()
    }

    pub(crate) fn source_field_identity(
        &self,
        owner: &str,
        name: &str,
    ) -> Option<(String, String, JavaType)> {
        let canonical = crate::parser::to_snake_case(name);
        self.symbols
            .fields_for_hierarchy(owner)
            .into_iter()
            .find(|field| field_name_matches(field, name, &canonical))
            .map(|field| (field.declaring_type, field.java_name, field.ty))
    }

    pub(crate) fn source_static_field_identity(
        &self,
        owner: &str,
        name: &str,
    ) -> Option<(String, String, JavaType)> {
        let canonical = crate::parser::to_snake_case(name);
        self.symbols
            .fields_for_hierarchy(owner)
            .into_iter()
            .find(|field| field.is_static && field_name_matches(field, name, &canonical))
            .map(|field| (field.declaring_type, field.java_name, field.ty))
    }

    pub(crate) fn source_lexical_field_identity(
        &self,
        owner: &str,
        name: &str,
    ) -> Option<(String, String, JavaType)> {
        let canonical = crate::parser::to_snake_case(name);
        let mut static_context = false;
        for scope in self.symbols.lexical_type_scope(owner) {
            if let Some(field) =
                self.symbols
                    .fields_for_hierarchy(&scope)
                    .into_iter()
                    .find(|field| {
                        field_name_matches(field, name, &canonical)
                            && (!static_context || field.is_static)
                    })
            {
                return Some((field.declaring_type, field.java_name, field.ty));
            }
            static_context |= self.symbols.type_is_static(&scope);
        }
        None
    }

    /// Exact declaration keys for compiler-owned lexical capture receipts.
    /// The legacy compatibility-name lookup above remains a separate API.
    pub(crate) fn source_exact_lexical_field_identity(
        &self,owner:&str,name:&str,
    )->Option<(String,String,JavaType)>{
        let mut static_context=false;
        for scope in self.symbols.lexical_type_scope(owner){
            if let Some(field)=self.symbols.compute_fields_for_hierarchy_in_namespace(&scope, false).into_iter()
                .find(|field|field.java_name==name&&(!static_context||field.is_static)) {
                return Some((field.declaring_type,field.java_name,field.ty));
            }
            static_context|=self.symbols.type_is_static(&scope);
        }
        None
    }

    pub(crate) fn source_field_identity_for_receiver(
        &self,
        receiver: &JavaType,
        name: &str,
    ) -> Option<(String, String, JavaType)> {
        let receiver =
            crate::types::optional_element_type(receiver).unwrap_or_else(|| receiver.clone());
        let owner = java_type_simple_name(&receiver);
        let field = self.symbols.field_for_from(&owner, name, &owner)?;
        Some((
            field.declaring_type.clone(),
            field.java_name.clone(),
            self.symbols.field_type_for_receiver(field, &receiver),
        ))
    }

    pub(crate) fn source_value_field_staticness(&self, owner: &str) -> SourceValueFieldStaticness {
        let mut exact = HashMap::new();
        let mut current = Some(self.symbols.source_type_name(owner).to_string());
        let mut visited = HashSet::new();
        while let Some(owner) = current {
            if !visited.insert(owner.clone()) { break; }
            // Type selectors share this legacy symbol table but never the
            // Java value-field namespace. Filter BEFORE declaration hiding.
            let mut level = HashMap::<String, Option<bool>>::new();
            for field in self.symbols.fields_by_type.get(&owner).into_iter().flatten()
                .filter(|field| !field.is_type_selector)
            {
                level.entry(field.java_name.clone())
                    .and_modify(|prior| { if *prior != Some(field.is_static) { *prior = None; } })
                    .or_insert(Some(field.is_static));
            }
            for (name, value) in level { exact.entry(name).or_insert(value); }
            current = self.symbols.extends_by_type.get(&owner)
                .map(|parent| self.symbols.source_type_name(parent).to_string());
        }
        SourceValueFieldStaticness::from_exact(exact)
    }

}

/// Mutable receiver effects need value declarations, not names of nested
/// types or an unqualified set of static aliases. Exact instance observations
/// take precedence; ambiguous normalized aliases cannot suppress a mutation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SourceValueFieldStaticness {
    exact: HashMap<String, Option<bool>>,
    aliases: HashMap<String, Option<bool>>,
}
impl SourceValueFieldStaticness {
    fn from_exact(exact: HashMap<String, Option<bool>>) -> Self {
        let mut aliases = HashMap::<String, Option<bool>>::new();
        for (name, value) in &exact {
            aliases.entry(crate::parser::to_snake_case(name))
                .and_modify(|prior| { if *prior != *value { *prior = None; } })
                .or_insert(*value);
        }
        Self { exact, aliases }
    }
    pub(crate) fn is_static(&self, name: &str) -> bool {
        // Raw Rust spelling is only an escape of the same Java identifier.
        // Preserve exact declaration priority after removing that escape.
        let name = name.strip_prefix("r#").unwrap_or(name);
        self.exact.get(name).or_else(|| self.aliases.get(name))
            .or_else(|| self.aliases.get(&crate::parser::to_snake_case(name)))
            .copied().flatten().unwrap_or(false)
    }
}

/// Immutable external facts plus the lookup index shared by one resolver run.
///
/// Building `ExternalFactLookupIndex` is proportional to the complete external
/// surface. Rebuilding it for every nested expression made resolution
/// effectively quadratic for large dependency packs such as HTSJDK.
#[derive(Clone)]
struct ResolverExternalFacts<'a> {
    facts: &'a FactSet,
    replay_source_diamond_targets: bool,
    lookup: Arc<ExternalFactLookupIndex<'a>>,
    initializer_permit:Option<Arc<crate::original_java_authority::ResolverInitializerPermit>>,
    initializer_scope:Option<crate::original_java_authority::ResolverInitializerScope>,
    static_member_imports: HashMap<String, Option<String>>,
    type_imports: HashMap<String, Option<String>>,
    type_prefix_imports: Vec<crate::java_ir::ImportDecl>,
}

impl<'a> ResolverExternalFacts<'a> {
    fn with_initializer_permit(mut self,permit:Arc<crate::original_java_authority::ResolverInitializerPermit>)->Self {self.initializer_permit=Some(permit);self}
    fn initializer_prefix_bindings(&self,symbols:&Arc<ProgramSymbols>,owner:&str)->Option<Arc<ScopedTypePrefixBindings>>{
        // Ambient import rows are not initializer authority. Only the exact
        // validated initializer scope supplies this declaration TYPE product.
        let scope=self.initializer_scope.as_ref()?;
        symbols.scoped_type_prefix_bindings(owner,scope.imports())
    }
    fn for_initializer(&self,owner:Option<&crate::original_java_authority::ResolverInitializerOwner>,init:&crate::java_ir::InstanceInitializerDecl)->Option<Self>{
        let scope=self.initializer_permit.as_ref()?.scope(owner?,init)?;
        let imports=scope.imports().to_vec();
        let mut result=self.clone();result.static_member_imports.clear();result.type_imports.clear();
        result.initializer_scope=Some(scope);Some(result.with_import_rows(&imports))
    }

    fn new(facts: &'a FactSet) -> Self {
        Self {
            facts,
            replay_source_diamond_targets: false,
            lookup: Arc::new(facts.external_lookup_index()),
            initializer_permit:None,initializer_scope:None,
            static_member_imports: HashMap::new(),
            type_imports: HashMap::new(),
            type_prefix_imports: Vec::new(),
        }
    }

    fn with_imports(self, program: &Program) -> Self {self.with_import_rows(&program.imports)}
    fn with_import_rows(mut self, imports:&[crate::java_ir::ImportDecl])->Self {
        self.type_prefix_imports=imports.to_vec();
        for import in imports {
            if !import.is_static && !import.is_wildcard {
                if let Some((_, simple)) = import.path.rsplit_once('.') {
                    self.type_imports.entry(simple.to_string())
                        .and_modify(|existing| {
                            if existing.as_deref() != Some(import.path.as_str()) { *existing = None; }
                        })
                        .or_insert_with(|| Some(import.path.clone()));
                }
            }
            if !import.is_static || import.is_wildcard {
                continue;
            }
            let Some((owner, member)) = import.path.rsplit_once('.') else {
                continue;
            };
            self.static_member_imports
                .entry(member.to_string())
                .and_modify(|existing| {
                    if existing.as_deref() != Some(owner) {
                        *existing = None;
                    }
                })
                .or_insert_with(|| Some(owner.to_string()));
        }
        self
    }
}

impl std::ops::Deref for ResolverExternalFacts<'_> {
    type Target = FactSet;

    fn deref(&self) -> &Self::Target {
        self.facts
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadApplicabilityMode {
    FixedArity,
    VariableArity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverloadArgumentConversion {
    Exact,
    PrimitiveWidening,
    Boxing,
    Unboxing,
    BoxingWidening,
    ReferenceWidening,
    GenericInference,
    NullToReference,
    LambdaToFunctionalInterface,
    MethodReferenceToFunctionalInterface,
    UnknownFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverloadRejectionReason {
    ArityMismatch {
        expected: usize,
        actual: usize,
        varargs: bool,
    },
    MissingVarargsArrayParam,
    UnprovenInvocation { message: String },
    ArgumentTypeMismatch {
        arg_index: usize,
        actual: JavaType,
        target: JavaType,
    },
    NullToPrimitive {
        arg_index: usize,
        target: JavaType,
    },
    LambdaTargetNotFunctionalInterface {
        arg_index: usize,
        target: JavaType,
    },
    MethodReferenceTargetNotFunctionalInterface {
        arg_index: usize,
        target: JavaType,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadArgumentApplicability {
    arg_index: usize,
    actual: JavaType,
    target: JavaType,
    conversion: OverloadArgumentConversion,
    score: u32,
}

impl OverloadArgumentApplicability {
    pub fn arg_index(&self) -> usize {
        self.arg_index
    }

    pub fn actual(&self) -> &JavaType {
        &self.actual
    }

    pub fn target(&self) -> &JavaType {
        &self.target
    }

    pub fn conversion(&self) -> &OverloadArgumentConversion {
        &self.conversion
    }

    pub fn score(&self) -> u32 {
        self.score
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadApplicabilityReport {
    phase: Option<crate::java_ir::InvocationPhase>,
    mode: Option<OverloadApplicabilityMode>,
    score: Option<u32>,
    arguments: Vec<OverloadArgumentApplicability>,
    rejections: Vec<OverloadRejectionReason>,
}

impl OverloadApplicabilityReport {
    pub fn phase(&self) -> Option<crate::java_ir::InvocationPhase> { self.phase }
    pub fn mode(&self) -> Option<OverloadApplicabilityMode> {
        self.mode
    }

    pub fn score(&self) -> Option<u32> {
        self.score
    }

    pub fn arguments(&self) -> &[OverloadArgumentApplicability] {
        &self.arguments
    }

    pub fn rejections(&self) -> &[OverloadRejectionReason] {
        &self.rejections
    }

    pub fn is_applicable(&self) -> bool {
        self.score.is_some() && self.rejections.is_empty()
    }
}

pub fn resolve_program(program: &Program, diagnostics: DiagnosticBag) -> ResolvedProgram {
    resolve_program_with_source_program(program, diagnostics, program)
}

pub fn resolve_program_with_source_program(
    program: &Program,
    diagnostics: DiagnosticBag,
    source_program: &Program,
) -> ResolvedProgram {
    let source_symbols = source_symbols_from_program(source_program);
    resolve_program_with_source_symbols(program, diagnostics, &source_symbols)
}

pub fn resolve_program_with_source_program_and_facts(
    program: &Program,
    diagnostics: DiagnosticBag,
    source_program: &Program,
    external_facts: &FactSet,
) -> ResolvedProgram {
    let source_symbols = source_symbols_from_program(source_program);
    resolve_program_with_source_symbols_and_facts(
        program,
        diagnostics,
        &source_symbols,
        external_facts,
    )
}

pub fn source_symbols_from_program(source_program: &Program) -> SourceSymbols {
    source_symbols_from_program_mode(source_program, false, None)
}

pub(crate) fn source_symbols_from_canonical_program(source_program: &Program) -> SourceSymbols {
    source_symbols_from_program_mode(source_program, true, None)
}

/// Only the source-owned original-census publication can supply this catalog.
/// The namespace is taken from the catalog itself, not from a replacement
/// caller program or the existing native-Optional canonical-mode boolean.
pub(crate) fn source_symbols_from_prepared_original_types(
    namespace: &Program,
    prepared: std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>,
) -> Result<SourceSymbols, String> {
    if namespace != prepared.namespace() {
        return Err("source-symbol namespace does not match prepared original TYPE catalog".into());
    }
    let retained = std::sync::Arc::clone(&prepared);
    let symbols=source_symbols_from_program_mode(namespace,true,Some(retained));
    // NAME pending is a diagnostic at actual resolution, not a namespace
    // association failure or a panic in the compiler-owned prepared entry.
    Ok(symbols)
}

pub(crate) struct SourceSymbolNamingInputs {
    members: unit_imports::MemberScopes,
    abi: source_abi::InputMembers,
}
pub(crate) struct SourceSymbolNamingResult { naming: source_abi::Naming, constructor_transports: unit_imports::ConstructorTransports }

pub(crate) fn prepare_source_symbol_program_implementation(
    program: &mut Program, canonical: bool, prepared: bool,
) -> (crate::scoped_type_parameters::BinderCatalog, Vec<String>) {
    let catalog = crate::scoped_type_parameters::BinderCatalog::collect(program);
    if !prepared { crate::original_string_type_binding::bind_owned_raw_program(program); }
    let pending = catalog.normalize(program);
    if !canonical { normalize_native_optional_units(&mut [program]); }
    (catalog, pending)
}

pub(crate) fn prepare_source_symbol_names_implementation(
    program: &mut Program, inputs: SourceSymbolNamingInputs,
) -> SourceSymbolNamingResult {
    let mut naming_program = program.clone();
    prepare_symbol_declaration_surface(&mut naming_program);
    let constructor_transports=inputs.members.qualify(program);
    prepare_symbol_declaration_surface(program);
    let naming = source_abi::Naming::from_views(inputs.abi, &naming_program, program);
    let mut counts = ProgramMethodCounts::new();
    for ty in &program.types { collect_program_method_counts(ty, &mut counts); }
    let symbols = ProgramSymbols::from_program(program);
    let mut diagnostics = DiagnosticBag::new();
    for ty in &mut program.types {
        assign_type_rust_names_with_source_symbols(ty, &mut diagnostics, &counts, &symbols, Some(&naming));
    }
    align_inherited_interface_contract_names(program);
    SourceSymbolNamingResult { naming, constructor_transports }
}

fn source_symbols_from_program_mode(
    source_program: &Program, canonical: bool,
    prepared_original_types: Option<std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>>,
) -> SourceSymbols {
    // Capture original HEADER authority while the caller's exact input is
    // still intact. Later String/binder/nested-name rewrites change spelling.
    let abi_authority=source_abi::InputMembers::capture(source_program,prepared_original_types.as_deref());
    let native_parents=OriginalNativeParentInventory::capture(source_program,prepared_original_types.as_deref());
    let member_scopes=unit_imports::MemberScopes::capture(source_program,prepared_original_types.as_deref());
    let mut symbol_program = source_program.clone();
    // Compatibility binding may perform the first alpha rename. Retain the
    // actual caller declaration-index recipe before that pass so raw summary
    // and primary inputs are normalized (or refused) by the same catalogue.
    let (type_parameter_catalog, mut binder_body_scope_pending) =
        crate::original_java_authority::prepare_source_symbol_program(
            &mut symbol_program, canonical, prepared_original_types.is_some(),
        );
    let materialized = crate::source_constant_plan::census_from_prepared(prepared_original_types.as_ref())
        .and_then(|census| crate::original_java_authority::materialize_source_class_initializers(&mut symbol_program, census));
    if let Err(reason) = materialized { binder_body_scope_pending.push(reason); }
    let naming_result = crate::original_java_authority::prepare_source_symbol_names(
        &mut symbol_program, SourceSymbolNamingInputs { members: member_scopes, abi: abi_authority },
    );
    let abi_naming=naming_result.naming;
    let mut symbols = ProgramSymbols::from_program(&symbol_program);
    naming_result.constructor_transports.install(&symbol_program,&mut symbols);
    symbols.binder_body_scope_pending=binder_body_scope_pending;
    symbols.original_method_selection_replay = prepared_original_types.clone();
    native_parents.install(&symbol_program,&mut symbols);
    SourceSymbols {
        native_optional_units_canonical: canonical,
        replay_source_diamond_targets: false,
        prepared_original_types,
        symbols: std::sync::Arc::new(symbols),
        type_parameter_catalog,
        abi_naming,
    }
}

fn prepare_symbol_declaration_surface(program:&mut Program){
    qualify_nested_type_names(program);
    materialize_inherited_interface_contracts(program);
    fn has_number_parent(ty: &TypeDecl) -> bool {
        matches!(ty.extends.as_deref(), Some("Number" | "java.lang.Number"))
            || ty
                .members
                .iter()
                .any(|member| matches!(member, Member::Type(nested) if has_number_parent(nested)))
    }
    if program.types.iter().any(has_number_parent) {
        let original_symbols = ProgramSymbols::from_program(program);
        materialize_platform_number_defaults(program, &original_symbols);
    }
}

/// Give every method in `program` its overload-disambiguated Rust name.
///
/// The primary program gets this during resolution; **context and summary
/// programs did not**, so a `MethodDecl` reaching lowering from one of them had
/// `rust_name: None` and `source_method_rust_name` fell back to the bare
/// snake-cased Java name. Two overloads then became one Rust method:
///
/// ```text
/// Util::pick_int(1), Util::pick_string("ab")   // static path:   resolved
/// u.inst(1),         u.inst("ab")              // instance path: collapsed
/// ```
///
/// The static path escaped because it re-solves signatures on an isolated
/// one-type program, which does name them. Two answers to one question, which is
/// what [0009](../claude_audits/done/0009-overload-identity-collapses-onto-rust-name.md)
/// is about — and the naming pass was already correct, it was simply not applied
/// here.
///
/// Deliberately does **not** call `qualify_nested_type_names`: these programs
/// are looked up by the names they already carry, and requalifying them would
/// change lookups rather than names.
pub fn assign_rust_names_to_context_program(program: &mut Program) {crate::original_java_authority::assign_initializer_context_names(program);}
pub(crate) fn assign_rust_names_to_context_program_implementation(program: &mut Program) {
    materialize_inherited_interface_contracts(program);
    let mut diagnostics = DiagnosticBag::new();
    let mut program_counts = ProgramMethodCounts::new();
    for ty in &program.types {
        collect_program_method_counts(ty, &mut program_counts);
    }
    for ty in &mut program.types {
        assign_type_rust_names(ty, &mut diagnostics, &program_counts);
    }
    align_inherited_interface_contract_names(program);
}

pub fn resolve_program_with_source_symbols(
    program: &Program,
    diagnostics: DiagnosticBag,
    source_symbols: &SourceSymbols,
) -> ResolvedProgram {
    resolve_program_with_source_symbols_and_facts(
        program,
        diagnostics,
        source_symbols,
        &FactSet::default(),
    )
}

pub fn resolve_program_with_source_symbols_and_facts(
    program: &Program,
    diagnostics: DiagnosticBag,
    source_symbols: &SourceSymbols,
    external_facts: &FactSet,
) -> ResolvedProgram {
    let mut diagnostics = diagnostics;
    let mut program = program.clone();
    for reason in crate::original_string_type_binding::bind_owned_raw_program(&mut program) { diagnostics.error("original_string_type_binding_pending", reason); }
    resolve_program_after_original_type_interpretation(program, diagnostics, source_symbols, external_facts)
}

/// Preserve the completed whole-census TYPE interpretation for an exact
/// recorded input. A stale/foreign frame is rejected BEFORE normalization;
/// it never falls back to singleton rebinding or promotes Unknown to String.
/// Minted only around the actual resolver output after its exact prepared
/// input check. Sibling modules cannot authorize an arbitrary replacement AST.
pub(crate) struct ResolvedClassLiteralPublication<'a> {
    input: &'a Program,
    resolved: &'a Program,
}
impl ResolvedClassLiteralPublication<'_> {
    pub(crate) fn input(&self) -> &Program { self.input }
    pub(crate) fn resolved(&self) -> &Program { self.resolved }
}

/// A completed resolver transformation of an exact prepared input. Only this
/// module may mint the permit; an original site copied onto a replacement AST
/// cannot authorize constructor execution through a sibling-module caller.
pub(crate) struct ResolvedConstructorReplayPublication<'a> {
    input: &'a Program,
    resolved: &'a Program,
}
impl ResolvedConstructorReplayPublication<'_> {
    pub(crate) fn input(&self) -> &Program { self.input }
    pub(crate) fn resolved(&self) -> &Program { self.resolved }
}

pub(crate) fn resolve_prepared_program_with_source_symbols_and_facts(
    program: &Program,
    mut diagnostics: DiagnosticBag,
    source_symbols: &SourceSymbols,
    external_facts: &FactSet,
) -> ResolvedProgram {
    if !source_symbols.prepared_original_types.as_ref()
        .is_some_and(|prepared| prepared.contains_exact_input(program))
    {
        let mut rejected = program.clone();
        crate::java_type_substitution::taint_unproved_original_string_types(&mut rejected);
        diagnostics.error("original_string_type_preparation_mismatch",
            "current resolver input does not match its prepared original-census frame");
        return ResolvedProgram { program: rejected, diagnostics, facts: FactSet::default() };
    }
    if let Some(catalogue) = source_symbols.prepared_original_types.as_ref().and_then(|prepared| prepared.method_selections())
        && let Err(reason) = catalogue.validate_environment()
    {
        diagnostics.error("original_method_selection_environment_stale", reason);
        return ResolvedProgram { program: program.clone(), diagnostics, facts: FactSet::default() };
    }
    // The shared catalogue may target-type an expression only during this
    // exact prepared source resolve.
    let mut checked_symbols = source_symbols.clone();
    checked_symbols.replay_source_diamond_targets = true;
    let mut resolved = resolve_program_after_original_type_interpretation(
        program.clone(), diagnostics, &checked_symbols, external_facts,
    );
    if let Some(prepared) = source_symbols.prepared_original_types.as_ref()
        && let Err(reason) = prepared.publish_resolved_class_literal_schemas(
            ResolvedClassLiteralPublication { input: program, resolved: &resolved.program },
        )
    {
        resolved.diagnostics.error("original_class_literal_resolution_mismatch", reason);
    }
    if let Some(prepared) = source_symbols.prepared_original_types.as_ref()
        && let Err(reason) = prepared.publish_resolved_constructor_replay(
            ResolvedConstructorReplayPublication { input: program, resolved: &resolved.program },
        )
    {
        resolved.diagnostics.error("original_constructor_resolution_mismatch", reason);
    }
    resolved
}

fn resolve_program_after_original_type_interpretation(program:Program,mut diagnostics:DiagnosticBag,source_symbols:&SourceSymbols,external_facts:&FactSet)->ResolvedProgram {
    for reason in &source_symbols.symbols.binder_body_scope_pending { diagnostics.error("original_binder_body_scope_pending",reason.clone()); }

    crate::original_java_authority::resolve_initializer_program(program,diagnostics,source_symbols,external_facts)
}
/// Actual declaration preparation, executed only by the initializer transport
/// entry before it captures current AST addresses for call resolution.
pub(crate) fn prepare_resolver_declarations_implementation(
    mut program:&mut Program,mut diagnostics:&mut DiagnosticBag,source_symbols:&SourceSymbols,
){
    for reason in source_symbols.normalize_type_parameters(&mut program){diagnostics.error("original_binder_body_scope_pending",reason);}
    if !source_symbols.native_optional_units_canonical { normalize_native_optional_units(&mut [&mut program]); }
    if let Err(reason) = crate::source_constant_plan::census_from_prepared(source_symbols.prepared_original_types())
        .and_then(|census| crate::original_java_authority::materialize_source_class_initializers(program,census))
    { diagnostics.error("source_constant_initialization_pending",reason); }
    crate::original_java_authority::prepare_resolver_declaration_surface(program,source_symbols);
    let layouts = {
        let constants = crate::source_constant_plan::SourceConstantViews::from_prepared(
            source_symbols.prepared_original_types(), &[&*program],
        );
        crate::class_initialization::InitializationLayoutCatalog::capture(program,&constants)
    };
    match layouts.and_then(|layouts|crate::original_java_authority::assign_source_local_bindings(program,&layouts)) {
        Ok(()) => {}, Err(reason) => diagnostics.error("source_constant_initializer_layout_pending",reason),
    }
    crate::original_java_authority::prepare_resolver_declaration_names(program,diagnostics,source_symbols);
}

pub(crate) fn prepare_resolver_declaration_surface_implementation(mut program:&mut Program,source_symbols:&SourceSymbols){
    qualify_explicitly_imported_nested_type_names(&mut program);
    qualify_nested_type_names(&mut program);
    let mut inherited_member_types = source_symbols.symbols.inherited_member_type_aliases.clone();
    inherited_member_types.extend(source_type_identity_aliases(&program).inherited);
    fn rewrite_inherited_aliases(ty: &mut TypeDecl, aliases: &HashMap<String, String>) {
        rewrite_type_decl_references(ty, aliases, &HashMap::new());
        for member in &mut ty.members {
            if let Member::Type(nested) = member { rewrite_inherited_aliases(nested, aliases); }
        }
    }
    for ty in &mut program.types { rewrite_inherited_aliases(ty, &inherited_member_types); }
    qualify_imported_jdk_map_entry_implements(&mut program);
    materialize_inherited_interface_contracts(&mut program);
    let symbols = &source_symbols.symbols;
    qualify_inherited_nested_type_names(&mut program, symbols);
    materialize_platform_number_defaults(&mut program, symbols);
}

pub(crate) fn prepare_resolver_declaration_names_implementation(
    program:&mut Program, diagnostics:&mut DiagnosticBag, source_symbols:&SourceSymbols,
){
    let symbols=&source_symbols.symbols;
    let mut program_counts = ProgramMethodCounts::new();
    for ty in &program.types {
        collect_program_method_counts(ty, &mut program_counts);
    }
    let abi_naming=source_symbols.abi_naming.for_program(&program);
    for ty in &mut program.types {
        assign_type_rust_names_with_source_symbols(ty, diagnostics, &program_counts, symbols, Some(&abi_naming));
    }
    align_inherited_interface_contract_names(program);
}

pub(crate) fn resolve_program_after_original_type_interpretation_implementation(
    mut program: Program,
    mut diagnostics: DiagnosticBag,
    source_symbols: &SourceSymbols,
    external_facts: &FactSet,
    initializer_permit:Arc<crate::original_java_authority::ResolverInitializerPermit>,
) -> ResolvedProgram {
    let symbols=&source_symbols.symbols;
    let mut external_facts = ResolverExternalFacts::new(external_facts).with_imports(&program).with_initializer_permit(initializer_permit);
    external_facts.replay_source_diamond_targets = source_symbols.replay_source_diamond_targets;
    let mut resolver_facts = FactSet::default();
    for ty in &mut program.types {
        resolve_type_calls(
            ty,
            symbols,
            &mut diagnostics,
            &mut resolver_facts,
            &external_facts,
        );
    }
    let mut facts = collect_resolved_facts(&program, source_symbols, external_facts.facts);
    facts.extend_from(resolver_facts);
    ResolvedProgram {
        program,
        diagnostics,
        facts,
    }
}

/// Model concrete platform defaults before binding/effect/storage analysis.
/// Keeping delegation in ordinary Java IR lets the existing virtual-call,
/// receiver-mode, exception and narrowing machinery own its complete contract.
/// Complete source-interface abstract surfaces before naming and analysis.
/// Like the platform Number normalization, these are contracts, never bodies.
/// Existing source specialization selects overrides/defaults; native SAMs use
/// the same descriptors as lambda invocation and native callback facades.
fn materialize_inherited_interface_contracts(program: &mut Program) {
    type Additions = Vec<(Vec<usize>, Vec<MethodDecl>)>;
    fn walk(
        types: &[TypeDecl],
        parent_path: &[usize],
        owner: Option<&str>,
        visit: &mut impl FnMut(&TypeDecl, &[usize], &str),
    ) {
        for (index, ty) in types.iter().enumerate() {
            let mut path = parent_path.to_vec();
            path.push(index);
            walk_type(ty, &path, owner, visit);
        }
    }
    fn walk_type(
        ty: &TypeDecl,
        path: &[usize],
        owner: Option<&str>,
        visit: &mut impl FnMut(&TypeDecl, &[usize], &str),
    ) {
        let name = crate::java_naming::source_type_name_in_owner(&ty.name, owner);
        visit(ty, path, &name);
        for (index, member) in ty.members.iter().enumerate() {
            if let Member::Type(child) = member {
                let mut child_path = path.to_vec();
                child_path.push(index);
                walk_type(child, &child_path, Some(&name), visit);
            }
        }
    }
    fn apply(program: &mut Program, additions: Additions) {
        for (path, methods) in additions {
            let mut ty = &mut program.types[path[0]];
            for index in &path[1..] {
                let Member::Type(child) = &mut ty.members[*index] else {
                    unreachable!("interface contract path is a type declaration");
                };
                ty = child;
            }
            ty.members.extend(methods.into_iter().map(Member::Method));
        }
    }
    fn method_key(method: &MethodDecl) -> (String, Vec<String>) {
        (
            method.name.clone(),
            crate::java_signature::erased_param_types(&method.params),
        )
    }
    fn native_contract(parent: &JavaType, span: crate::diagnostics::Span) -> Option<MethodDecl> {
        let JavaType::Named { name, args } = parent else {
            return None;
        };
        let shape = crate::stdlib::functional_interface_shape(name)?;
        let mut args = args.clone();
        if args.is_empty() {
            // A raw native parent has Object at each erased type parameter.
            for source in shape.inputs().iter().copied().chain(shape.returns()) {
                let index = match source {
                    crate::stdlib::FunctionalTypeSource::TypeArgument(index)
                    | crate::stdlib::FunctionalTypeSource::AppliedUnary {
                        argument: index, ..
                    } => Some(index),
                    crate::stdlib::FunctionalTypeSource::Primitive(_) => None,
                };
                if let Some(index) = index {
                    while args.len() <= index {
                        args.push(JavaType::Named {
                            name: "java.lang.Object".into(),
                            args: vec![],
                        });
                    }
                }
            }
        }
        Some(MethodDecl {
            original_type_context: None,
            name: shape.method().into(),
            rust_name: None,
            type_params: vec![],
            type_param_bounds: vec![],
            return_type: shape.return_type(&args)?,
            throws: vec![],
            params: shape
                .input_types(&args)?
                .into_iter()
                .enumerate()
                .map(|(index, ty)| Param {
                    name: format!("arg{index}"),
                    source_name: format!("arg{index}"),
                    ty,
                    is_varargs: false,
                    binding: None,
                })
                .collect(),
            modifiers: vec![
                Modifier::Public,
                Modifier::Abstract,
                Modifier::InheritedContract,
            ],
            body: None,
            span,
        })
    }
    crate::representation_lowering::with_type_decl_lookup_session(|| {
        let symbols = ProgramSymbols::from_program(program);
        let mut additions = Vec::new();
        walk(&program.types, &[], None, &mut |ty, path, owner| {
            if ty.kind != TypeKind::Interface {
                return;
            }
            // Context declarations can still have relative nested names.
            let mut surface = ty.clone();
            surface.name = owner.into();
            let existing = crate::representation_lowering::specialized_interface_instance_contracts(
                program,
                &surface,
                &HashMap::new(),
            );
            let mut keys = existing
                .iter()
                .map(|contract| {
                    let method =
                        crate::representation_lowering::specialized_interface_contract_method(
                            contract,
                        );
                    method_key(&method)
                })
                .collect::<HashSet<_>>();
            let mut methods = Vec::new();
            for edge in ty.extends.iter().chain(&ty.implements) {
                let parent = symbols.member_type_in_owner(
                    &crate::parser::parse_hierarchy_type(edge),
                    owner,
                    &[],
                );
                let JavaType::Named { name, args } = parent else {
                    continue;
                };
                if symbols.kind_by_type.contains_key(&name) {
                    continue;
                }
                let simple = name.rsplit('.').next().unwrap_or(&name);
                let package = match simple {
                    "Runnable" | "Iterable" | "Comparable" => "java.lang",
                    "Comparator" => "java.util",
                    _ => "java.util.function",
                };
                let canonical = format!("{package}.{simple}");
                // Reject qualified foreign lookalikes and explicit foreign
                // imports. A source declaration always took precedence above.
                if (name.contains('.') && name != canonical)
                    || (!name.contains('.')
                        && program.imports.iter().any(|import| {
                            !import.is_static
                                && !import.is_wildcard
                                && import.path.rsplit('.').next() == Some(simple)
                                && import.path != canonical
                        }))
                {
                    continue;
                }
                let Some(method) = native_contract(
                    &JavaType::Named {
                        name: canonical,
                        args,
                    },
                    ty.span,
                ) else {
                    continue;
                };
                if keys.insert(method_key(&method)) {
                    methods.push(method);
                }
            }
            if !methods.is_empty() {
                additions.push((path.to_vec(), methods));
            }
        });
        apply(program, additions);
    });
    // A second immutable walk sees all native parent contracts, including
    // those on a source ancestor declared later in the compilation unit.
    crate::representation_lowering::with_type_decl_lookup_session(|| {
        let mut additions = Vec::new();
        walk(&program.types, &[], None, &mut |ty, path, owner| {
            if ty.kind != TypeKind::Interface {
                return;
            }
            let mut surface = ty.clone();
            surface.name = owner.into();
            let mut keys = ty
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(method) => Some(method_key(method)),
                    _ => None,
                })
                .collect::<HashSet<_>>();
            let mut methods = Vec::new();
            for contract in crate::representation_lowering::specialized_interface_abstract_contracts(
                program, &surface,
            ) {
                let mut method =
                    crate::representation_lowering::specialized_interface_contract_method(
                        &contract,
                    );
                if keys.insert(method_key(&method)) {
                    method.rust_name = None;
                    if !method.modifiers.contains(&Modifier::InheritedContract) {
                        method.modifiers.push(Modifier::InheritedContract);
                    }
                    methods.push(method);
                }
            }
            if !methods.is_empty() {
                additions.push((path.to_vec(), methods));
            }
        });
        apply(program, additions);
    });
}

/// A copied abstract interface surface is not a new Java declaration. Naming
/// it in the child's overload set can produce `encode_object` even though the
/// actual parent contract, used by trait emission, is named `encode`. Wait
/// until original declaration naming has completed, then copy that exact ABI.
fn align_inherited_interface_contract_names(program: &mut Program) {
    fn collect(ty: &TypeDecl, path: &[usize], program: &Program, updates: &mut Vec<(Vec<usize>, usize, String)>) {
        if ty.kind == TypeKind::Interface {
            let contracts = crate::representation_lowering::specialized_interface_abstract_contracts(program, ty);
            let mut candidates = Vec::new();
            for (index, member) in ty.members.iter().enumerate() {
                let Member::Method(method) = member else { continue; };
                if !method.modifiers.contains(&Modifier::InheritedContract) { continue; }
                let mut selected = contracts.iter().filter(|contract| {
                    contract.owner.name != ty.name
                        && !contract.method.modifiers.contains(&Modifier::InheritedContract)
                        && contract.method.span == method.span
                        && contract.method.original_type_context == method.original_type_context
                        && JavaCallableSlotKey::source_method(method)
                            == JavaCallableSlotKey::source_method(
                                &crate::representation_lowering::specialized_interface_contract_method(contract))
                });
                let Some(contract) = selected.next() else { continue; };
                if selected.next().is_some() { continue; }
                candidates.push((index, crate::java_signature::source_method_rust_name(contract.method)));
            }
            for (index, name) in &candidates {
                // A genuine child declaration or another inherited slot may
                // require the existing collision policy. This pass cannot
                // invent an alias that the physical trait does not expose.
                let collision = candidates.iter().filter(|(_, other)| other == name).count() != 1
                    || ty.members.iter().enumerate().any(|(other_index, member)| {
                        other_index != *index && !candidates.iter().any(|(i, _)| *i == other_index)
                            && matches!(member, Member::Method(other)
                                if crate::java_signature::source_method_rust_name(other) == *name)
                    });
                if !collision { updates.push((path.to_vec(), *index, name.clone())); }
            }
        }
        for (index, member) in ty.members.iter().enumerate() {
            if let Member::Type(nested) = member {
                let mut nested_path = path.to_vec();
                nested_path.push(index);
                collect(nested, &nested_path, program, updates);
            }
        }
    }
    let mut updates = Vec::new();
    for (index, ty) in program.types.iter().enumerate() { collect(ty, &[index], program, &mut updates); }
    for (path, index, name) in updates {
        let mut ty = &mut program.types[path[0]];
        for child in &path[1..] {
            let Member::Type(nested) = &mut ty.members[*child] else { unreachable!("type path from unchanged declaration tree"); };
            ty = nested;
        }
        if let Member::Method(method) = &mut ty.members[index] { method.rust_name = Some(name); }
    }
}

fn materialize_platform_number_defaults(program: &mut Program, symbols: &ProgramSymbols) {
    let imported_other_number = program.imports.iter().any(|import| {
        !import.is_static
            && !import.is_wildcard
            && import.path.rsplit('.').next() == Some("Number")
            && import.path != "java.lang.Number"
    });
    fn visit(ty: &mut TypeDecl, symbols: &ProgramSymbols, imported_other_number: bool) {
        for member in &mut ty.members {
            if let Member::Type(nested) = member {
                visit(nested, symbols, imported_other_number);
            }
        }
        if ty.kind != TypeKind::Class {
            return;
        }
        let Some(parent) = ty.extends.as_deref() else {
            return;
        };
        let parent = crate::parser::parse_hierarchy_type(parent);
        let parent = symbols.member_type_in_header(&parent, &ty.name);
        let JavaType::Named { name, args } = parent else {
            return;
        };
        if !args.is_empty()
            || !matches!(name.as_str(), "Number" | "java.lang.Number")
            || (name == "Number" && imported_other_number)
            || symbols.kind_by_type.contains_key(&name)
        {
            return;
        }
        let has_method = |ty: &TypeDecl, name: &str| {
            ty.members.iter().any(|member| {
            matches!(member, Member::Method(method) if method.name == name && method.params.is_empty())
        })
        };
        for (name, primitive) in [
            ("byteValue", PrimitiveType::Byte),
            ("shortValue", PrimitiveType::Short),
        ] {
            if has_method(ty, name) {
                continue;
            }
            let method = crate::java_number_plan::materialized_number_default_method(ty, primitive)
                .expect("only concrete Number narrowing recipes are materialized");
            ty.members.push(Member::Method(method));
        }
        if ty.modifiers.contains(&Modifier::Abstract) {
            // A Java abstract subclass may inherit these abstract declarations
            // without spelling them itself. They are contracts, never bodies.
            for (name, primitive) in [
                ("intValue", PrimitiveType::Int),
                ("longValue", PrimitiveType::Long),
                ("floatValue", PrimitiveType::Float),
                ("doubleValue", PrimitiveType::Double),
            ] {
                if has_method(ty, name) {
                    continue;
                }
                ty.members.push(Member::Method(MethodDecl {
            original_type_context: None,
                    name: name.into(),
                    rust_name: None,
                    type_params: Vec::new(),
                    type_param_bounds: Vec::new(),
                    return_type: JavaType::Primitive(primitive),
                    throws: Vec::new(),
                    params: Vec::new(),
                    modifiers: vec![Modifier::Public, Modifier::Abstract],
                    body: None,
                    span: ty.span,
                }));
            }
        }
    }
    for ty in &mut program.types {
        visit(ty, symbols, imported_other_number);
    }
}

/// Resolve an unqualified nested type inherited from a superclass.
///
/// Java makes static member types available through subclasses, so a method
/// in `Child extends Base` may use `Mode` when the declaration is
/// `Base.Mode`. Lexical nested-name qualification cannot see that relation;
/// the hierarchy index can. Qualifying it before signature planning prevents
/// each generated child module from synthesizing an unrelated external
/// `Mode` facade.
fn qualify_inherited_nested_type_names(program: &mut Program, symbols: &ProgramSymbols) {
    fn aliases_for_owner(owner: &str, symbols: &ProgramSymbols) -> HashMap<String, String> {
        let mut candidates = HashMap::<String, Vec<String>>::new();
        for field in symbols.fields_for_hierarchy(owner) {
            if !field.is_static {
                continue;
            }
            let JavaType::Named { name, args } = &field.ty else {
                continue;
            };
            if !args.is_empty() {
                continue;
            }
            let canonical = symbols.source_type_name(name);
            if !symbols.outer_by_type.contains_key(canonical) {
                continue;
            }
            let simple = canonical.rsplit('.').next().unwrap_or(canonical);
            candidates
                .entry(simple.to_string())
                .or_default()
                .push(canonical.to_string());
        }
        candidates
            .into_iter()
            .filter_map(|(simple, mut names)| {
                names.sort();
                names.dedup();
                (names.len() == 1).then(|| (simple, names.remove(0)))
            })
            .collect::<HashMap<_, _>>()
    }
    fn qualify_type(ty: &mut TypeDecl, symbols: &ProgramSymbols) {
        let aliases = aliases_for_owner(&ty.name, symbols);
        let original_header = (ty.extends.clone(), ty.implements.clone(), ty.type_param_bounds.clone());
        if !aliases.is_empty() { rewrite_type_decl_references(ty, &aliases, &HashMap::new()); }
        (ty.extends, ty.implements, ty.type_param_bounds) = original_header;
        let mut header = HashMap::new();
        for enclosing in symbols.lexical_type_scope(&ty.name).into_iter().skip(1).rev() {
            header.extend(aliases_for_owner(&enclosing, symbols));
        }
        let header = aliases_outside_type_parameter_scope(&header, &ty.type_params);
        rewrite_type_decl_header_references(ty, &header, &HashMap::new());
        for member in &mut ty.members {
            if let Member::Type(nested) = member {
                qualify_type(nested, symbols);
            }
        }
    }

    for ty in &mut program.types {
        qualify_type(ty, symbols);
    }
}

/// Qualify the simple name introduced by an explicit import of a nested Java
/// type (`import p.Owner.Item`) to the source identity `Owner.Item`.
///
/// Ordinary top-level imports intentionally retain their simple spelling, but
/// a nested type needs its owner to select the shared flattened Rust identity
/// (`Owner_Item`).  Leaving it as `Item` causes external-facade synthesis and
/// makes different translation units invent a second Rust type for the same
/// Java declaration.
fn qualify_explicitly_imported_nested_type_names(program: &mut Program) {
    let mut candidates = HashMap::<String, Vec<String>>::new();
    for import in program
        .imports
        .iter()
        .filter(|import| !import.is_static && !import.is_wildcard)
    {
        let segments = import.path.split('.').collect::<Vec<_>>();
        let Some(first_type) = segments
            .iter()
            .position(|segment| segment.chars().next().is_some_and(char::is_uppercase))
        else {
            continue;
        };
        if first_type + 1 >= segments.len() {
            continue;
        }
        let simple = segments.last().expect("non-empty import path").to_string();
        candidates
            .entry(simple)
            .or_default()
            .push(segments[first_type..].join("."));
    }
    let aliases = candidates
        .into_iter()
        .filter_map(|(simple, mut candidates)| {
            candidates.sort();
            candidates.dedup();
            (candidates.len() == 1).then(|| (simple, candidates.remove(0)))
        })
        .collect::<HashMap<_, _>>();
    if aliases.is_empty() {
        return;
    }
    let captured = HashMap::new();
    for ty in &mut program.types {
        rewrite_type_decl_references(ty, &aliases, &captured);
    }
}

fn qualify_imported_jdk_map_entry_implements(program: &mut Program) {
    let imports_map = program
        .imports
        .iter()
        .any(|import| !import.is_static && import.path == "java.util.Map");
    let imports_entry = program
        .imports
        .iter()
        .any(|import| !import.is_static && import.path == "java.util.Map.Entry");
    if !imports_map && !imports_entry {
        return;
    }
    fn source_declares_simple_name(ty: &TypeDecl, simple: &str) -> bool {
        ty.name.rsplit('.').next() == Some(simple)
            || ty.members.iter().any(|member| match member {
                Member::Type(nested) => source_declares_simple_name(nested, simple),
                _ => false,
            })
    }
    let source_declares_map = program
        .types
        .iter()
        .any(|ty| source_declares_simple_name(ty, "Map"));
    let source_declares_entry = program
        .types
        .iter()
        .any(|ty| source_declares_simple_name(ty, "Entry"));
    fn qualify_type(ty: &mut TypeDecl, map: bool, entry: bool) {
        for implemented in &mut ty.implements {
            let head = implemented.split('<').next().unwrap_or(implemented).trim();
            let qualifies = (map && head == "Map.Entry") || (entry && head == "Entry");
            if qualifies {
                *implemented = implemented.replacen(head, "java.util.Map.Entry", 1);
            }
        }
        for member in &mut ty.members {
            if let Member::Type(nested) = member {
                qualify_type(nested, map, entry);
            }
        }
    }
    for ty in &mut program.types {
        qualify_type(
            ty,
            imports_map && !source_declares_map,
            imports_entry && !source_declares_entry,
        );
    }
}

pub fn declaration_facts_from_program(program: &Program) -> FactSet {
    let mut program = program.clone();
    let catalog = crate::scoped_type_parameters::BinderCatalog::collect(&mut program);
    catalog.normalize(&mut program);
    qualify_nested_type_names(&mut program);
    let mut facts = FactSet::default();
    collect_type_capability_facts(&program, &mut facts);
    collect_generic_parameter_variance_facts(&program, &mut facts);
    collect_field_declaration_facts(&program, &mut facts);
    collect_static_final_constant_value_facts(&program, &mut facts);
    collect_method_declaration_effect_facts(&program, &mut facts);
    facts
}

/// Replay only the resolver's deterministic binding annotation on a copy of
/// prepared SOURCE syntax. This grants no invocation or executable authority;
/// callers must still compare the complete original and current declarations.
pub(crate) fn replay_local_binding_annotations(program: &Program) -> Program {
    let mut replay = program.clone();
    assign_local_binding_ids(&mut replay);
    replay
}

fn assign_local_binding_ids(program: &mut Program) {
    let mut layout_context=BindingInitializationLayouts { catalog:None,error:None };
    for ty in &mut program.types {
        assign_local_binding_ids_for_type(ty,&mut layout_context);
    }
}

pub(crate) fn assign_local_binding_ids_with_layouts(
    program:&mut Program,catalog:&crate::class_initialization::InitializationLayoutCatalog,
) -> Result<(),String> {
    let mut layout_context=BindingInitializationLayouts { catalog:Some(catalog),error:None };
    for ty in &mut program.types {
        assign_local_binding_ids_for_type(ty,&mut layout_context);
    }
    layout_context.error.map_or(Ok(()),Err)
}

struct BindingInitializationLayouts<'a> {
    catalog:Option<&'a crate::class_initialization::InitializationLayoutCatalog>,
    error:Option<String>,
}

fn assign_local_binding_ids_for_type(ty: &mut TypeDecl, layout_context: &mut BindingInitializationLayouts<'_>) {
    if layout_context.error.is_some() { return; }
    let (copies,static_copies)=match layout_context.catalog {
        None=>(crate::class_initialization::FieldInitializerCopies::capture(ty),
            crate::class_initialization::StaticInitializerCopies::capture(ty)),
        Some(catalog)=>{
            let layout=match catalog.for_type(ty) {
                Ok(layout)=>layout,
                Err(reason)=>{layout_context.error=Some(reason);return;}
            };
            let copies=crate::class_initialization::FieldInitializerCopies::capture_from_layout(ty,layout.clone());
            let static_copies=crate::class_initialization::StaticInitializerCopies::capture_from_layout(ty,layout.clone());
            if crate::class_initialization::initializer(ty).is_some()
                && (copies.is_none() || (!ty.static_init_blocks.is_empty() && static_copies.is_none())) {
                layout_context.error=Some("class initializer layout changed before binding assignment".into());
                return;
            }
            (copies,static_copies)
        }
    };
    assign_local_binding_ids_for_members(&mut ty.members, copies.as_ref(), layout_context);
    if let Some(copies)=copies {
        if !copies.refresh(ty) && layout_context.catalog.is_some() {
            layout_context.error=Some("class initializer field transport changed during binding assignment".into());
        }
    }
    if let Some(copies)=static_copies {
        if !copies.refresh(ty) && layout_context.catalog.is_some() {
            layout_context.error=Some("class initializer static block transport changed during binding assignment".into());
        }
    }
}

fn assign_local_binding_ids_for_members(members: &mut [Member], copies: Option<&crate::class_initialization::FieldInitializerCopies>, layout_context: &mut BindingInitializationLayouts<'_>) {
    for member in members {
        match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let is_initializer = crate::class_initialization::is_initializer(method);
                let mut occurrences = HashMap::new();
                for param in &mut method.params {
                    param.binding = Some(next_binding_id(
                        BindingKind::Param,
                        &param.source_name,
                        &mut occurrences,
                    ));
                }
                if let Some(body) = &mut method.body {
                    if is_initializer && copies.is_some() {
                        for (ordinal, statement) in body.statements.iter_mut().enumerate() {
                            if !copies.unwrap().contains(ordinal) {
                                assign_local_binding_ids_for_stmt(statement, &mut occurrences, layout_context);
                            }
                        }
                    } else {
                        assign_local_binding_ids_for_block(body, &mut occurrences, layout_context);
                    }
                }
            }
            Member::Constructor(constructor) => {
                let mut occurrences = HashMap::new();
                for param in &mut constructor.params {
                    param.binding = Some(next_binding_id(
                        BindingKind::Param,
                        &param.source_name,
                        &mut occurrences,
                    ));
                }
                if let Some(body) = &mut constructor.body {
                    assign_local_binding_ids_for_block(body, &mut occurrences, layout_context);
                }
            }
            Member::Type(nested) => assign_local_binding_ids_for_type(nested, layout_context),
            Member::Field(field) => {
                if let Some(expr) = &mut field.initializer {
                    assign_local_binding_ids_for_expr(expr, &mut HashMap::new(), layout_context);
                }
            }
            _ => {}
        }
    }
}

fn assign_local_binding_ids_for_block(
    block: &mut Block,
    occurrences: &mut HashMap<(BindingKind, String), usize>,
 layout_context: &mut BindingInitializationLayouts<'_>) {
    for stmt in &mut block.statements {
        assign_local_binding_ids_for_stmt(stmt, occurrences, layout_context);
    }
}

fn assign_local_binding_ids_for_stmt(
    stmt: &mut Stmt,
    occurrences: &mut HashMap<(BindingKind, String), usize>,
 layout_context: &mut BindingInitializationLayouts<'_>) {
    match stmt {
        Stmt::VarDecl {
            source_name,
            binding,
            initializer,
            ..
        } => {
            *binding = Some(next_binding_id(
                BindingKind::Local,
                source_name,
                occurrences,
            ));
            if let Some(expr) = initializer {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for init_stmt in init {
                assign_local_binding_ids_for_stmt(init_stmt, occurrences, layout_context);
            }
            if let Some(expr) = condition {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
            for expr in update {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
            assign_local_binding_ids_for_block(body, occurrences, layout_context);
        }
        Stmt::EnhancedFor {
            source_var_name,
            body,
            binding,
            iterable,
            ..
        } => {
            *binding = Some(next_binding_id(
                BindingKind::LoopVariable,
                source_var_name,
                occurrences,
            ));
            assign_local_binding_ids_for_expr(iterable, occurrences, layout_context);
            assign_local_binding_ids_for_block(body, occurrences, layout_context);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            assign_local_binding_ids_for_expr(condition, occurrences, layout_context);
            assign_local_binding_ids_for_block(then_block, occurrences, layout_context);
            if let Some(else_block) = else_block {
                assign_local_binding_ids_for_block(else_block, occurrences, layout_context);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            assign_local_binding_ids_for_expr(condition, occurrences, layout_context);
            assign_local_binding_ids_for_block(body, occurrences, layout_context);
        }
        Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
            assign_local_binding_ids_for_block(body, occurrences, layout_context);
        }
        Stmt::Switch { selector, cases } => {
            assign_local_binding_ids_for_expr(selector, occurrences, layout_context);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
                    }
                }
                for stmt in &mut case.statements {
                    assign_local_binding_ids_for_stmt(stmt, occurrences, layout_context);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                assign_local_binding_ids_for_stmt(resource, occurrences, layout_context);
            }
            assign_local_binding_ids_for_block(body, occurrences, layout_context);
            for catch in catches {
                catch.binding = Some(next_binding_id(
                    BindingKind::CatchParam,
                    &catch.source_name,
                    occurrences,
                ));
                assign_local_binding_ids_for_block(&mut catch.body, occurrences, layout_context);
            }
            if let Some(finally_block) = finally_block {
                assign_local_binding_ids_for_block(finally_block, occurrences, layout_context);
            }
        }
        Stmt::LocalType(local) => assign_local_binding_ids_for_type(local, layout_context),
        Stmt::Assign { target, value } => {
            assign_local_binding_ids_for_expr(target, occurrences, layout_context);
            assign_local_binding_ids_for_expr(value, occurrences, layout_context);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            assign_local_binding_ids_for_expr(expr, occurrences, layout_context)
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                assign_local_binding_ids_for_expr(arg, occurrences, layout_context);
            }
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn assign_local_binding_ids_for_expr(
    expr: &mut Expr,
    occurrences: &mut HashMap<(BindingKind, String), usize>,
 layout_context: &mut BindingInitializationLayouts<'_>) {
    match expr {
        Expr::Lambda { params, body, ..} => {
            for param in params {
                param.binding = Some(next_binding_id(
                    BindingKind::Local,
                    &param.source_name,
                    occurrences,
                ));
            }
            match body {
                LambdaBody::Expr(expr) => assign_local_binding_ids_for_expr(expr, occurrences, layout_context),
                LambdaBody::Block(body) => assign_local_binding_ids_for_block(body, occurrences, layout_context),
            }
        }
        Expr::FieldAccess(expr, _, _)
        | Expr::Unary { expr, .. }
        | Expr::Cast { expr, .. }
        | Expr::InstanceOf { expr, .. } => assign_local_binding_ids_for_expr(expr, occurrences, layout_context),
        Expr::MethodReference {
            receiver: Some(expr),
            ..
        } => assign_local_binding_ids_for_expr(expr, occurrences, layout_context),
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            assign_local_binding_ids_for_expr(left, occurrences, layout_context);
            assign_local_binding_ids_for_expr(right, occurrences, layout_context);
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                assign_local_binding_ids_for_expr(receiver, occurrences, layout_context);
            }
            for arg in args {
                assign_local_binding_ids_for_expr(arg, occurrences, layout_context);
            }
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            if let Some(qualifier) = qualifier {
                assign_local_binding_ids_for_expr(qualifier, occurrences, layout_context);
            }
            for arg in args {
                assign_local_binding_ids_for_expr(arg, occurrences, layout_context);
            }
            if let Some(members) = body {
                assign_local_binding_ids_for_members(members, None, layout_context);
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
            for expr in initializer.iter_mut().flatten() {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
        }
        Expr::ArrayInitializer(items) => {
            for expr in items {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            for expr in [condition, then_expr, else_expr] {
                assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
            }
        }
        Expr::Switch { selector, cases } => {
            assign_local_binding_ids_for_expr(selector, occurrences, layout_context);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        assign_local_binding_ids_for_expr(expr, occurrences, layout_context);
                    }
                }
                assign_local_binding_ids_for_expr(&mut case.value, occurrences, layout_context);
            }
        }
        _ => {}
    }
}

fn next_binding_id(
    kind: BindingKind,
    name: &str,
    occurrences: &mut HashMap<(BindingKind, String), usize>,
) -> BindingId {
    let key = (kind, name.to_string());
    let occurrence = occurrences.entry(key).or_default();
    let binding = BindingId::new(kind, name, *occurrence);
    *occurrence += 1;
    binding
}

fn collect_method_declaration_effect_facts(program: &Program, facts: &mut FactSet) {
    for ty in &program.types {
        collect_type_method_declaration_effect_facts(ty, facts);
    }
}

fn collect_type_method_declaration_effect_facts(ty: &TypeDecl, facts: &mut FactSet) {
    for member in &ty.members {
        match member {
            Member::Method(method) => {
                let return_nullability = source_summary_method_return_nullability(method);
                if return_nullability != NullabilityState::Unknown || !method.throws.is_empty() {
                    facts.method_effect_facts.push(MethodEffectFact {
                        method: MethodKey::source_method(ty, method),
                        receiver_mutability: ReceiverMutabilityFact::Unknown,
                        return_nullability,
                        thrown: method.throws.clone(),
                        provenance: FactProvenance::ParsedSource,
                    });
                }
            }
            Member::Type(nested) => collect_type_method_declaration_effect_facts(nested, facts),
            _ => {}
        }
    }
}

fn source_summary_method_return_nullability(method: &MethodDecl) -> NullabilityState {
    crate::signature::source_method_return_nullability_constraints(method)
        .into_iter()
        .find_map(|constraint| match constraint {
            crate::signature::SignatureConstraint::RequiredStorageNullability(state) => Some(state),
            _ => None,
        })
        .unwrap_or_else(|| crate::semantic_analysis::method_return_nullability_effect(method))
}

fn qualify_nested_type_names(program: &mut Program) {
    // A Java compilation unit can refer to a nested type through a sibling
    // top-level owner (`FieldInfo.Builder`).  Lexical qualification alone only
    // sees nested types of the declaration currently being rewritten, leaving
    // those references as `Unknown` and later erasing otherwise concrete
    // builder values to `Box<dyn Any>`.
    let mut captured_type_params = HashMap::new();
    for ty in &mut program.types {
        let qualified_name = ty.name.clone();
        materialize_non_static_inner_type_params(
            ty,
            &qualified_name,
            &[],
            &mut captured_type_params,
        );
    }
    let mut compilation_unit_nested = HashMap::new();
    for ty in &program.types {
        collect_compilation_unit_nested_type_aliases(ty, &mut compilation_unit_nested);
    }
    for ty in &mut program.types {
        qualify_nested_type_names_for_type(ty, &compilation_unit_nested, &captured_type_params);
    }
}

#[derive(Debug, Clone)]
struct CapturedInnerTypeParams {
    explicit_arity: usize,
    args: Vec<String>,
}

/// Rust makes the hidden enclosing instance of a non-static Java inner class
/// part of the struct, so the enclosing class's type parameters must also be
/// parameters of that struct.  Java leaves those arguments implicit at inner
/// type use sites; record the expansion here so qualification can materialize
/// them consistently in declarations and references.
fn materialize_non_static_inner_type_params(
    ty: &mut TypeDecl,
    qualified_name: &str,
    inherited: &[String],
    captured: &mut HashMap<String, CapturedInnerTypeParams>,
) {
    let mut effective = ty.type_params.clone();
    for param in inherited {
        if !effective.contains(param) {
            effective.push(param.clone());
            ty.type_params.push(param.clone());
            ty.type_param_bounds.push(None);
        }
    }

    for member in &mut ty.members {
        let Member::Type(nested) = member else {
            continue;
        };
        let nested_simple = source_nested_simple_name(nested);
        let qualified = nested_source_symbol_key(qualified_name,nested);
        let captures_outer = nested.has_enclosing_instance_in(ty.kind);
        let inherited = if captures_outer {
            effective.as_slice()
        } else {
            &[]
        };
        if !inherited.is_empty() {
            let capture_key = nested.compiler_anonymous_origin.as_ref()
                .filter(|origin| origin.retained_iterator_binder().is_some())
                .map_or(qualified.as_str(), |origin| origin.wire_owner());
            captured.insert(
                capture_key.to_owned(),
                CapturedInnerTypeParams {
                    explicit_arity: nested.type_params.len(),
                    args: inherited.to_vec(),
                },
            );
        }
        materialize_non_static_inner_type_params(nested, &qualified, inherited, captured);
    }
}

fn collect_compilation_unit_nested_type_aliases(
    ty: &TypeDecl,
    aliases: &mut HashMap<String, String>,
) {
    let owner_simple = ty.name.rsplit('.').next().unwrap_or(&ty.name);
    for member in &ty.members {
        let Member::Type(nested) = member else {
            continue;
        };
        if nested.compiler_anonymous_origin.is_some() { continue; }
        let nested_simple = source_nested_simple_name(nested);
        let qualified = nested_source_symbol_key(&ty.name,nested);
        let alias=format!("{owner_simple}.{nested_simple}");
        if alias!="java.lang.String"||source_string_platform_collision_binary(nested).is_none(){aliases.insert(alias,qualified.clone());}
        aliases.insert(qualified.clone(), qualified.clone());
        collect_nested_type_path_aliases(
            nested,
            format!("{owner_simple}.{nested_simple}"),
            qualified,
            aliases,
        );
    }
}

fn qualify_nested_type_names_for_type(
    ty: &mut TypeDecl,
    enclosing_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    let mut direct_nested = HashMap::new();
    for member in &ty.members {
        if let Member::Type(nested) = member {
            if nested.compiler_anonymous_origin.is_some() { continue; }
            let nested_simple = source_nested_simple_name(nested);
            let nested_qualified = nested_source_symbol_key(&ty.name,nested);
            direct_nested.insert(nested.name.clone(), nested_qualified.clone());
            collect_nested_type_path_aliases(
                nested,
                nested_simple.to_string(),
                nested_qualified,
                &mut direct_nested,
            );
        }
    }

    let mut visible_nested = enclosing_nested.clone();
    visible_nested.extend(direct_nested.clone());

    let original_header = (ty.extends.clone(), ty.implements.clone(), ty.type_param_bounds.clone());
    rewrite_type_decl_references(ty, &visible_nested, captured_type_params);
    (ty.extends, ty.implements, ty.type_param_bounds) = original_header;
    let header_aliases = aliases_outside_type_parameter_scope(enclosing_nested, &ty.type_params);
    rewrite_type_decl_header_references(ty, &header_aliases, captured_type_params);

    for member in &mut ty.members {
        if let Member::Type(nested) = member {
            if let Some(qualified) = direct_nested.get(&nested.name).cloned() {
                nested.name = qualified;
            }
            qualify_nested_type_names_for_type(nested, &visible_nested, captured_type_params);
        }
    }
}

fn collect_nested_type_path_aliases(
    ty: &TypeDecl,
    reference_prefix: String,
    qualified_prefix: String,
    aliases: &mut HashMap<String, String>,
) {
    for member in &ty.members {
        if let Member::Type(nested) = member {
            if nested.compiler_anonymous_origin.is_some() { continue; }
            let nested_simple = source_nested_simple_name(nested);
            let reference_name = format!("{reference_prefix}.{nested_simple}");
            let qualified_name = nested_source_symbol_key(&qualified_prefix,nested);
            if reference_name!="java.lang.String"||source_string_platform_collision_binary(nested).is_none(){aliases.insert(reference_name.clone(),qualified_name.clone());}
            collect_nested_type_path_aliases(nested, reference_name, qualified_name, aliases);
        }
    }
}

fn aliases_outside_type_parameter_scope<'a>(
    aliases: &'a HashMap<String, String>,
    parameters: &[String],
) -> std::borrow::Cow<'a, HashMap<String, String>> {
    if !parameters.iter().any(|name| aliases.contains_key(name)) {
        return std::borrow::Cow::Borrowed(aliases);
    }
    std::borrow::Cow::Owned(
        aliases
            .iter()
            .filter(|(name, _)| {
                let root = name.split('.').next().unwrap_or(name);
                !parameters.iter().any(|parameter| parameter == root)
            })
            .map(|(name, target)| (name.clone(), target.clone()))
            .collect(),
    )
}

fn rewrite_type_decl_header_references(ty: &mut TypeDecl, direct_nested: &HashMap<String, String>, captured_type_params: &HashMap<String, CapturedInnerTypeParams>) {
    for edge in ty.extends.iter_mut().chain(ty.implements.iter_mut()) {
        // Hierarchy edges are parameterized types too. Qualifying only an
        // exact string key misses both the owner and arguments in I<Nested>,
        // disconnecting override identity/effects from method declarations.
        let original = crate::parser::parse_hierarchy_type(edge);
        let mut qualified = original.clone();
        qualify_nested_java_type(&mut qualified, direct_nested, captured_type_params);
        if qualified != original {
            *edge = crate::java_type_substitution::java_type_text(&qualified);
        }
    }
    for bound in &mut ty.type_param_bounds {
        if let Some(bound) = bound {
            qualify_nested_java_type(bound, direct_nested, captured_type_params);
        }
    }
}

fn rewrite_type_decl_references(
    ty: &mut TypeDecl,
    direct_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    let class_aliases = aliases_outside_type_parameter_scope(direct_nested, &ty.type_params);
    let direct_nested = class_aliases.as_ref();
    rewrite_type_decl_header_references(ty, direct_nested, captured_type_params);
    for member in &mut ty.members {
        match member {
            Member::Field(field) => {
                qualify_nested_java_type(&mut field.ty, direct_nested, captured_type_params);
                if let Some(initializer) = &mut field.initializer {
                    qualify_nested_expr_types(initializer, direct_nested, captured_type_params);
                }
            }
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let member_aliases =
                    aliases_outside_type_parameter_scope(direct_nested, &method.type_params);
                let direct_nested = member_aliases.as_ref();
                qualify_nested_java_type(
                    &mut method.return_type,
                    direct_nested,
                    captured_type_params,
                );
                for bound in &mut method.type_param_bounds {
                    if let Some(bound) = bound {
                        qualify_nested_java_type(bound, direct_nested, captured_type_params);
                    }
                }
                for param in &mut method.params {
                    qualify_nested_java_type(&mut param.ty, direct_nested, captured_type_params);
                }
                for thrown in &mut method.throws {
                    qualify_nested_java_type(thrown, direct_nested, captured_type_params);
                }
                if let Some(body) = &mut method.body {
                    qualify_nested_block_types(body, direct_nested, captured_type_params);
                }
            }
            Member::Constructor(ctor) => {
                let member_aliases =
                    aliases_outside_type_parameter_scope(direct_nested, &ctor.type_params);
                let direct_nested = member_aliases.as_ref();
                for bound in &mut ctor.type_param_bounds {
                    if let Some(bound) = bound {
                        qualify_nested_java_type(bound, direct_nested, captured_type_params);
                    }
                }
                for param in &mut ctor.params {
                    qualify_nested_java_type(&mut param.ty, direct_nested, captured_type_params);
                }
                for thrown in &mut ctor.throws {
                    qualify_nested_java_type(thrown, direct_nested, captured_type_params);
                }
                if let Some(body) = &mut ctor.body {
                    qualify_nested_block_types(body, direct_nested, captured_type_params);
                }
            }
            Member::Type(_) | Member::Unsupported { .. } => {}
        }
    }
    for block in &mut ty.static_init_blocks {
        qualify_nested_block_types(&mut block.block, direct_nested, captured_type_params);
    }
}

fn qualify_nested_block_types(
    block: &mut Block,
    direct_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    // Local classes are lexical declarations, not compilation-unit aliases.
    // Give each genuine declaration its own internal wire owner and publish
    // that binding only from its declaration through the rest of this block.
    // In particular a method-local ByteBuffer must not replace an imported
    // java.nio.ByteBuffer in another method.
    let mut visible = direct_nested.clone();
    for stmt in &mut block.statements {
        if let Stmt::LocalType(local) = stmt
            && let Some(id) = local.original_declaration.as_ref()
            && id.matches_type_declaration(local)
        {
            let raw = id.original_name().to_owned();
            let wire = id.local_wire_name();
            visible.insert(raw, wire.clone());
            visible.insert(local.name.clone(), wire.clone());
            local.name = wire;
        }
        qualify_nested_stmt_types(stmt, &visible, captured_type_params);
    }
}

fn qualify_nested_stmt_types(
    stmt: &mut Stmt,
    direct_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    match stmt {
        Stmt::VarDecl {
            ty, initializer, ..
        } => {
            qualify_nested_java_type(ty, direct_nested, captured_type_params);
            if let Some(initializer) = initializer {
                qualify_nested_expr_types(initializer, direct_nested, captured_type_params);
            }
        }
        Stmt::Assign { target, value } => {
            qualify_nested_expr_types(target, direct_nested, captured_type_params);
            qualify_nested_expr_types(value, direct_nested, captured_type_params);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            qualify_nested_expr_types(expr, direct_nested, captured_type_params);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            qualify_nested_expr_types(condition, direct_nested, captured_type_params);
            qualify_nested_block_types(then_block, direct_nested, captured_type_params);
            if let Some(else_block) = else_block {
                qualify_nested_block_types(else_block, direct_nested, captured_type_params);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            qualify_nested_expr_types(condition, direct_nested, captured_type_params);
            qualify_nested_block_types(body, direct_nested, captured_type_params);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                qualify_nested_stmt_types(stmt, direct_nested, captured_type_params);
            }
            if let Some(condition) = condition {
                qualify_nested_expr_types(condition, direct_nested, captured_type_params);
            }
            for expr in update {
                qualify_nested_expr_types(expr, direct_nested, captured_type_params);
            }
            qualify_nested_block_types(body, direct_nested, captured_type_params);
        }
        Stmt::EnhancedFor {
            var_type,
            iterable,
            body,
            ..
        } => {
            qualify_nested_java_type(var_type, direct_nested, captured_type_params);
            qualify_nested_expr_types(iterable, direct_nested, captured_type_params);
            qualify_nested_block_types(body, direct_nested, captured_type_params);
        }
        Stmt::Switch { selector, cases } => {
            qualify_nested_expr_types(selector, direct_nested, captured_type_params);
            for case in cases {
                for stmt in &mut case.statements {
                    qualify_nested_stmt_types(stmt, direct_nested, captured_type_params);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                qualify_nested_stmt_types(resource, direct_nested, captured_type_params);
            }
            qualify_nested_block_types(body, direct_nested, captured_type_params);
            for catch in catches {
                for ty in &mut catch.types {
                    qualify_nested_java_type(ty, direct_nested, captured_type_params);
                }
                qualify_nested_block_types(&mut catch.body, direct_nested, captured_type_params);
            }
            if let Some(finally_block) = finally_block {
                qualify_nested_block_types(finally_block, direct_nested, captured_type_params);
            }
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                qualify_nested_expr_types(arg, direct_nested, captured_type_params);
            }
        }
        Stmt::LocalType(local) => {
            qualify_nested_type_names_for_type(local, direct_nested, captured_type_params)
        }
        Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
            qualify_nested_block_types(body, direct_nested, captured_type_params)
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn qualify_nested_expr_types(
    expr: &mut Expr,
    direct_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    match expr {
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::Unary { expr: receiver, .. } => {
            qualify_nested_expr_types(receiver, direct_nested, captured_type_params);
        }
        Expr::ArrayAccess(array, index)
        | Expr::Binary {
            left: array,
            right: index,
            ..
        } => {
            qualify_nested_expr_types(array, direct_nested, captured_type_params);
            qualify_nested_expr_types(index, direct_nested, captured_type_params);
        }
        Expr::ArrayCreation {
            element_type,
            dimensions,
            initializer,
        } => {
            qualify_nested_java_type(element_type, direct_nested, captured_type_params);
            for expr in dimensions {
                qualify_nested_expr_types(expr, direct_nested, captured_type_params);
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    qualify_nested_expr_types(expr, direct_nested, captured_type_params);
                }
            }
        }
        Expr::ArrayInitializer(values) => {
            for expr in values {
                qualify_nested_expr_types(expr, direct_nested, captured_type_params);
            }
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            qualify_nested_expr_types(condition, direct_nested, captured_type_params);
            qualify_nested_expr_types(then_expr, direct_nested, captured_type_params);
            qualify_nested_expr_types(else_expr, direct_nested, captured_type_params);
        }
        Expr::Switch { selector, cases } => {
            qualify_nested_expr_types(selector, direct_nested, captured_type_params);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        qualify_nested_expr_types(expr, direct_nested, captured_type_params);
                    }
                }
                qualify_nested_expr_types(&mut case.value, direct_nested, captured_type_params);
            }
        }
        Expr::Call {
            receiver,
            args,
            type_args,
            ..
        } => {
            for ty in type_args {
                qualify_nested_java_type(ty, direct_nested, captured_type_params);
            }
            if let Some(receiver) = receiver {
                qualify_nested_expr_types(receiver, direct_nested, captured_type_params);
            }
            for arg in args {
                qualify_nested_expr_types(arg, direct_nested, captured_type_params);
            }
        }
        Expr::New { ty, args, body, .. } => {
            qualify_nested_java_type(ty, direct_nested, captured_type_params);
            for arg in args {
                qualify_nested_expr_types(arg, direct_nested, captured_type_params);
            }
            if let Some(members) = body {
                for member in members {
                    match member {
                        Member::Field(field) => {
                            qualify_nested_java_type(
                                &mut field.ty,
                                direct_nested,
                                captured_type_params,
                            );
                            if let Some(initializer) = &mut field.initializer {
                                qualify_nested_expr_types(
                                    initializer,
                                    direct_nested,
                                    captured_type_params,
                                );
                            }
                        }
                        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                            qualify_nested_java_type(
                                &mut method.return_type,
                                direct_nested,
                                captured_type_params,
                            );
                            for param in &mut method.params {
                                qualify_nested_java_type(
                                    &mut param.ty,
                                    direct_nested,
                                    captured_type_params,
                                );
                            }
                            if let Some(body) = &mut method.body {
                                qualify_nested_block_types(
                                    body,
                                    direct_nested,
                                    captured_type_params,
                                );
                            }
                        }
                        Member::Constructor(ctor) => {
                            for param in &mut ctor.params {
                                qualify_nested_java_type(
                                    &mut param.ty,
                                    direct_nested,
                                    captured_type_params,
                                );
                            }
                            if let Some(body) = &mut ctor.body {
                                qualify_nested_block_types(
                                    body,
                                    direct_nested,
                                    captured_type_params,
                                );
                            }
                        }
                        Member::Type(_) | Member::Unsupported { .. } => {}
                    }
                }
            }
        }
        Expr::Cast { ty, expr, .. } | Expr::InstanceOf { ty, expr, .. } => {
            qualify_nested_java_type(ty, direct_nested, captured_type_params);
            qualify_nested_expr_types(expr, direct_nested, captured_type_params);
        }
        Expr::Lambda { params, body, ..} => {
            for param in params {
                if let Some(ty) = &mut param.ty {
                    qualify_nested_java_type(ty, direct_nested, captured_type_params);
                }
            }
            match body {
                LambdaBody::Expr(expr) => {
                    qualify_nested_expr_types(expr, direct_nested, captured_type_params)
                }
                LambdaBody::Block(block) => {
                    qualify_nested_block_types(block, direct_nested, captured_type_params)
                }
            }
        }
        Expr::ClassLiteral(ty, _) => qualify_nested_java_type(ty, direct_nested, captured_type_params),
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

fn qualify_nested_owner_path(name: &str, aliases: &HashMap<String, String>) -> Option<String> {
    if let Some(target) = aliases.get(name) { return Some(target.clone()); }
    let (prefix, member) = name.rsplit_once('.')?;
    qualify_nested_owner_path(prefix, aliases).map(|owner| format!("{owner}.{member}"))
}

fn qualify_nested_java_type(
    ty: &mut JavaType,
    direct_nested: &HashMap<String, String>,
    captured_type_params: &HashMap<String, CapturedInnerTypeParams>,
) {
    match ty {
        JavaType::Intersection(bounds) => {
            for bound in bounds {
                qualify_nested_java_type(bound, direct_nested, captured_type_params);
            }
        }
        JavaType::Named { name, args } => {
            if let Some(qualified) = qualify_nested_owner_path(name, direct_nested) {
                *name = qualified;
            }
            for arg in args.iter_mut() {
                qualify_nested_java_type(arg, direct_nested, captured_type_params);
            }
            if let Some(captured) = captured_type_params.get(name)
                && args.len() == captured.explicit_arity
            {
                args.extend(captured.args.iter().cloned().map(|name| JavaType::Named {
                    name,
                    args: Vec::new(),
                }));
            }
        }
        JavaType::Unknown(name) => {
            if let Some(qualified) = qualify_nested_owner_path(name, direct_nested) {
                *name = qualified;
            }
            if let Some(captured) = captured_type_params.get(name)
                && captured.explicit_arity == 0
            {
                *ty = JavaType::Named {
                    name: name.clone(),
                    args: captured
                        .args
                        .iter()
                        .cloned()
                        .map(|name| JavaType::Named {
                            name,
                            args: Vec::new(),
                        })
                        .collect(),
                };
            }
        }
        JavaType::Array(inner) | JavaType::Nullable(inner) => {
            qualify_nested_java_type(inner, direct_nested, captured_type_params)
        }
        JavaType::Wildcard(Some(bound)) => match bound {
            WildcardBound::Extends(inner) | WildcardBound::Super(inner) => {
                qualify_nested_java_type(inner, direct_nested, captured_type_params)
            }
        },
        JavaType::Void | JavaType::Primitive(_) | JavaType::String | JavaType::Wildcard(None) => {}
    }
}

/// Method-name counts per type, used to decide whether a name needs an overload
/// suffix. Counting only a type's *declared* methods gave a subclass that
/// overrides one of several overloads a different Rust name from the superclass
/// it overrides — same Java method, two names, which breaks the moment dispatch
/// is virtual.
type ProgramMethodCounts = HashMap<String, HashMap<String, usize>>;

fn declared_and_implicit_method_counts(ty: &TypeDecl) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for member in &ty.members {
        if let Member::Method(method) = member {
            *counts.entry(method.name.clone()).or_default() += 1;
        }
    }
    if ty.kind == TypeKind::Enum {
        *counts.entry("valueOf".into()).or_default() += 1;
    }
    counts
}

fn collect_program_method_counts(ty: &TypeDecl, out: &mut ProgramMethodCounts) {
    let counts = declared_and_implicit_method_counts(ty);
    // Index under both names: nested types are stored qualified (`Outer.Inner`)
    // while an `extends` clause usually names them simply (`Inner`).
    let simple = ty.name.rsplit('.').next().unwrap_or(&ty.name).to_string();
    for key in [ty.name.clone(), simple] {
        let entry = out.entry(key).or_default();
        for (name, count) in &counts {
            let slot = entry.entry(name.clone()).or_default();
            *slot = (*slot).max(*count);
        }
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_program_method_counts(nested, out);
        }
    }
}

/// Counts for `ty` including everything it inherits, so an override is named the
/// same way as the method it overrides.
fn method_counts_including_supertypes(
    ty: &TypeDecl,
    program_counts: &ProgramMethodCounts,
) -> HashMap<String, usize> {
    let mut counts = declared_and_implicit_method_counts(ty);
    let mut seen = std::collections::HashSet::new();
    let mut pending = ty.extends.clone().into_iter().collect::<Vec<_>>();
    while let Some(super_name) = pending.pop() {
        let simple = super_name
            .rsplit('.')
            .next()
            .unwrap_or(&super_name)
            .to_string();
        if !seen.insert(simple.clone()) {
            continue;
        }
        for key in [super_name.as_str(), simple.as_str()] {
            if let Some(super_counts) = program_counts.get(key) {
                for (name, count) in super_counts {
                    let entry = counts.entry(name.clone()).or_default();
                    *entry = (*entry).max(*count);
                }
            }
        }
    }
    counts
}

fn assign_type_rust_names(
    ty: &mut TypeDecl,
    diagnostics: &mut DiagnosticBag,
    program_counts: &ProgramMethodCounts,
) {
    assign_type_rust_names_with_naming(ty,diagnostics,program_counts,None)
}
fn assign_type_rust_names_with_naming(
    ty:&mut TypeDecl,diagnostics:&mut DiagnosticBag,program_counts:&ProgramMethodCounts,
    naming:Option<&source_abi::Naming>,
){
    let method_counts = method_counts_including_supertypes(ty, program_counts);
    let mut ctor_count = 0usize;
    for member in &ty.members {
        if let Member::Constructor(_) = member {
            ctor_count += 1;
        }
    }
    assign_type_rust_names_with_counts(ty, diagnostics, program_counts, method_counts, ctor_count,naming)
}

fn assign_type_rust_names_with_source_symbols(
    ty: &mut TypeDecl,
    diagnostics: &mut DiagnosticBag,
    program_counts: &ProgramMethodCounts,
    symbols: &ProgramSymbols,
    naming: Option<&source_abi::Naming>,
) {
    let method_counts = method_counts_including_source_hierarchy(ty, program_counts, symbols);
    let mut ctor_count = 0usize;
    for member in &ty.members {
        if let Member::Constructor(_) = member {
            ctor_count += 1;
        }
    }
    assign_type_rust_names_with_source_symbols_and_counts(
        ty,
        diagnostics,
        program_counts,
        symbols,
        method_counts,
        ctor_count,
        naming,
    )
}

fn method_counts_including_source_hierarchy(
    ty: &TypeDecl,
    program_counts: &ProgramMethodCounts,
    symbols: &ProgramSymbols,
) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for method in symbols.methods_for_hierarchy(&ty.name) {
        *counts.entry(method.java_name).or_default() += 1;
    }
    if counts.is_empty() {
        method_counts_including_supertypes(ty, program_counts)
    } else {
        counts
    }
}

fn assign_type_rust_names_with_counts(
    ty: &mut TypeDecl,
    diagnostics: &mut DiagnosticBag,
    program_counts: &ProgramMethodCounts,
    method_counts: HashMap<String, usize>,
    ctor_count: usize,
    naming: Option<&source_abi::Naming>,
) {
    let extends = ty.extends.clone();
    let naming_params=naming.map(|n|n.params_for_type(ty)).unwrap_or_else(||vec![None;ty.members.len()]);
    for (index,member) in ty.members.iter_mut().enumerate() {
        match member {
            Member::Method(method) => {
                let original=naming_params[index].as_ref().map(|params|std::mem::replace(&mut method.params,params.clone()));
                resolve_method(method, &method_counts, extends.as_deref());
                if let Some(params)=original{method.params=params}
            },
            Member::Constructor(ctor) => {
                let original=naming_params[index].as_ref().map(|params|std::mem::replace(&mut ctor.params,params.clone()));
                // A real owned naming projection, rather than an earlier
                // caller cache, determines this declaration's emitted ABI.
                // Unproved/derived constructors keep their existing policy.
                if original.is_some(){ctor.rust_name=None;}
                resolve_constructor(ctor, ctor_count);
                if let Some(params)=original{ctor.params=params}
            },
            Member::Type(nested) => assign_type_rust_names_with_naming(nested, diagnostics, program_counts,naming),
            Member::Unsupported { reason, .. } => {
                diagnostics.unsupported("unsupported_member", reason.clone());
            }
            _ => {}
        }
    }
    allocate_unique_declared_method_rust_names(ty);
}

fn assign_type_rust_names_with_source_symbols_and_counts(
    ty: &mut TypeDecl,
    diagnostics: &mut DiagnosticBag,
    program_counts: &ProgramMethodCounts,
    symbols: &ProgramSymbols,
    method_counts: HashMap<String, usize>,
    ctor_count: usize,
    naming: Option<&source_abi::Naming>,
) {
    let extends = ty.extends.clone();
    let naming_params=naming.map(|n|n.params_for_type(ty)).unwrap_or_else(||vec![None;ty.members.len()]);
    for (index,member) in ty.members.iter_mut().enumerate() {
        match member {
            Member::Method(method) => {
                let original=naming_params[index].as_ref().map(|params|std::mem::replace(&mut method.params,params.clone()));
                resolve_method(method, &method_counts, extends.as_deref());
                if let Some(params)=original{method.params=params}
            },
            Member::Constructor(ctor) => {
                let original=naming_params[index].as_ref().map(|params|std::mem::replace(&mut ctor.params,params.clone()));
                // A real owned naming projection, rather than an earlier
                // caller cache, determines this declaration's emitted ABI.
                // Unproved/derived constructors keep their existing policy.
                if original.is_some(){ctor.rust_name=None;}
                resolve_constructor(ctor, ctor_count);
                if let Some(params)=original{ctor.params=params}
            },
            Member::Type(nested) => assign_type_rust_names_with_source_symbols(
                nested,
                diagnostics,
                program_counts,
                symbols,
                naming,
            ),
            Member::Unsupported { reason, .. } => {
                diagnostics.unsupported("unsupported_member", reason.clone());
            }
            _ => {}
        }
    }
    allocate_unique_declared_method_rust_names(ty);
}

/// Install real Java parameter keys before compatibility parser spellings.
/// Like ShapeEnv's parameter installer, an alias cannot steal another source
/// parameter, field, static import, or an already-bound local. TypeEnv carries
/// no binding IDs: aliases therefore require one unique declaration candidate.
fn insert_resolver_parameter_types(env: &mut TypeEnv, params: &[Param]) {
    let source_names=params.iter().map(|param|param.source_name.as_str()).collect::<HashSet<_>>();
    for param in params { env.insert_local(param.source_name.clone(),param.ty.clone()); }
    for param in params {
        let alias=param.name.as_str();
        if alias==param.source_name || source_names.contains(alias)
            || params.iter().filter(|other|other.name==alias).count()!=1
            || env.local_type(alias).is_some() || env.field_type_exact(alias).is_some()
            || env.static_member_import_owner(alias).is_some() { continue; }
        env.insert_local(param.name.clone(),param.ty.clone());
    }
}

fn resolve_type_calls(
    ty: &mut TypeDecl,
    symbols: &std::sync::Arc<ProgramSymbols>,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
) {
    let layout=match external_facts.initializer_permit.as_ref() {
        Some(permit)=>match permit.initialization_layout_for_type(ty) {
            Ok(layout)=>layout,
            Err(reason)=>{diagnostics.error("class_initializer_constant_plan_pending",reason);return;}
        },
        None=>None,
    };
    let (copies,static_copies)=match layout {
        Some(layout)=>{
            let copies=crate::class_initialization::FieldInitializerCopies::capture_from_layout(ty,layout.clone());
            let static_copies=crate::class_initialization::StaticInitializerCopies::capture_from_layout(ty,layout.clone());
            if crate::class_initialization::initializer(ty).is_some()
                && (copies.is_none() || (!ty.static_init_blocks.is_empty() && static_copies.is_none())) {
                diagnostics.error("class_initializer_constant_plan_pending","class initializer layout changed before call resolution");
                return;
            }
            (copies,static_copies)
        }
        None=>(crate::class_initialization::FieldInitializerCopies::capture(ty),
            crate::class_initialization::StaticInitializerCopies::capture(ty)),
    };
    let methods = symbols.methods_for_hierarchy(&ty.name);
    let constructors = symbols.constructors_for(&ty.name);
    let mut fields = collect_field_env(ty, symbols);
    let initializer_fields=fields.clone();
    let initializer_owner=external_facts.initializer_permit.as_ref().and_then(|permit|permit.owner_for_type(ty));
    for (raw, owner) in symbols.lexical_source_type_aliases(&ty.name) {
        fields.insert_static_type_alias(raw, owner);
    }
    // Declaration type rewriting alone does not bind an expression receiver
    // such as an explicitly imported Nested.from(...). Carry that unit's
    // unambiguous source imports into the same lexical namespace as locals,
    // fields and method binders; the latter retain their normal precedence.
    for (alias, owner) in &external_facts.type_imports {
        if let Some(owner) = owner
            && symbols.source_type_kind(owner).is_some()
        {
            fields.insert_static_type_alias_if_absent(alias.clone(), symbols.source_type_name(owner));
        }
    }
    if let Some(bindings)=symbols.scoped_type_prefix_bindings(&ty.name,&external_facts.type_prefix_imports) {
        fields.set_scoped_type_prefix_bindings(bindings);
    }
    for member in &mut ty.members {
        match member {
            Member::Field(field) => {
                if let Some(initializer) = &mut field.initializer {
                    // Initializers are executable class-scope expressions,
                    // not constructor bodies. Resolve calls and diamond
                    // target typing with class bounds but no ctor bindings.
                    let mut env = fields.clone();
                    insert_scoped_type_param_bounds(
                        &mut env,
                        &ty.type_params,
                        &ty.type_param_bounds,
                    );
                    resolve_expr_calls_with_target(
                        initializer,
                        &ty.name,
                        symbols,
                        &methods,
                        &mut env,
                        diagnostics,
                        facts,
                        external_facts,
                        Some(&field.name),
                        Some(&field.ty),
                    );
                    apply_target_type_to_constructor_expr(
                        initializer,
                        &field.ty,
                        symbols,
                        external_facts,
                    );
                    resolve_lambda_with_expected_type(
                        initializer,
                        &field.ty,
                        &ty.name,
                        symbols,
                        &methods,
                        &env,
                        diagnostics,
                        facts,
                        external_facts,
                        Some(&field.name),
                    );
                }
            }
            Member::InstanceInitializer(init)=>{
                let scoped=external_facts.for_initializer(initializer_owner.as_ref(),init);
                if (init.original_initializer_context.is_some()||external_facts.initializer_permit.as_ref().is_some_and(|permit|permit.has_verified_program()))&&scoped.is_none(){
                    diagnostics.error("original_initializer_type_scope_pending","initializer TYPE roles lack their exact current resolver scope");
                    continue;
                }
                let external=scoped.as_ref().unwrap_or(external_facts);
                let mut env=initializer_fields.clone();
                // Declaration TYPE bindings use this exact validated initializer
                // import context; never an enclosing constructor/method frame.
                if let Some(bindings)=external.initializer_prefix_bindings(symbols,&ty.name){env.set_scoped_type_prefix_bindings(bindings);}
                insert_scoped_type_param_bounds(&mut env,&ty.type_params,&ty.type_param_bounds);
                if let Some(scope)=&external.initializer_scope {scope.install_aliases(&mut env);}
                let member=init.analysis_frame().name.clone();
                resolve_block_calls(init.body_mut(),&ty.name,symbols,&methods,constructors,&mut env,diagnostics,facts,external,Some(&member),None);
            }
            Member::Method(method) => {
                let is_initializer = crate::class_initialization::is_initializer(method);
                if let Some(body) = &mut method.body {
                    let mut env = fields.clone();
                    env.set_callable_type_scope_span(Some((method.span.start(),method.span.end())));
                    insert_scoped_type_param_bounds(
                        &mut env,
                        &ty.type_params,
                        &ty.type_param_bounds,
                    );
                    insert_scoped_type_param_bounds(
                        &mut env,
                        &method.type_params,
                        &method.type_param_bounds,
                    );
                    insert_resolver_parameter_types(&mut env, &method.params);
                    if is_initializer && copies.is_some() {
                        for (ordinal, statement) in body.statements.iter_mut().enumerate() {
                            if !copies.as_ref().unwrap().contains(ordinal) {
                                resolve_stmt_calls(statement, &ty.name, symbols, &methods,
                                    constructors, &mut env, diagnostics, facts, external_facts,
                                    Some(&method.name), Some(&method.return_type));
                            }
                        }
                    } else {
                    resolve_block_calls(
                        body,
                        &ty.name,
                        symbols,
                        &methods,
                        constructors,
                        &mut env,
                        diagnostics,
                        facts,
                        external_facts,
                        Some(&method.name),
                        Some(&method.return_type),
                    );
                    }
                }
            }
            Member::Constructor(ctor) => {
                if let Some(body) = &mut ctor.body {
                    let mut env = fields.clone();
                    env.set_callable_type_scope_span(Some((ctor.span.start(),ctor.span.end())));
                    insert_scoped_type_param_bounds(
                        &mut env,
                        &ty.type_params,
                        &ty.type_param_bounds,
                    );
                    insert_scoped_type_param_bounds(
                        &mut env,
                        &ctor.type_params,
                        &ctor.type_param_bounds,
                    );
                    insert_resolver_parameter_types(&mut env, &ctor.params);
                    resolve_block_calls(
                        body,
                        &ty.name,
                        symbols,
                        &methods,
                        constructors,
                        &mut env,
                        diagnostics,
                        facts,
                        external_facts,
                        Some("<init>"),
                        None,
                    );
                }
            }
            Member::Type(nested) => {
                resolve_type_calls(nested, symbols, diagnostics, facts, external_facts)
            }
            _ => {}
        }
    }
    if let Some(copies) = copies {
        if !copies.refresh(ty) {
            diagnostics.error("class_initializer_field_producer_changed", "class initializer field transport changed during resolution");
        }
    }
    if let Some(copies) = static_copies {
        if !copies.refresh(ty) {
            diagnostics.error("class_initializer_static_block_producer_changed", "class initializer static block transport changed during resolution");
        }
    }
}

fn resolve_method(
    method: &mut MethodDecl,
    counts: &HashMap<String, usize>,
    direct_superclass: Option<&str>,
) {
    if crate::class_initialization::is_initializer(method) {
        // The ordinary declaration allocator still disambiguates the emitted
        // Rust name against user methods after all methods have been named.
        return;
    }
    let base = crate::parser::to_snake_case(&method.name);
    if source_method_overrides_jdk_input_stream_read_3(method, direct_superclass) {
        method.rust_name = Some("read_3".to_string());
        return;
    }
    // Object.toString() is also an inherited overload when only an
    // argument-taking source declaration is present. Preserve the zero-arg
    // protocol name for both Java dispatch and the emitted Object fallback.
    let overloads_object_to_string = method.name == "toString" && !method.params.is_empty();
    if counts.get(&method.name).copied().unwrap_or(0) <= 1 && !overloads_object_to_string {
        method.rust_name = Some(base);
        return;
    }

    // The zero-argument overload keeps the bare name. Only one overload of a
    // name can take no arguments, so this cannot collide, and the alternative
    // is a trailing underscore (`to_string_encoding_`) from joining an empty
    // suffix.
    if method.params.is_empty() {
        method.rust_name = Some(base);
        return;
    }

    method.rust_name = Some(crate::java_signature::source_method_overload_rust_name(
        method,
    ));
}

fn allocate_unique_declared_method_rust_names(ty: &mut TypeDecl) {
    let mut occupied = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(ctor) => ctor.rust_name.clone(),
            _ => None,
        })
        .collect::<HashSet<_>>();

    for member in &mut ty.members {
        let Member::Method(method) = member else {
            continue;
        };
        let base = method
            .rust_name
            .clone()
            .unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
        let rust_name = crate::java_naming::allocate_rust_ident(&base, &occupied);
        occupied.insert(rust_name.clone());
        method.rust_name = Some(rust_name);
    }
}

fn source_method_overrides_jdk_input_stream_read_3(
    method: &MethodDecl,
    direct_superclass: Option<&str>,
) -> bool {
    method.name == "read"
        && method.params.len() == 3
        && direct_superclass
            .and_then(|name| name.rsplit('.').next())
            .is_some_and(|name| {
                matches!(
                    name,
                    "InputStream"
                        | "FileInputStream"
                        | "ByteArrayInputStream"
                        | "BufferedInputStream"
                        | "DataInputStream"
                        | "GZIPInputStream"
                        | "ZipInputStream"
                        | "ObjectInputStream"
                        | "FilterInputStream"
                        | "PushbackInputStream"
                        | "SequenceInputStream"
                )
            })
        && method.params.first().is_some_and(|param| {
            matches!(
                &param.ty,
                JavaType::Array(element)
                    if matches!(element.as_ref(), JavaType::Primitive(PrimitiveType::Byte))
            )
        })
        && method
            .params
            .get(1)
            .is_some_and(|param| matches!(param.ty, JavaType::Primitive(PrimitiveType::Int)))
        && method
            .params
            .get(2)
            .is_some_and(|param| matches!(param.ty, JavaType::Primitive(PrimitiveType::Int)))
}

fn resolve_constructor(ctor: &mut ConstructorDecl, ctor_count: usize) {
    ctor.rust_name =
        Some(crate::java_signature::source_constructor_rust_name_with_count(ctor, ctor_count));
}

fn insert_scoped_type_param_bounds(
    env: &mut TypeEnv,
    type_params: &[String],
    type_param_bounds: &[Option<JavaType>],
) {
    for (index, name) in type_params.iter().enumerate() {
        env.insert_type_param_bound(
            name.clone(),
            type_param_bounds
                .get(index)
                .and_then(Clone::clone)
                .unwrap_or_else(|| JavaType::Named {
                    name: "Object".to_string(),
                    args: Vec::new(),
                }),
        );
    }
}

#[derive(Debug, Clone)]
struct MethodSymbol {
    inherited_contract: bool,
    original_declaration: Option<crate::original_java_authority::OriginalDeclarationId>,
    declaring_type: String,
    owner_type_params: Vec<String>,
    owner_type_param_bounds: Vec<Option<JavaType>>,
    method_type_params: Vec<String>,
    method_type_param_bounds: Vec<Option<JavaType>>,
    java_name: String,
    rust_name: String,
    params: Vec<Param>,
    return_type: JavaType,
    is_static: bool,
    declared_throws: Vec<JavaType>,
}

#[derive(Debug, Clone)]
struct MethodResolution {
    call: ResolvedCall,
    params: Vec<Param>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConstructorSymbol {
    formal_receipt: Option<unit_imports::ConstructorFormalReceipt>,
    declared_throws: Vec<JavaType>,
    modifiers: Vec<Modifier>,
    implicit_default: bool,
    type_param_bounds: Vec<Option<JavaType>>,
    declaring_type: String,
    outer_type: Option<String>,
    rust_name: String,
    type_params: Vec<String>,
    params: Vec<Param>,
}

#[derive(Debug, Clone)]
struct FieldSymbol {
    declaring_type: String,
    outer_type: Option<String>,
    java_name: String,
    ty: JavaType,
    is_static: bool,
    is_type_selector: bool,
}

fn collect_method_symbols(ty: &TypeDecl) -> Vec<MethodSymbol> {
    let mut methods = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(MethodSymbol {
                inherited_contract: method.modifiers.contains(&Modifier::InheritedContract),
                original_declaration: method.original_type_context.as_ref().and_then(|index| {
                    index.named_declaration_at(method.span, "method_declaration").cloned()
                }),
                declaring_type: ty.name.clone(),
                owner_type_params: ty.type_params.clone(),
                owner_type_param_bounds: ty.type_param_bounds.clone(),
                method_type_params: method.type_params.clone(),
                method_type_param_bounds: method.type_param_bounds.clone(),
                java_name: method.name.clone(),
                rust_name: method
                    .rust_name
                    .clone()
                    .unwrap_or_else(|| crate::parser::to_snake_case(&method.name)),
                params: method.params.clone(),
                return_type: method.return_type.clone(),
                declared_throws: method.throws.clone(),
                is_static: method.modifiers.contains(&Modifier::Static),
            }),
            _ => None,
        })
        .collect::<Vec<_>>();
    // javac supplies this real method without a source MethodDecl. Retain its
    // typed owner/signature so calls use the same graph and effect propagation
    // as declared methods, rather than becoming unresolved external calls.
    if ty.kind == TypeKind::Enum {
        methods.push(MethodSymbol {
            inherited_contract: false,
            original_declaration: None,
            declaring_type: ty.name.clone(),
            owner_type_params: vec![],
            owner_type_param_bounds: vec![],
            method_type_params: vec![],
            method_type_param_bounds: vec![],
            java_name: "valueOf".into(),
            rust_name: crate::java_naming::ENUM_VALUE_OF_RESULT_METHOD.into(),
            params: vec![Param {
                name: "name".into(),
                source_name: "name".into(),
                ty: JavaType::String,
                is_varargs: false,
                binding: None,
            }],
            return_type: JavaType::Named {
                name: ty.name.clone(),
                args: vec![],
            },
            declared_throws: vec![],
            is_static: true,
        });
        // These final inherited Enum methods have no source MethodDecl, but
        // their result types are authoritative at downstream slot/equality
        // boundaries just like the compiler-provided valueOf signature.
        for (java_name, params, return_type) in [
            ("name", vec![], JavaType::String),
            ("ordinal", vec![], JavaType::Primitive(PrimitiveType::Int)),
            ("hashCode", vec![], JavaType::Primitive(PrimitiveType::Int)),
            (
                "getClass",
                vec![],
                JavaType::Named {
                    name: "Class".into(),
                    args: vec![JavaType::Named {
                        name: ty.name.clone(),
                        args: vec![],
                    }],
                },
            ),
            (
                "getDeclaringClass",
                vec![],
                JavaType::Named {
                    name: "Class".into(),
                    args: vec![JavaType::Named {
                        name: ty.name.clone(),
                        args: vec![],
                    }],
                },
            ),
            (
                "compareTo",
                vec![Param {
                    name: "other".into(),
                    source_name: "other".into(),
                    ty: JavaType::Named {
                        name: ty.name.clone(),
                        args: vec![],
                    },
                    is_varargs: false,
                    binding: None,
                }],
                JavaType::Primitive(PrimitiveType::Int),
            ),
        ] {
            methods.push(MethodSymbol {
                inherited_contract: false,
                original_declaration: None,
                declaring_type: ty.name.clone(),
                owner_type_params: vec![],
                owner_type_param_bounds: vec![],
                method_type_params: vec![],
                method_type_param_bounds: vec![],
                java_name: java_name.into(),
                rust_name: crate::parser::to_snake_case(java_name),
                params,
                return_type,
                declared_throws: vec![],
                is_static: false,
            });
        }
    }
    methods
}

fn source_constructor_owner_modifiers(ty:&TypeDecl,outer:Option<&TypeDecl>)->Vec<Modifier> {
    let mut modifiers=ty.modifiers.clone();
    if outer.is_some_and(|owner|matches!(owner.kind,TypeKind::Interface)) {
        for modifier in [Modifier::Public,Modifier::Static] {if !modifiers.contains(&modifier){modifiers.push(modifier);}}
    } else if outer.is_some() && matches!(ty.kind,TypeKind::Record|TypeKind::Enum) && !modifiers.contains(&Modifier::Static) {
        modifiers.push(Modifier::Static);
    }
    modifiers
}

fn collect_constructor_symbols(ty: &TypeDecl, outer: Option<&TypeDecl>) -> Vec<ConstructorSymbol> {
    let mut constructors = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(ctor) => Some(ConstructorSymbol {
                formal_receipt: None,
                declared_throws: ctor.throws.clone(),
                modifiers: ctor.modifiers.clone(),
                implicit_default: false,
                type_param_bounds: ctor.type_param_bounds.clone(),
                declaring_type: ty.name.clone(),
                outer_type: outer.map(|outer| outer.name.clone()),
                rust_name: ctor.rust_name.clone().unwrap_or_else(|| "new".to_string()),
                type_params: ctor.type_params.clone(),
                params: ctor.params.clone(),
            }),
            _ => None,
        })
        .collect::<Vec<_>>();
    if constructors.is_empty() && matches!(ty.kind, TypeKind::Class | TypeKind::Record) {
        constructors.push(ConstructorSymbol {
            formal_receipt: None,
            declared_throws: vec![],
            modifiers: source_constructor_owner_modifiers(ty,outer),
            implicit_default: true,
            type_param_bounds: Vec::new(),
            declaring_type: ty.name.clone(),
            outer_type: outer.map(|outer| outer.name.clone()),
            rust_name: "new".to_string(),
            type_params: Vec::new(),
            params: Vec::new(),
        });
    }
    constructors
}

fn collect_field_symbols(ty: &TypeDecl, outer: Option<&TypeDecl>) -> Vec<FieldSymbol> {
    ty.members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(FieldSymbol {
                declaring_type: ty.name.clone(),
                outer_type: outer.map(|outer| outer.name.clone()),
                java_name: field.name.clone(),
                ty: field.ty.clone(),
                is_static: field.modifiers.contains(&Modifier::Static),
                is_type_selector: false,
            }),
            Member::Type(nested) => Some(FieldSymbol {
                declaring_type: ty.name.clone(),
                outer_type: outer.map(|outer| outer.name.clone()),
                java_name: crate::parser::to_snake_case(nested_simple_type_name(&nested.name)),
                ty: JavaType::Named {
                    name: nested.name.clone(),
                    args: Vec::new(),
                },
                is_static: true,
                is_type_selector: true,
            }),
            _ => None,
        })
        .collect()
}

/// A same-call inventory derived only from the exact original input. It
/// carries declaration/slot authority through controlled source-symbol
/// normalization; normalized type text is never reinterpreted as raw syntax.
#[derive(Default)]
struct OriginalNativeParentInventory {
    entries:Vec<OriginalNativeParentEntry>,
}
struct OriginalNativeParentEntry {
    names:crate::java_ir::SourceTypeNames,
    kind:TypeKind,
    type_param_count:usize,
    parent_count:usize,
    bindings:Vec<(usize,String)>,
}
impl OriginalNativeParentInventory {
    fn capture(
        source_input:&Program,
        prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>,
    )->Self {
        use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType, NativeFacet};
        use crate::original_java_authority::OriginalHierarchySelectedOwner;
        fn declarations<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
            for ty in types {
                out.push(ty);
                for member in &ty.members {
                    if let Member::Type(child) = member {
                        declarations(std::slice::from_ref(child), out);
                    }
                }
            }
        }
        let mut input = vec![]; declarations(&source_input.types, &mut input);
        // A named original declaration may identify only one current owner.
        // The spelling buckets reduce equality comparisons; they grant no
        // identity without the full parser-owned declaration ID comparison.
        let mut origins: HashMap<&str, Vec<&crate::original_java_authority::OriginalDeclarationId>> = HashMap::new();
        let mut owners = HashSet::new();
        for ty in &input {
            // Raw nested declarations retain leaf names. Distinct enclosing
            // owners can each declare Cursor without sharing an identity.
            let owner=ty.source_names.as_ref().map(|names|names.canonical.as_str()).unwrap_or(ty.name.as_str());
            if !owners.insert(owner) { return Self::default(); }
            if let Some(id)=ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()) {
                let same_name=origins.entry(id.original_name()).or_default();
                if same_name.contains(&id) { return Self::default(); }
                same_name.push(id);
            }
        }
        let units = if let Some(saved) = prepared {
            // This check uses the caller's input BEFORE binder normalization,
            // nested-name qualification and controlled member materialization.
            // A copied original ID cannot certify a changed enclosing scope.
            if source_input != saved.namespace() { return Self::default(); }
            saved.units().to_vec()
        } else {
            // One parse per distinct immutable original UNIT, never per
            // query/parent/declaration. Missing/synthetic origins grant none.
            let mut sources = Vec::<Arc<str>>::new();
            for ty in &input {
                if let Some(id) = ty.source_names.as_ref().and_then(|n| n.original_declaration.as_ref()) {
                    let text = id.original_source_arc();
                    if !sources.iter().any(|old| Arc::ptr_eq(old, &text)) { sources.push(text); }
                }
            }
            // This legacy lane admits exactly one complete original unit.
            // Choose its genuine parser image, never a stripped hybrid.
            if sources.len()!=1 {return Self::default();}
            let Some(parsed)=crate::parser::parse_exact_original(&sources[0],source_input) else{return Self::default();};
            let units=vec![parsed.program];
            units
        };
        let refs = units.iter().collect::<Vec<_>>();
        // Prepared headers may contain generated spellings. Their original
        // parent declaration owners travel in the raw-census receipt instead
        // of being rebound as if that generated text were original syntax.
        let hierarchy=prepared.is_none().then(||BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,None).0);
        let mut originals = vec![];
        for unit in &units {
            let mut owners = vec![]; declarations(&unit.types, &mut owners);
            originals.extend(owners.into_iter().map(|owner| (unit, owner)));
        }
        let mut entries=Vec::new();
        for ty in input {
            let Some(names) = ty.source_names.as_ref().filter(|n| n.original_declaration.is_some()) else { continue; };
            let mut matches = originals.iter().filter(|(_, owner)| owner.source_names.as_ref() == Some(names));
            let Some((unit, original)) = matches.next() else { continue; };
            if matches.next().is_some() { continue; }
            let input_parents=ty.extends.iter().chain(&ty.implements).collect::<Vec<_>>();
            let original_parents=original.extends.iter().chain(&original.implements).collect::<Vec<_>>();
            // Both headers are in the pre-normalization input interpretation.
            // This comparison therefore retains every generic argument without
            // treating intrinsic String and generated java.lang.String alike.
            if input_parents!=original_parents { continue; }
            let mut bindings=Vec::new();
            for position in 0..input_parents.len() {
                // This is a Java supertype fact, independent of whether the
                // SOURCE owner's stock base layout can be emitted. The same
                // original edge must select both ArrayList and its String
                // argument before short source spelling can project here.
                if position == 0 && ty.kind == TypeKind::Class && ty.extends.is_some()
                    && let Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module }) =
                        prepared.and_then(|saved| saved.original_selected_string_superclass_owner(
                            names, input_parents.len(),
                        ))
                    && canonical == "java.util.ArrayList" && binary == canonical && module == "java.base"
                {
                    bindings.push((position, canonical.clone()));
                    continue;
                }
                let owner=if let Some(saved)=prepared {
                    saved.original_parent_declaration_owner(names,position,input_parents.len()).cloned()
                } else {
                    match hierarchy.as_ref().and_then(|h|h.original_parent_binding(unit,&names.canonical,position).ok()) {
                        Some(BoundType::Named{owner,..})=>Some(owner),_=>None,
                    }
                };
                let external=match owner {
                    Some(BoundOwner::Native(NativeFacet::Object))=>"java.util.Spliterator".to_owned(),
                    Some(BoundOwner::External(owner))=>owner,
                    _=>continue,
                };
                if matches!(external.as_str(), "java.util.function.Supplier" | "java.util.Iterator")
                    || (prepared.is_some() && matches!(external.as_str(),
                        "java.lang.Iterable" | "java.io.Closeable" | "java.lang.Comparable"))
                    || crate::stdlib::native_interface_constant_field_names(&external).is_some()
                {
                    bindings.push((position,external));
                }
            }
            if !bindings.is_empty() {
                entries.push(OriginalNativeParentEntry {
                    names:names.clone(),kind:ty.kind,type_param_count:ty.type_params.len(),
                    parent_count:input_parents.len(),bindings,
                });
            }
        }
        Self{entries}
    }
    fn install(self,current:&Program,symbols:&mut ProgramSymbols) {
        fn declarations<'a>(types:&'a [TypeDecl],out:&mut Vec<&'a TypeDecl>) {
            for ty in types {
                out.push(ty);
                for member in &ty.members {
                    if let Member::Type(child)=member {declarations(std::slice::from_ref(child),out);}
                }
            }
        }
        let mut actual=Vec::new();declarations(&current.types,&mut actual);
        for entry in self.entries {
            let mut matched=actual.iter().filter(|ty|ty.source_names.as_ref()==Some(&entry.names));
            let Some(ty)=matched.next()else{continue;};
            if matched.next().is_some() || ty.kind!=entry.kind
                ||ty.type_params.len()!=entry.type_param_count
                ||ty.extends.iter().chain(&ty.implements).count()!=entry.parent_count {continue;}
            let Some(id)=entry.names.original_declaration else{continue;};
            for (position,owner) in entry.bindings {
                symbols.original_native_parent_names.push((id.clone(),position,owner));
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ProgramSymbols {
    binder_body_scope_pending:Vec<String>,
    // Original logical METHOD observations only; never current-body/ABI permission.
    original_method_selection_replay: Option<crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    methods_by_type: HashMap<String, Vec<MethodSymbol>>,
    constructors_by_type: HashMap<String, Vec<ConstructorSymbol>>,
    fields_by_type: HashMap<String, Vec<FieldSymbol>>,
    hierarchy_methods_by_type: HashMap<String, Vec<MethodSymbol>>,
    hierarchy_fields_by_type: HashMap<String, Vec<FieldSymbol>>,
    source_hierarchy_walk_by_type: Arc<Mutex<HashMap<String, Vec<(String, u32)>>>>,
    extends_by_type: HashMap<String, String>,
    extends_type_by_type: HashMap<String, JavaType>,
    implements_by_type: HashMap<String, Vec<String>>,
    implements_type_by_type: HashMap<String, Vec<JavaType>>,
    outer_by_type: HashMap<String, String>,
    static_by_type: HashMap<String, bool>,
    canonical_type_names: HashMap<String, String>,
    // Declaration/package scope, distinct from convenience type aliases.
    package_by_owner: HashMap<String, String>,
    // Per-declaration ORIGINAL HEADER bindings for otherwise-unqualified
    // external parent edges. A global simple-name alias is not this proof.
    original_native_parent_names: Vec<(crate::original_java_authority::OriginalDeclarationId, usize, String)>,
    original_declarations_by_type: HashMap<String, crate::original_java_authority::OriginalDeclarationId>,
    // Raw original Java member names belong to one direct lexical owner.
    // They are never a batch-wide convenience/unique-leaf lookup.
    raw_member_types: HashMap<String, std::collections::BTreeMap<String, Option<String>>>,
    body_local_type_roots: HashSet<String>,
    active_original_type_index: Option<Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    original_declaration_conflicts: HashSet<String>,
    // Immutable association lease; every query also revalidates the current inventory.
    original_owner_associations: HashMap<String, crate::original_java_authority::OriginalDeclarationId>,
    // Java source aliases only; excludes canonical_type_names Rust conveniences.
    original_signature_owners: HashMap<String, String>,
    // Unique current declaration association, not an inferred signature/body guess.
    source_method_body_contracts: HashMap<(String, String), Option<(bool, bool)>>,
    top_level_by_package: HashMap<(String, String), Option<String>>,
    inherited_member_type_aliases: HashMap<String, String>,
    inherited_member_type_bindings: HashMap<String, std::collections::BTreeMap<String, Option<String>>>,
    unknown_inherited_member_types: HashSet<String>,
    kind_by_type: HashMap<String, TypeKind>,
    declaration_modifiers_by_type: HashMap<String, Vec<Modifier>>,
    type_params_by_type: HashMap<String, Vec<String>>,
    type_param_bounds_by_type: HashMap<String, Vec<Option<JavaType>>>,
    functional_interfaces: HashSet<String>,
    functional_interface_methods: HashMap<String, MethodSymbol>,
}

impl ProgramSymbols {
    fn from_program(program: &Program) -> Self {
        let mut symbols = Self::default();
        for ty in &program.types {
            symbols.collect_type(ty, None);
        }
        fn record_package(ty: &TypeDecl, package: &str, owners: &mut HashMap<String, String>) {
            owners.insert(ty.name.clone(), package.to_string());
            for member in &ty.members {
                if let Member::Type(child) = member { record_package(child, package, owners); }
            }
        }
        for root in &program.types {
            if root.compiler_anonymous_origin.is_some() { continue; }
            let Some(names) = root.source_names.as_ref()
                .filter(|names| names.original_declaration.is_some()) else { continue; };
            // The original binary name retains the unit package even if the
            // prepared namespace lifts a nested declaration to program.types.
            let (package, _) = names.binary.rsplit_once('.').unwrap_or(("", names.binary.as_str()));
            record_package(root, package, &mut symbols.package_by_owner);
            // Top-level canonical and binary names are identical, including
            // legal '$' characters. Member types differ at the owner separator.
            if names.canonical != names.binary { continue; }
            let simple = names.canonical.rsplit('.').next().unwrap();
            let slot = symbols.top_level_by_package.entry((package.to_string(), simple.to_string()))
                .or_insert_with(|| Some(root.name.clone()));
            if slot.as_deref() != Some(root.name.as_str()) { *slot = None; }
        }
        let identities = source_type_identity_aliases(program);
        symbols.inherited_member_type_aliases = identities.inherited;
        symbols.inherited_member_type_bindings = identities.member_bindings;
        symbols.unknown_inherited_member_types = identities.unknown_inherited;
        for (alias, target) in identities.aliases {
            if let Some(target) = target {
                symbols.original_signature_owners.insert(alias.clone(), target.clone());
                symbols.canonical_type_names.insert(alias, target);
            } else {
                symbols.original_signature_owners.remove(&alias);
                symbols.canonical_type_names.remove(&alias);
            }
        }
        // Save the exact initially unambiguous owner/identity association. This
        // lease is not proof that a cloned current inventory is still unchanged.
        symbols.original_owner_associations = symbols.original_declarations_by_type.iter()
            .filter(|(owner, id)| !symbols.original_declaration_conflicts.contains(*owner) && symbols.original_declarations_by_type.values().filter(|other| *other == *id).count() == 1)
            .map(|(owner, id)| (owner.clone(), id.clone())).collect();
        symbols.canonicalize_source_hierarchy();
        symbols.rebuild_hierarchy_indexes();
        symbols
    }

    fn member_type_in_header(&self, ty: &JavaType, owner: &str) -> JavaType {
        let enclosing = self.outer_by_type.get(owner).map(String::as_str).unwrap_or("");
        self.member_type_in_owner(ty, enclosing, self.type_params_for(owner).unwrap_or(&[]))
    }

    fn canonicalize_source_hierarchy(&mut self) {
        // Collect every declaration before interpreting parent names. A sibling
        // nested parent may be declared later, and a global short-name lookup
        // cannot distinguish two lexical owners' identically named parents.
        // Canonicalize this shared inventory once, so method/field lookup,
        // assignability and generic ancestry all walk the same source edges.
        self.extends_type_by_type = self
            .extends_type_by_type
            .iter()
            .map(|(owner, parent)| (owner.clone(), self.member_type_in_header(parent, owner)))
            .collect();
        self.implements_type_by_type = self
            .implements_type_by_type
            .iter()
            .map(|(owner, parents)| {
                (
                    owner.clone(),
                    parents
                        .iter()
                        .map(|parent| self.member_type_in_header(parent, owner))
                        .collect(),
                )
            })
            .collect();
        self.extends_by_type = self
            .extends_type_by_type
            .iter()
            .map(|(owner, parent)| (owner.clone(), java_type_simple_name(parent)))
            .collect();
        self.implements_by_type = self
            .implements_type_by_type
            .iter()
            .map(|(owner, parents)| {
                (
                    owner.clone(),
                    parents.iter().map(java_type_simple_name).collect(),
                )
            })
            .collect();
    }

    fn rebuild_hierarchy_indexes(&mut self) {
        self.hierarchy_methods_by_type.clear();
        self.hierarchy_fields_by_type.clear();
        let type_names = self
            .canonical_type_names
            .values()
            .cloned()
            .collect::<HashSet<_>>();
        for type_name in type_names {
            self.hierarchy_methods_by_type.insert(
                type_name.clone(),
                self.compute_methods_for_hierarchy(&type_name),
            );
            self.hierarchy_fields_by_type.insert(
                type_name.clone(),
                self.compute_fields_for_hierarchy(&type_name),
            );
        }
    }

    fn collect_type(&mut self, ty: &TypeDecl, outer: Option<&TypeDecl>) {
        let original=ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()).filter(|id|id.matches_declaration_span(ty.span)).cloned()
            .or_else(||self.active_original_type_index.as_ref().and_then(|index|index.named_type_declaration_at(ty.span)).cloned());
        if let Some(id)=original {
            if self.original_declarations_by_type.get(&ty.name).is_some_and(|previous|previous!=&id){self.original_declaration_conflicts.insert(ty.name.clone());}
            self.original_declarations_by_type.insert(ty.name.clone(),id);
        }
        let methods = collect_method_symbols(ty);
        for member in &ty.members {
            let Member::Method(method) = member else { continue; };
            let rust_name = method.rust_name.clone().unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
            let key = (ty.name.clone(), rust_name);
            let abstract_contract = ty.kind == TypeKind::Interface && method.body.is_none()
                && !method.modifiers.contains(&Modifier::Static)
                && !method.modifiers.contains(&Modifier::Private);
            let concrete_class_method = matches!(ty.kind, TypeKind::Class | TypeKind::Enum)
                && method.body.is_some() && !method.modifiers.contains(&Modifier::Static)
                && !method.modifiers.contains(&Modifier::Private);
            self.source_method_body_contracts.entry(key)
                .and_modify(|state| *state = None).or_insert(Some((abstract_contract, concrete_class_method)));
        }
        self.methods_by_type
            .insert(ty.name.clone(), methods.clone());
        self.constructors_by_type
            .entry(ty.name.clone())
            .or_default()
            .extend(collect_constructor_symbols(ty, outer));
        self.fields_by_type
            .entry(ty.name.clone())
            .or_default()
            .extend(collect_field_symbols(ty, outer));
        self.kind_by_type.insert(ty.name.clone(), ty.kind);
        self.declaration_modifiers_by_type.insert(ty.name.clone(), source_constructor_owner_modifiers(ty,outer));
        self.type_params_by_type
            .insert(ty.name.clone(), ty.type_params.clone());
        self.type_param_bounds_by_type
            .insert(ty.name.clone(), ty.type_param_bounds.clone());
        self.static_by_type
            .insert(ty.name.clone(), ty.modifiers.contains(&Modifier::Static));
        self.canonical_type_names
            .insert(ty.name.clone(), ty.name.clone());
        // Batch programs retain per-compilation-unit names even after their
        // aggregate package is erased. Imports still name those original
        // canonical/binary owners; resolve them to the same declaration used
        // for methods, fields and constructors rather than dropping overloads.
        if let Some(names) = &ty.source_names {
            for alias in [&names.canonical, &names.binary] {
                if alias=="java.lang.String"&&source_string_platform_collision_binary(ty).is_some(){continue;}
                self.canonical_type_names
                    .insert(alias.clone(), ty.name.clone());
            }
        }
        if let Some(outer) = outer {
            if let (Some(id),Some(parent_id))=(self.original_declarations_by_type.get(&ty.name),self.original_declarations_by_type.get(&outer.name))
                && ty.compiler_anonymous_origin.is_none() && id.is_direct_type_child_of(parent_id)
                && id.matches_declaration_span(ty.span) && parent_id.matches_declaration_span(outer.span)
                && match (&ty.source_names,&outer.source_names){
                    (Some(names),Some(parent_names))=>names.canonical.rsplit('.').next()==Some(id.original_name())
                        && names.canonical.strip_suffix(&format!(".{}",id.original_name()))==Some(parent_names.canonical.as_str()),
                    _=>self.active_original_type_index.is_some(), // exact original local declaration, no invented canonical name
                }
            {
                let slot = self.raw_member_types.entry(outer.name.clone()).or_default()
                    .entry(id.original_name().to_string()).or_insert_with(|| Some(ty.name.clone()));
                if slot.as_deref() != Some(ty.name.as_str()) { *slot = None; }
            }
            self.outer_by_type
                .insert(ty.name.clone(), outer.name.clone());
            let outer_aliases = self
                .canonical_type_names
                .iter()
                .filter_map(|(alias, source_name)| {
                    (source_name == &outer.name).then(|| alias.clone())
                })
                .collect::<Vec<_>>();
            for outer_alias in outer_aliases {
                if ty.compiler_anonymous_origin.is_some(){continue;}
                let alias=format!("{outer_alias}.{}",source_nested_simple_name(ty));
                if alias=="java.lang.String"&&source_string_platform_collision_binary(ty).is_some(){continue;}
                self.canonical_type_names.insert(alias,ty.name.clone());
            }
        }
        if let Some(declaration) = crate::source_callbacks::declared_single_abstract_method(ty) {
            self.functional_interfaces.insert(ty.name.clone());
            if let Some(method) = methods
                .iter()
                .find(|method| {
                    !method.is_static
                        && method.java_name == declaration.name
                        && method.params == declaration.params
                })
                .cloned()
            {
                self.functional_interface_methods
                    .insert(ty.name.clone(), method);
            }
        }
        self.canonical_type_names
            .insert(crate::parser::to_snake_case(&ty.name), ty.name.clone());
        if let Some(super_type) = &ty.extends {
            let parsed_super_type = crate::parser::parse_type(super_type);
            self.extends_by_type
                .insert(ty.name.clone(), java_type_simple_name(&parsed_super_type));
            self.extends_type_by_type
                .insert(ty.name.clone(), parsed_super_type);
        }
        if !ty.implements.is_empty() {
            let implements_types = ty
                .implements
                .iter()
                .map(|interface| crate::parser::parse_type(interface))
                .collect::<Vec<_>>();
            self.implements_by_type.insert(
                ty.name.clone(),
                implements_types.iter().map(java_type_simple_name).collect(),
            );
            self.implements_type_by_type
                .insert(ty.name.clone(), implements_types);
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                self.collect_type(nested, Some(ty));
            }
        }
        for member in &ty.members {
            match member {
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        let previous=self.active_original_type_index.clone();
                        self.active_original_type_index=method.original_type_context.clone();
                        self.collect_local_types_from_block(body,ty);
                        self.active_original_type_index=previous;
                    }
                }
                Member::Constructor(constructor) => {
                    if let Some(body) = &constructor.body {
                        let previous=self.active_original_type_index.clone();
                        self.active_original_type_index=constructor.original_type_context.clone();
                        self.collect_local_types_from_block(body,ty);
                        self.active_original_type_index=previous;
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_local_types_from_block(&mut self, block: &Block, enclosing_type: &TypeDecl) {
        for stmt in &block.statements {
            self.collect_local_types_from_stmt(stmt, enclosing_type);
        }
    }

    fn collect_local_types_from_stmt(&mut self, stmt: &Stmt, enclosing_type: &TypeDecl) {
        match stmt {
            Stmt::LocalType(local) => {self.collect_type(local, Some(enclosing_type));self.body_local_type_roots.insert(local.name.clone());},
            Stmt::VarDecl {
                initializer: Some(initializer),
                ..
            } => self.collect_local_types_from_expr(initializer, enclosing_type),
            Stmt::Assign { target, value } => {
                self.collect_local_types_from_expr(target, enclosing_type);
                self.collect_local_types_from_expr(value, enclosing_type);
            }
            Stmt::Expr(expr) | Stmt::Throw(expr) => {
                self.collect_local_types_from_expr(expr, enclosing_type);
            }
            Stmt::Return(Some(expr)) => {
                self.collect_local_types_from_expr(expr, enclosing_type);
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.collect_local_types_from_expr(condition, enclosing_type);
                self.collect_local_types_from_block(then_block, enclosing_type);
                if let Some(else_block) = else_block {
                    self.collect_local_types_from_block(else_block, enclosing_type);
                }
            }
            Stmt::While {
                condition, body, ..
            }
            | Stmt::DoWhile {
                condition, body, ..
            } => {
                self.collect_local_types_from_expr(condition, enclosing_type);
                self.collect_local_types_from_block(body, enclosing_type);
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                for stmt in init {
                    self.collect_local_types_from_stmt(stmt, enclosing_type);
                }
                if let Some(condition) = condition {
                    self.collect_local_types_from_expr(condition, enclosing_type);
                }
                for expr in update {
                    self.collect_local_types_from_expr(expr, enclosing_type);
                }
                self.collect_local_types_from_block(body, enclosing_type);
            }
            Stmt::EnhancedFor { iterable, body, .. } => {
                self.collect_local_types_from_expr(iterable, enclosing_type);
                self.collect_local_types_from_block(body, enclosing_type);
            }
            Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
                self.collect_local_types_from_block(body, enclosing_type)
            }
            Stmt::Switch {
                selector, cases, ..
            } => {
                self.collect_local_types_from_expr(selector, enclosing_type);
                for case in cases {
                    for stmt in &case.statements {
                        self.collect_local_types_from_stmt(stmt, enclosing_type);
                    }
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                for resource in resources {
                    self.collect_local_types_from_stmt(resource, enclosing_type);
                }
                self.collect_local_types_from_block(body, enclosing_type);
                for catch in catches {
                    self.collect_local_types_from_block(&catch.body, enclosing_type);
                }
                if let Some(finally_block) = finally_block {
                    self.collect_local_types_from_block(finally_block, enclosing_type);
                }
            }
            Stmt::ConstructorInvocation { args, .. } => {
                for arg in args {
                    self.collect_local_types_from_expr(arg, enclosing_type);
                }
            }
            _ => {}
        }
    }

    fn collect_local_types_from_expr(&mut self, expr: &Expr, enclosing_type: &TypeDecl) {
        match expr {
            Expr::FieldAccess(receiver, _, _)
            | Expr::MethodReference {
                receiver: Some(receiver),
                ..
            }
            | Expr::Unary { expr: receiver, .. } => {
                self.collect_local_types_from_expr(receiver, enclosing_type);
            }
            Expr::ArrayAccess(array, index)
            | Expr::Binary {
                left: array,
                right: index,
                ..
            } => {
                self.collect_local_types_from_expr(array, enclosing_type);
                self.collect_local_types_from_expr(index, enclosing_type);
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for expr in dimensions {
                    self.collect_local_types_from_expr(expr, enclosing_type);
                }
                if let Some(initializer) = initializer {
                    for expr in initializer {
                        self.collect_local_types_from_expr(expr, enclosing_type);
                    }
                }
            }
            Expr::ArrayInitializer(dimensions) => {
                for expr in dimensions {
                    self.collect_local_types_from_expr(expr, enclosing_type);
                }
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.collect_local_types_from_expr(condition, enclosing_type);
                self.collect_local_types_from_expr(then_expr, enclosing_type);
                self.collect_local_types_from_expr(else_expr, enclosing_type);
            }
            Expr::Switch { selector, cases } => {
                self.collect_local_types_from_expr(selector, enclosing_type);
                for case in cases {
                    for label in &case.labels {
                        if let SwitchLabel::Expr(expr) = label {
                            self.collect_local_types_from_expr(expr, enclosing_type);
                        }
                    }
                    self.collect_local_types_from_expr(&case.value, enclosing_type);
                }
            }
            Expr::Call { receiver, args, .. } => {
                if let Some(receiver) = receiver {
                    self.collect_local_types_from_expr(receiver, enclosing_type);
                }
                for arg in args {
                    self.collect_local_types_from_expr(arg, enclosing_type);
                }
            }
            Expr::New {
                qualifier,
                args,
                body,
                ..
            } => {
                if let Some(qualifier) = qualifier {
                    self.collect_local_types_from_expr(qualifier, enclosing_type);
                }
                for arg in args {
                    self.collect_local_types_from_expr(arg, enclosing_type);
                }
                if let Some(members) = body {
                    self.collect_local_types_from_members(members, enclosing_type);
                }
            }
            Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
                self.collect_local_types_from_expr(expr, enclosing_type);
            }
            Expr::Lambda { body, .. } => match body {
                LambdaBody::Expr(expr) => self.collect_local_types_from_expr(expr, enclosing_type),
                LambdaBody::Block(block) => {
                    self.collect_local_types_from_block(block, enclosing_type)
                }
            },
            Expr::Literal(_)
            | Expr::Var(_, _)
            | Expr::This
            | Expr::Super
            | Expr::MethodReference { .. }
            | Expr::ClassLiteral(_, _)
            | Expr::Raw(_)
            | Expr::Unsupported { .. } => {}
        }
    }

    fn collect_local_types_from_members(&mut self, members: &[Member], enclosing_type: &TypeDecl) {
        for member in members {
            match member {
                Member::Type(local) => self.collect_type(local, Some(enclosing_type)),
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        self.collect_local_types_from_block(body, enclosing_type);
                    }
                }
                Member::Constructor(constructor) => {
                    if let Some(body) = &constructor.body {
                        self.collect_local_types_from_block(body, enclosing_type);
                    }
                }
                _ => {}
            }
        }
    }

    fn methods_for_hierarchy(&self, type_name: &str) -> Vec<MethodSymbol> {
        let source_name = self.source_type_name(type_name);
        if let Some(methods) = self.hierarchy_methods_by_type.get(source_name) {
            return methods.clone();
        }
        self.compute_methods_for_hierarchy(source_name)
    }

    fn compute_methods_for_hierarchy(&self, type_name: &str) -> Vec<MethodSymbol> {
        let mut out = Vec::new();
        let mut seen_signatures = HashMap::new();
        let mut visited = HashSet::new();
        let scope_bounds = self.erasure_bounds_for_type(type_name);
        self.collect_methods_for_hierarchy(
            self.source_type_name(type_name),
            &HashMap::new(),
            &scope_bounds,
            &mut visited,
            &mut seen_signatures,
            &mut out,
        );
        out
    }

    fn collect_methods_for_hierarchy(
        &self,
        type_name: &str,
        substitutions: &HashMap<String, JavaType>,
        scope_bounds: &HashMap<String, JavaType>,
        visited: &mut HashSet<String>,
        seen_signatures: &mut HashMap<String, usize>,
        out: &mut Vec<MethodSymbol>,
    ) {
        let type_name = self.source_type_name(type_name).to_string();
        let visit_key = format!("{type_name}::{substitutions:?}");
        if !visited.insert(visit_key) {
            return;
        }
        if let Some(methods) = self.methods_by_type.get(&type_name) {
            for method in methods {
                let substituted = substitute_method_symbol(method, substitutions);
                let key = semantic_hierarchy_method_signature(&substituted, scope_bounds, self);
                if let Some(&index) = seen_signatures.get(&key) {
                    match effective_hierarchy_method_preference(&out[index], &substituted, self, &FactSet::default()) {
                        Some(true) => out[index] = substituted,
                        Some(false) => {},
                        None => out.push(substituted),
                    }
                } else {
                    seen_signatures.insert(key, out.len());
                    out.push(substituted);
                }
            }
        }

        if let Some(super_type) = self.extends_type_by_type.get(&type_name) {
            let mut super_substitutions = substitutions.clone();
            if let Some(super_name) = extend_supertype_substitutions(
                self,
                &type_name,
                super_type,
                &mut super_substitutions,
            ) {
                self.collect_methods_for_hierarchy(
                    &super_name,
                    &super_substitutions,
                    scope_bounds,
                    visited,
                    seen_signatures,
                    out,
                );
            }
        }

        if let Some(interfaces) = self.implements_type_by_type.get(&type_name) {
            for interface_type in interfaces {
                let mut interface_substitutions = substitutions.clone();
                if let Some(interface_name) = extend_supertype_substitutions(
                    self,
                    &type_name,
                    interface_type,
                    &mut interface_substitutions,
                ) {
                    self.collect_methods_for_hierarchy(
                        &interface_name,
                        &interface_substitutions,
                        scope_bounds,
                        visited,
                        seen_signatures,
                        out,
                    );
                }
            }
        }
    }

    fn erasure_bounds_for_type(&self, type_name: &str) -> HashMap<String, JavaType> {
        type_param_erasure_bounds(
            self.type_params_for(type_name).unwrap_or(&[]),
            self.type_param_bounds_for(type_name).unwrap_or(&[]),
        )
    }

    fn methods_for_unqualified_call(&self, type_name: &str) -> Vec<MethodSymbol> {
        let mut out = Vec::new();
        let mut seen_signatures = HashSet::new();
        let current_type_is_static = self.type_is_static(type_name);
        for (index, lexical_type) in self.lexical_type_scope(type_name).into_iter().enumerate() {
            let scope_bounds = self.erasure_bounds_for_type(&lexical_type);
            let mut frame_signatures = HashSet::new();
            for method in self.methods_for_hierarchy(&lexical_type) {
                if index > 0 && current_type_is_static && !method.is_static {
                    continue;
                }
                let key = semantic_hierarchy_method_signature(&method, &scope_bounds, self);
                if !seen_signatures.contains(&key) { out.push(method); }
                frame_signatures.insert(key);
            }
            seen_signatures.extend(frame_signatures);
        }
        out
    }

    fn type_is_static(&self, type_name: &str) -> bool {
        self.static_by_type
            .get(self.source_type_name(type_name))
            .copied()
            .unwrap_or(false)
    }

    fn constructors_for(&self, type_name: &str) -> &[ConstructorSymbol] {
        let type_name = self.source_type_name(type_name);
        self.constructors_by_type
            .get(type_name)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn constructors_for_new(&self, type_name: &str, current_type: &str) -> Vec<ConstructorSymbol> {
        let direct_type_name = self.source_type_name(type_name).to_string();
        let lexical_type_name = self.lexical_constructor_type_name(type_name, current_type);
        let constructor_type_name = lexical_type_name.as_deref().unwrap_or(&direct_type_name);
        let constructors = self
            .constructors_by_type
            .get(constructor_type_name)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let scoped = constructors
            .iter()
            .filter(|constructor| self.constructor_visible_from(constructor, current_type))
            .cloned()
            .collect::<Vec<_>>();
        let mut selected = if scoped.is_empty() {
            constructors.to_vec()
        } else {
            scoped
        };
        for constructor in &mut selected {
            constructor.params = self.constructor_formal_params(constructor);
        }
        selected
    }

    fn constructor_formal_params(&self,constructor:&ConstructorSymbol)->Vec<Param>{
        constructor.params.iter().enumerate().map(|(index,param)|{
            let atoms=constructor.formal_receipt.as_ref().and_then(|receipt|receipt.atoms_for(constructor,index,self));
            let mut param=param.clone();
            param.ty=self.member_type_in_owner_with_formal_atoms(&param.ty,&constructor.declaring_type,&constructor.type_params,atoms);
            param
        }).collect()
    }

    fn lexical_constructor_type_name(&self, type_name: &str, current_type: &str) -> Option<String> {
        if type_name.contains('.') {
            return None;
        }
        self.lexical_source_type_name(type_name, current_type)
            .filter(|name| self.constructors_by_type.contains_key(name))
    }

    fn is_body_local_type(&self,owner:&str)->bool{
        let mut current=Some(owner);let mut seen=HashSet::new();
        while let Some(owner)=current {
            if !seen.insert(owner){return true;}
            if self.body_local_type_roots.contains(owner){return true;}
            current=self.outer_by_type.get(owner).map(String::as_str);
        }
        false
    }

    fn active_local_type_binding(&self,local:&TypeDecl,current_type:&str,callable:(usize,usize))->Option<ActiveLocalTypeBinding>{
        let parent=self.current_original_type_owner(current_type)?;
        let parent_id=self.original_declarations_by_type.get(parent)?;
        if local.compiler_anonymous_origin.is_some(){return None;}
        let mut owners=self.original_declarations_by_type.iter().filter(|(owner,id)|self.body_local_type_roots.contains(*owner)
            &&self.current_unique_original_owner(owner).is_some()&&id.matches_declaration_span(local.span)&&id.is_callable_type_child_of(parent_id,callable));
        let (owner,id)=owners.next()?;if owners.next().is_some(){return None;}
        Some(ActiveLocalTypeBinding{raw:id.original_name().into(),owner:owner.clone()})
    }

    fn member_type_owner(&self,owner:&str,member:&str)->Option<String>{
        if let Some(selected)=self.raw_member_types.get(owner).and_then(|members|members.get(member)){return selected.clone();}
        if self.unknown_inherited_member_types.contains(owner){return None;}
        self.inherited_member_type_bindings.get(owner)?.get(member)?.as_ref()
            .and_then(|selected|self.current_original_type_owner(selected)).map(str::to_string)
    }
    fn member_type_bindings(&self,owner:&str)->std::collections::BTreeMap<String,Option<String>>{
        let mut members=self.raw_member_types.get(owner).cloned().unwrap_or_default();
        if let Some(inherited)=self.inherited_member_type_bindings.get(owner){
            for(raw,selected)in inherited{members.entry(raw.clone()).or_insert_with(||selected.clone());}
        }
        members
    }
    /// BODY lookup: own members, complete inherited frame, then class self.
    /// Some(None) is a nearest ambiguity/unknown and must stop all fallback.
    fn lexical_source_type_binding(&self,raw:&str,current_type:&str)->Option<Option<String>>{
        for scope in self.lexical_type_scope(current_type){
            if self.current_original_type_owner(&scope).is_none(){continue;}
            if let Some(member)=self.raw_member_types.get(&scope).and_then(|m|m.get(raw)){return Some(member.clone());}
            if self.unknown_inherited_member_types.contains(&scope){return Some(None);}
            if let Some(member)=self.inherited_member_type_bindings.get(&scope).and_then(|m|m.get(raw)){return Some(member.clone());}
            if self.original_declarations_by_type.get(&scope).is_some_and(|id|id.original_name()==raw){return Some(Some(scope));}
        }
        None
    }

    fn source_type_name_in_body(&self,name:&str,current_type:&str,env:&TypeEnv)->Option<String>{
        let mut parts=name.split('.');let first=parts.next()?;
        if env.active_local_type_owner(first).is_none()
            && (env.scoped_type_prefix_bindings().and_then(|scope|scope.get(first))==Some(None)
                || self.lexical_source_type_binding(first,current_type)==Some(None)){return None;}
        let selected=env.active_local_type_owner(first).map(str::to_string).or_else(||
            env.scoped_type_prefix_bindings().and_then(|scope|scope.get(first)).flatten().map(|owner|self.source_type_name(owner).to_string()));
        if let Some(mut owner)=selected {
            for segment in parts {
                if self.kind_by_type.contains_key(&owner) {
                    owner=self.member_type_owner(&owner,segment)?;
                }else{owner=format!("{owner}.{segment}");}
            }
            return Some(owner);
        }
        if env.local_type_prefix_blocks(first)
            || env.scoped_type_prefix_bindings().is_some_and(|scope|scope.get(first)==Some(None)){return None;}
        let selected=self.lexical_source_type_name(name,current_type).unwrap_or_else(||{
            let imported=if env.scoped_type_prefix_bindings().is_none(){env.static_type_alias(name).unwrap_or(name)}else{name};
            self.source_type_name(imported).to_string()
        });
        (!self.is_body_local_type(&selected)).then_some(selected)
    }

    fn select_source_static_field(&self,receiver:&Expr,name:&str,current_type:&str,env:&TypeEnv)->Option<SourceStaticFieldSelection>{
        let parts=field_access_segments(receiver)?;
        let root=parts.first()?;
        if env.local_type(root).is_some() || env.field_type_exact(root).is_some()
            || env.is_type_parameter_name(root) {return None;}
        let owner=source_static_type_receiver(receiver,current_type,self,env)?;
        let field=self.exact_static_value_field_for_from(&owner,name,current_type)?;
        let key=crate::parser::to_snake_case(&field.java_name);
        let storage_key_unique=self.fields_by_type.get(&field.declaring_type).is_some_and(|fields|
            fields.iter().filter(|candidate|!candidate.is_type_selector && crate::parser::to_snake_case(&candidate.java_name)==key).count()==1);
        Some(SourceStaticFieldSelection{
            declaring_owner:field.declaring_type.clone(),java_name:field.java_name.clone(),storage_key_unique,
            // Preserve owned class binders; only qualify declaration names.
            java_type:if storage_key_unique{self.member_type_in_owner(&field.ty,&field.declaring_type,&[])}else{JavaType::Unknown(format!("ambiguous SOURCE field storage {}::{}",field.declaring_type,name))},
        })
    }

    fn constructors_for_new_in_body(&self,name:&str,current_type:&str,env:&TypeEnv)->Vec<ConstructorSymbol>{
        self.source_type_name_in_body(name,current_type,env).map(|owner|self.constructors_for_new(&owner,current_type)).unwrap_or_default()
    }

    fn scoped_type_prefix_bindings(self:&std::sync::Arc<Self>,current_type:&str,imports:&[crate::java_ir::ImportDecl])->Option<std::sync::Arc<ScopedTypePrefixBindings>> {
        let current=self.current_original_type_owner(current_type)?;
        let mut selected=self.lexical_source_type_aliases(current).into_iter()
            .map(|(raw,owner)|(raw,Some(owner))).collect::<std::collections::BTreeMap<_,_>>();
        let lexical=selected.keys().cloned().collect::<HashSet<_>>();
        let mut value_prefixes=HashSet::new();
        let merge=|map:&mut std::collections::BTreeMap<String,Option<String>>,raw:String,owner:Option<String>|{
            map.entry(raw).and_modify(|old|{if *old!=owner{*old=None;}}).or_insert(owner);
        };
        for import in imports.iter().filter(|import|!import.is_wildcard) {
            let Some((prefix,raw))=import.path.rsplit_once('.')else{continue};
            let owner=self.source_type_name(&import.path).to_string();
            if import.is_static && self.static_field_for_from(self.source_type_name(prefix),raw,current).is_some_and(|field|!field.is_type_selector){value_prefixes.insert(raw.to_string());}
            if lexical.contains(raw){continue;}
            if self.lexical_source_type_binding(raw,current)==Some(None){selected.insert(raw.to_string(),None);continue;}
            if !import.is_static || self.kind_by_type.contains_key(&owner){
                let owner=(!self.kind_by_type.contains_key(&owner)||self.current_original_type_owner(&owner).is_some()).then_some(owner);
                merge(&mut selected,raw.into(),owner);
            }
            // A static METHOD import is not a TYPE or VALUE prefix.
        }
        let single=selected.keys().cloned().collect::<HashSet<_>>();
        let mut demanded=std::collections::BTreeMap::new();
        for import in imports.iter().filter(|import|import.is_wildcard) {
            let owner=self.source_type_name(&import.path);
            if self.kind_by_type.contains_key(owner){
                for (raw,member) in self.member_type_bindings(owner){if !single.contains(&raw){merge(&mut demanded,raw,member.filter(|owner|self.current_original_type_owner(owner).is_some()));}}
            }else if !import.is_static {
                for ((package,raw),member) in &self.top_level_by_package {
                    if package==&import.path&&!single.contains(raw){merge(&mut demanded,raw.clone(),member.clone().filter(|owner|self.current_original_type_owner(owner).is_some()));}
                }
            }
            if import.is_static {
                for field in self.fields_for_hierarchy(owner).into_iter().filter(|field|field.is_static&&!field.is_type_selector){
                    value_prefixes.insert(field.java_name);
                }
            }
        }
        if let Some(package)=self.package_by_owner.get(current) {
            for ((candidate_package,raw),owner) in &self.top_level_by_package {
                if candidate_package==package {
                    selected.entry(raw.clone()).or_insert_with(||owner.clone().filter(|owner|self.current_original_type_owner(owner).is_some()));
                }
            }
        }
        for (raw,owner) in demanded {selected.entry(raw).or_insert(owner);}
        for(raw,owner)in &mut selected{if self.lexical_source_type_binding(raw,current)==Some(None){*owner=None;}}
        Some(std::sync::Arc::new(ScopedTypePrefixBindings{selected,value_prefixes,symbols:self.clone(),lexical_owner:current.to_string()}))
    }

    fn current_unique_original_owner(&self,owner:&str)->Option<&crate::original_java_authority::OriginalDeclarationId>{
        let saved=self.original_owner_associations.get(owner)?;
        let current=self.original_declarations_by_type.get(owner)?;
        if saved!=current||self.original_declaration_conflicts.contains(owner){return None;}
        // A foreign row is a duplicate even when it has no kind or aliases.
        // Neither inventory length nor a cached membership bit proves uniqueness.
        if self.original_declarations_by_type.iter().any(|(other,id)|other!=owner&&id==current){return None;}
        Some(current)
    }

    fn current_original_type_owner(&self,name:&str)->Option<&str>{
        let owner=self.original_signature_owners.get(name).or_else(||self.canonical_type_names.get(name))?;
        (self.kind_by_type.contains_key(owner)&&self.current_unique_original_owner(owner).is_some()).then_some(owner.as_str())
    }

    fn lexical_source_type_aliases(&self, current_type: &str) -> Vec<(String, String)> {
        let Some(current)=self.current_original_type_owner(current_type)else{return vec![]};
        let mut names=std::collections::BTreeSet::new();
        for scope in self.lexical_type_scope(current){
            if let Some(id)=self.original_declarations_by_type.get(&scope){names.insert(id.original_name().to_string());}
            names.extend(self.member_type_bindings(&scope).into_keys());
        }
        names.into_iter().filter_map(|raw|self.lexical_source_type_binding(&raw,current).flatten()
            .filter(|owner|self.current_original_type_owner(owner).is_some()).map(|owner|(raw,owner))).collect()
    }
    fn lexical_source_type_name(&self, type_name: &str, current_type: &str) -> Option<String> {
        let mut parts=type_name.split('.');let first=parts.next()?;
        let mut owner=self.lexical_source_type_binding(first,current_type)??;
        for segment in parts{owner=self.member_type_owner(&owner,segment)?;self.current_original_type_owner(&owner)?;}
        Some(owner)
    }

    fn member_type_in_owner(
        &self,
        ty: &JavaType,
        owner: &str,
        member_type_params: &[String],
    ) -> JavaType {
        self.member_type_in_owner_with_formal_atoms(ty,owner,member_type_params,None)
    }

    fn member_type_in_owner_with_formal_atoms(&self,ty:&JavaType,owner:&str,member_type_params:&[String],atoms:Option<&unit_imports::FormalTypeAtoms>)->JavaType {
        use crate::original_string_type_binding::TypeTransportStep as Step;
        match ty {
            JavaType::Named { name, args } => {
                let is_parameter = member_type_params.contains(name)
                    || self
                        .type_params_for(owner)
                        .is_some_and(|params| params.contains(name));
                let preserved=!is_parameter&&atoms.is_some_and(|a|a.preserves(ty,self));
                if !is_parameter && !preserved && self.lexical_source_type_binding(name.split('.').next().unwrap_or(name),owner)==Some(None){
                    return JavaType::Unknown(format!("unproved or ambiguous inherited TYPE in {owner}: {name}"));
                }
                let name = if is_parameter || preserved {
                    name.clone()
                } else {
                    self.lexical_source_type_name(name, owner)
                        .unwrap_or_else(|| self.source_type_name(name).to_string())
                };
                JavaType::Named {
                    name,
                    args: args
                        .iter()
                        .enumerate().map(|(i,arg)| self.member_type_in_owner_with_formal_atoms(arg, owner, member_type_params,atoms.and_then(|a|a.child(Step::Argument(i)))))
                        .collect(),
                }
            }
            JavaType::Nullable(element) => crate::types::nullable_java_type(self.member_type_in_owner_with_formal_atoms(
                element,
                owner,
                member_type_params,
                atoms.and_then(|a|a.child(Step::Nullable)),
            )),
            JavaType::Array(element) => JavaType::Array(Box::new(self.member_type_in_owner_with_formal_atoms(
                element,
                owner,
                member_type_params,
                atoms.and_then(|a|a.child(Step::Array)),
            ))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound))) => {
                JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(
                    self.member_type_in_owner_with_formal_atoms(bound, owner, member_type_params,atoms.and_then(|a|a.child(Step::WildcardExtends))),
                ))))
            }
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
                JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(
                    self.member_type_in_owner_with_formal_atoms(bound, owner, member_type_params,atoms.and_then(|a|a.child(Step::WildcardSuper))),
                ))))
            }
            JavaType::Intersection(bounds) => JavaType::Intersection(
                bounds
                    .iter()
                    .enumerate().map(|(i,bound)| self.member_type_in_owner_with_formal_atoms(bound, owner, member_type_params,atoms.and_then(|a|a.child(Step::Intersection(i)))))
                    .collect(),
            ),
            _ => ty.clone(),
        }
    }

    fn constructor_visible_from(
        &self,
        constructor: &ConstructorSymbol,
        current_type: &str,
    ) -> bool {
        let Some(outer_type) = constructor.outer_type.as_deref() else {
            return false;
        };
        self.lexical_type_scope(current_type)
            .iter()
            .any(|type_name| type_name == outer_type)
    }

    fn lexical_type_scope(&self, type_name: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = Some(self.source_type_name(type_name).to_string());
        let mut visited = HashSet::new();
        while let Some(type_name) = current {
            let source_name = self.source_type_name(&type_name).to_string();
            if !visited.insert(source_name.clone()) {
                break;
            }
            out.push(source_name.clone());
            // Source summaries can flatten a nested declaration into a
            // top-level entry while retaining its dotted Java owner. Its
            // lexical siblings remain visible even without a capture edge.
            current = self.outer_by_type.get(&source_name).cloned().or_else(|| {
                source_name
                    .rsplit_once('.')
                    .map(|(owner, _)| owner.to_string())
            });
        }
        out
    }

    fn field_for_from(
        &self,
        type_name: &str,
        field_name: &str,
        current_type: &str,
    ) -> Option<&FieldSymbol> {
        let canonical_field_name = crate::parser::to_snake_case(field_name);
        let mut current = Some(self.field_lookup_start_type(type_name, current_type));
        let mut visited = HashSet::new();
        while let Some(type_name) = current.as_deref() {
            if !visited.insert(type_name.to_string()) {
                return None;
            }
            if let Some(fields) = self.fields_by_type.get(type_name) {
                let matches = fields
                    .iter()
                    .filter(|field| field_name_matches(field, field_name, &canonical_field_name))
                    .collect::<Vec<_>>();
                if let Some(field) = self.preferred_scoped_field(matches, current_type) {
                    return Some(field);
                }
            }
            current = self.extends_by_type.get(type_name).cloned();
        }
        None
    }

    fn field_type_for_receiver(&self, field: &FieldSymbol, receiver: &JavaType) -> JavaType {
        if field.is_static {
            return field.ty.clone();
        }
        // Field lookup selects a declaration, but its type is read in the
        // receiver's actual owner frame. Reuse hierarchy argument projection
        // and the same simultaneous owner substitution as methods/constructors.
        let Some(args) = self.source_supertype_args(receiver, &field.declaring_type) else {
            return field.ty.clone();
        };
        let substitutions = owner_type_argument_substitutions(
            self.type_params_for(&field.declaring_type).unwrap_or(&[]),
            &[],
            &args,
            self.type_param_bounds_for(&field.declaring_type)
                .unwrap_or(&[]),
        );
        substitute_method_type_variables(&field.ty, &substitutions)
    }

    fn external_super_field_type_for(&self, type_name: &str, field_name: &str) -> Option<JavaType> {
        let mut current = Some(self.source_type_name(type_name).to_string());
        let mut visited = HashSet::new();
        while let Some(type_name) = current.as_deref() {
            if !visited.insert(type_name.to_string()) {
                return None;
            }
            let Some(super_ty) = self.extends_type_by_type.get(type_name) else {
                return None;
            };
            let super_name = java_type_simple_name(super_ty);
            if self.fields_by_type.contains_key(&super_name)
                || self.methods_by_type.contains_key(&super_name)
            {
                current = Some(super_name);
                continue;
            }
            if let Some(java_ty) = known_external_or_pack_field_type_for_receiver(
                super_ty,
                field_name,
                &FactSet::default(),
            ) {
                return Some(java_ty);
            }
            return None;
        }
        None
    }

    fn field_lookup_start_type(&self, type_name: &str, current_type: &str) -> String {
        let source_name = self.source_type_name(type_name);
        if self.fields_by_type.contains_key(source_name)
            || self.methods_by_type.contains_key(source_name)
        {
            return source_name.to_string();
        }
        self.type_param_bound_for(current_type, type_name)
            .as_ref()
            .map(java_type_simple_name)
            .unwrap_or_else(|| source_name.to_string())
    }

    fn exact_static_value_field_for_from(&self,type_name:&str,name:&str,current_type:&str)->Option<&FieldSymbol>{
        let mut current=Some(self.source_type_name(type_name));let mut visited=HashSet::new();
        while let Some(owner)=current {
            if !visited.insert(owner.to_string()){return None;}
            if let Some(fields)=self.fields_by_type.get(owner){
                let matches=fields.iter().filter(|field|field.is_static&&!field.is_type_selector&&field.java_name==name).collect();
                if let Some(field)=self.preferred_scoped_field(matches,current_type){return Some(field);}
            }
            current=self.extends_by_type.get(owner).map(String::as_str);
        }
        None
    }

    fn static_field_for_from(
        &self,
        type_name: &str,
        field_name: &str,
        current_type: &str,
    ) -> Option<&FieldSymbol> {
        let canonical_field_name = crate::parser::to_snake_case(field_name);
        let mut current = Some(self.source_type_name(type_name));
        let mut visited = HashSet::new();
        while let Some(type_name) = current {
            if !visited.insert(type_name.to_string()) {
                return None;
            }
            if let Some(fields) = self.fields_by_type.get(type_name) {
                let matches = fields
                    .iter()
                    .filter(|field| {
                        field.is_static
                            && field_name_matches(field, field_name, &canonical_field_name)
                    })
                    .collect::<Vec<_>>();
                if let Some(field) = self.preferred_scoped_field(matches, current_type) {
                    return Some(field);
                }
            }
            current = self.extends_by_type.get(type_name).map(String::as_str);
        }
        None
    }

    fn preferred_scoped_field<'a>(
        &self,
        fields: Vec<&'a FieldSymbol>,
        current_type: &str,
    ) -> Option<&'a FieldSymbol> {
        if fields.len() <= 1 {
            return fields.into_iter().next();
        }
        let scoped = fields
            .iter()
            .copied()
            .filter(|field| self.field_visible_from(field, current_type))
            .collect::<Vec<_>>();
        match scoped.as_slice() {
            [field] => Some(*field),
            [] => fields.into_iter().next(),
            _ => scoped.into_iter().next(),
        }
    }

    fn field_visible_from(&self, field: &FieldSymbol, current_type: &str) -> bool {
        let Some(outer_type) = field.outer_type.as_deref() else {
            return false;
        };
        self.lexical_type_scope(current_type)
            .iter()
            .any(|type_name| type_name == outer_type)
    }

    fn fields_for_hierarchy(&self, type_name: &str) -> Vec<FieldSymbol> {
        let source_name = self.source_type_name(type_name);
        if let Some(fields) = self.hierarchy_fields_by_type.get(source_name) {
            return fields.clone();
        }
        self.compute_fields_for_hierarchy(source_name)
    }

    fn compute_fields_for_hierarchy(&self, type_name: &str) -> Vec<FieldSymbol> {
        self.compute_fields_for_hierarchy_in_namespace(type_name, true)
    }

    fn compute_fields_for_hierarchy_in_namespace(&self, type_name: &str, include_type_selectors: bool) -> Vec<FieldSymbol> {
        let mut out = Vec::new();
        let mut seen_fields = HashSet::new();
        let mut current = Some(self.source_type_name(type_name).to_string());
        let mut substitutions = HashMap::new();
        let mut visited = HashSet::new();
        while let Some(type_name) = current.as_deref() {
            if !visited.insert(type_name.to_string()) {
                break;
            }
            if let Some(fields) = self.fields_by_type.get(type_name) {
                for field in fields {
                    // A nested type must not hide a genuine inherited value
                    // field in exact lexical capture/initialization queries.
                    if field.is_type_selector && !include_type_selectors { continue; }
                    if seen_fields.insert(field.java_name.clone()) {
                        out.push(substitute_field_symbol(field, &substitutions));
                    }
                }
            }
            current = self
                .extends_type_by_type
                .get(type_name)
                .and_then(|super_type| {
                    extend_supertype_substitutions(self, type_name, super_type, &mut substitutions)
                });
        }
        out
    }

    fn fields_for_enclosing_types(&self, type_name: &str) -> Vec<FieldSymbol> {
        let mut out = Vec::new();
        let mut seen_fields = HashSet::new();
        let mut current = self
            .outer_by_type
            .get(self.source_type_name(type_name))
            .map(String::as_str);
        let mut visited = HashSet::new();
        while let Some(type_name) = current {
            let type_name = self.source_type_name(type_name);
            if !visited.insert(type_name.to_string()) {
                break;
            }
            for field in self.fields_for_hierarchy(type_name) {
                if seen_fields.insert(field.java_name.clone()) {
                    out.push(field);
                }
            }
            current = self.outer_by_type.get(type_name).map(String::as_str);
        }
        out
    }

    fn source_type_name<'a>(&'a self, type_name: &'a str) -> &'a str {
        resolve_qualified_source_alias(type_name, &|name| self.canonical_type_names.get(name).map(String::as_str))
            .unwrap_or(type_name)
    }

    fn is_functional_interface_type(&self, type_name: &str) -> bool {
        let source_name = self.source_type_name(type_name);
        self.functional_interfaces.contains(source_name)
            || crate::stdlib::is_known_functional_interface(source_name)
    }

    fn source_functional_interface_method(&self, ty: &JavaType) -> Option<&MethodSymbol> {
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
            return None;
        };
        let source_name = self.source_type_name(name);
        self.functional_interface_methods.get(source_name)
    }

    fn source_subtype_distance(
        &self,
        actual: &str,
        target: &str,
        external_facts: &FactSet,
    ) -> Option<u32> {
        let target = self.source_type_name(target);
        for (type_name, distance) in self.source_hierarchy_walk(actual) {
            let type_name = self.source_type_name(&type_name);
            if type_name == target {
                return Some(distance);
            }
            if self.source_type_kind(type_name).is_none()
                && self.source_type_kind(target).is_none()
                && self.fact_subtype_reaches(type_name, target, external_facts) {
                return Some(distance + 2);
            }
            if native_subtype_matches(type_name, target, self, external_facts) {
                return Some(distance + 5);
            }
        }

        None
    }

    fn source_hierarchy_walk(&self, actual: &str) -> Vec<(String, u32)> {
        let actual = self.source_type_name(actual).to_string();
        if let Some(walk) = self
            .source_hierarchy_walk_by_type
            .lock()
            .expect("source hierarchy walk cache mutex poisoned")
            .get(&actual)
            .cloned()
        {
            return walk;
        }

        let mut walk = Vec::new();
        let mut pending = vec![(actual.clone(), 0_u32)];
        let mut visited = HashSet::new();
        while let Some((type_name, distance)) = pending.pop() {
            let type_name = self.source_type_name(&type_name).to_string();
            if !visited.insert(type_name.clone()) {
                continue;
            }
            walk.push((type_name.clone(), distance));
            if let Some(super_type) = self.extends_by_type.get(&type_name) {
                pending.push((self.source_type_name(super_type).to_string(), distance + 1));
            }
            if let Some(interfaces) = self.implements_by_type.get(&type_name) {
                for interface in interfaces {
                    pending.push((self.source_type_name(interface).to_string(), distance + 1));
                }
            }
        }

        self.source_hierarchy_walk_by_type
            .lock()
            .expect("source hierarchy walk cache mutex poisoned")
            .insert(actual, walk.clone());
        walk
    }

    fn fact_subtype_reaches(&self, actual: &str, target: &str, external_facts: &FactSet) -> bool {
        let actual_ty = JavaType::Named {
            name: self.source_type_name(actual).to_string(),
            args: Vec::new(),
        };
        let target_ty = JavaType::Named {
            name: self.source_type_name(target).to_string(),
            args: Vec::new(),
        };
        external_facts
            .hierarchy_subtype_policy(&actual_ty, &target_ty)
            .reaches()
    }

    fn is_source_enum_type(&self, type_name: &str) -> bool {
        let source_name = self.source_type_name(type_name);
        self.kind_by_type
            .get(source_name)
            .is_some_and(|kind| *kind == TypeKind::Enum)
    }

    fn source_type_kind(&self, type_name: &str) -> Option<TypeKind> {
        let source_name = self.source_type_name(type_name);
        self.kind_by_type.get(source_name).copied()
    }

    fn type_params_for(&self, type_name: &str) -> Option<&[String]> {
        self.type_params_by_type
            .get(self.source_type_name(type_name))
            .map(Vec::as_slice)
    }

    fn type_param_bounds_for(&self, type_name: &str) -> Option<&[Option<JavaType>]> {
        self.type_param_bounds_by_type
            .get(self.source_type_name(type_name))
            .map(Vec::as_slice)
    }

    fn type_param_bound_for(&self, type_name: &str, param_name: &str) -> Option<JavaType> {
        let source_name = self.source_type_name(type_name);
        let params = self.type_params_by_type.get(source_name)?;
        let bounds = self.type_param_bounds_by_type.get(source_name)?;
        let index = params.iter().position(|param| param == param_name)?;
        bounds.get(index).and_then(Clone::clone)
    }

    fn source_type_accepts_actual_type(&self, actual_ty: &JavaType) -> bool {
        let JavaType::Named { name, args } = actual_ty else {
            return false;
        };
        let source_name = self.source_type_name(name);
        if !self.methods_by_type.contains_key(source_name) {
            return false;
        }
        let Some(params) = self.type_params_by_type.get(source_name) else {
            return args.is_empty();
        };
        args.is_empty() || params.len() == args.len()
    }

    fn source_single_arg_supertype_arg(
        &self,
        actual_ty: &JavaType,
        target_type: &str,
    ) -> Option<JavaType> {
        let args = self.source_supertype_args(actual_ty, target_type)?;
        (args.len() == 1).then(|| args[0].clone())
    }

    fn source_supertype_args(
        &self,
        actual_ty: &JavaType,
        target_type: &str,
    ) -> Option<Vec<JavaType>> {
        let JavaType::Named { name, args } = actual_ty else {
            return None;
        };
        let target_type = self.source_type_name(target_type);
        let mut pending = vec![(self.source_type_name(name).to_string(), args.clone())];
        let mut visited = HashSet::new();
        while let Some((current, args)) = pending.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            if current == target_type {
                return Some(args);
            }
            let substitutions = self
                .type_params_for(&current)
                .unwrap_or(&[])
                .iter()
                .cloned()
                .zip(args)
                .collect();
            for super_type in self.extends_type_by_type.get(&current).into_iter().chain(
                self.implements_type_by_type
                    .get(&current)
                    .into_iter()
                    .flatten(),
            ) {
                if let JavaType::Named { name, args } =
                    substitute_method_type_variables(super_type, &substitutions)
                {
                    pending.push((self.source_type_name(&name).to_string(), args));
                }
            }
        }
        None
    }
}

fn field_name_matches(field: &FieldSymbol, field_name: &str, canonical_field_name: &str) -> bool {
    field.java_name == field_name
        || crate::parser::to_snake_case(&field.java_name) == canonical_field_name
}

fn extend_supertype_substitutions(
    symbols: &ProgramSymbols,
    _current_type: &str,
    super_type: &JavaType,
    substitutions: &mut HashMap<String, JavaType>,
) -> Option<String> {
    let JavaType::Named { name, args } = super_type else {
        return None;
    };
    let super_name = symbols.source_type_name(name).to_string();
    if let Some(super_params) = symbols
        .methods_by_type
        .get(&super_name)
        .and_then(|_| symbols.type_params_for(&super_name))
    {
        let super_bounds = symbols.type_param_bounds_for(&super_name).unwrap_or(&[]);
        // Evaluate every argument in the child's scope before introducing the
        // parent's binders. In `Child<A,B> extends Parent<B,A>`, inserting A
        // before evaluating the second argument would incorrectly turn both
        // parent arguments into B. Bindings from older owners are not visible
        // in the new lexical owner either.
        let parent_bindings = super_params
            .iter()
            .zip(args)
            .enumerate()
            .map(|(index, (param, arg))| {
                let substituted_arg = substitute_method_type_variables(arg, substitutions);
                (
                    param.clone(),
                    wildcard_actual_or_declared_bound(&substituted_arg, super_bounds.get(index)),
                )
            })
            .collect();
        *substitutions = parent_bindings;
    }
    Some(super_name)
}

fn substitute_method_symbol(
    method: &MethodSymbol,
    substitutions: &HashMap<String, JavaType>,
) -> MethodSymbol {
    let substitutions = crate::java_type_substitution::without_shadowed_binders(
        substitutions,
        &method.method_type_params,
    );
    MethodSymbol {
        inherited_contract: method.inherited_contract,
        original_declaration: method.original_declaration.clone(),
        declaring_type: method.declaring_type.clone(),
        owner_type_params: method.owner_type_params.clone(),
        owner_type_param_bounds: method.owner_type_param_bounds.clone(),
        method_type_params: method.method_type_params.clone(),
        method_type_param_bounds: method
            .method_type_param_bounds
            .iter()
            .map(|bound| {
                bound
                    .as_ref()
                    .map(|bound| substitute_method_type_variables(bound, &substitutions))
            })
            .collect(),
        java_name: method.java_name.clone(),
        rust_name: method.rust_name.clone(),
        params: method
            .params
            .iter()
            .map(|param| Param {
                name: param.name.clone(),
                source_name: param.source_name.clone(),
                ty: substitute_method_type_variables(&param.ty, &substitutions),
                is_varargs: param.is_varargs,
                binding: param.binding.clone(),
            })
            .collect(),
        return_type: substitute_method_type_variables(&method.return_type, &substitutions),
        declared_throws: method.declared_throws.iter().map(|ty| substitute_method_type_variables(ty, &substitutions)).collect(),
        is_static: method.is_static,
    }
}

fn substitute_field_symbol(
    field: &FieldSymbol,
    substitutions: &HashMap<String, JavaType>,
) -> FieldSymbol {
    FieldSymbol {
        declaring_type: field.declaring_type.clone(),
        outer_type: field.outer_type.clone(),
        java_name: field.java_name.clone(),
        ty: substitute_method_type_variables(&field.ty, substitutions),
        is_static: field.is_static,
        is_type_selector: field.is_type_selector,
    }
}

fn type_param_erasure_bounds(
    params: &[String],
    upper_bounds: &[Option<JavaType>],
) -> HashMap<String, JavaType> {
    params
        .iter()
        .enumerate()
        .map(|(index, name)| {
            (
                name.clone(),
                upper_bounds
                    .get(index)
                    .and_then(Clone::clone)
                    .unwrap_or_else(|| JavaType::Named {
                        name: "java.lang.Object".into(),
                        args: Vec::new(),
                    }),
            )
        })
        .collect()
}

#[cfg(test)]
fn method_signature_key(method: &MethodSymbol) -> String {
    method_signature_key_with_scope(method, &HashMap::new())
}

fn method_signature_key_with_scope(
    method: &MethodSymbol,
    scope_bounds: &HashMap<String, JavaType>,
) -> String {
    let mut bounds =
        type_param_erasure_bounds(&method.owner_type_params, &method.owner_type_param_bounds);
    // Ancestor parameters have already been projected into the receiver's
    // scope. An alias with the same spelling must retain the receiver bound,
    // while a method binder still shadows both lexical owner scopes.
    bounds.extend(scope_bounds.clone());
    bounds.extend(type_param_erasure_bounds(
        &method.method_type_params,
        &method.method_type_param_bounds,
    ));
    let mut key = method.java_name.clone();
    key.push('(');
    for param in &method.params {
        key.push_str(&crate::java_signature::erased_type_name_with_bounds(
            &param.ty, &bounds,
        ));
        key.push(';');
    }
    key.push(')');
    key
}

/// Java override identity is distinct from the original spelling used for Rust
/// ABI names. Erase binders before considering source aliases: a binder named
/// `Item` must not acquire the identity of a source declaration named `Item`.
fn semantic_hierarchy_method_signature(
    method: &MethodSymbol,
    scope_bounds: &HashMap<String, JavaType>,
    symbols: &ProgramSymbols,
) -> String {
    let mut bounds = type_param_erasure_bounds(&method.owner_type_params, &method.owner_type_param_bounds);
    bounds.extend(scope_bounds.clone());
    bounds.extend(type_param_erasure_bounds(&method.method_type_params, &method.method_type_param_bounds));
    let mut key = format!("{}:{}(", method.java_name.len(), method.java_name);
    fn erased_key(ty: &JavaType, bounds: &HashMap<String, JavaType>, symbols: &ProgramSymbols, visiting: &mut HashSet<String>) -> String {
        match ty {
            JavaType::Nullable(inner) => erased_key(inner, bounds, symbols, visiting),
            JavaType::Named { name, args } if args.is_empty() && bounds.contains_key(name) => {
                if !visiting.insert(name.clone()) { return "spelling:16:java.lang.Object".into(); }
                let key = erased_key(&bounds[name], bounds, symbols, visiting);
                visiting.remove(name);
                key
            },
            JavaType::Array(inner) => format!("array:{}", erased_key(inner, bounds, symbols, visiting)),
            JavaType::Intersection(items) => items.first().map_or_else(
                || "spelling:16:java.lang.Object".into(), |ty| erased_key(ty, bounds, symbols, visiting)),
            JavaType::Named { name, .. } => {
                // Only an exact published alias to one original declaration
                // admits normalization. No leaf, suffix or external matching.
                let (tag, owner) = exact_original_signature_owner(name, symbols)
                    .map_or(("spelling", name.as_str()), |owner| ("source", owner));
                format!("{tag}:{}:{owner}", owner.len())
            },
            JavaType::Unknown(name) => format!("unknown:{}:{name}", name.len()),
            _ => {
                let erased = crate::java_signature::erased_type_name_with_bounds(ty, bounds);
                format!("spelling:{}:{erased}", erased.len())
            },
        }
    }
    for param in &method.params {
        let identity = erased_key(&param.ty, &bounds, symbols, &mut HashSet::new());
        key.push_str(&format!("{}:{identity};", identity.len()));
    }
    key.push(')');
    key
}

fn exact_original_signature_owner<'a>(name: &str, symbols: &'a ProgramSymbols) -> Option<&'a str> {
    let owner = symbols.original_signature_owners.get(name)?;
    symbols.kind_by_type.get(owner)?;
    // Reused, removed or reassigned original identities are not owners.
    symbols.current_unique_original_owner(owner)?;
    Some(owner)
}

fn source_override_types_equal(a: &JavaType, b: &JavaType, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    if matches!(a, JavaType::Unknown(_)) || matches!(b, JavaType::Unknown(_)) { return false; }
    if crate::native_jdk_string::same_default_backend_owner(a, b, &crate::effective_facts::EffectiveFacts::new(facts)) { return true; }
    match (a, b) {
        (JavaType::Nullable(a), b) => source_override_types_equal(a, b, symbols, facts),
        (a, JavaType::Nullable(b)) => source_override_types_equal(a, b, symbols, facts),
        (JavaType::Named { name: a, args: aa }, JavaType::Named { name: b, args: ba }) => {
            let owners_equal = match (exact_original_signature_owner(a, symbols), exact_original_signature_owner(b, symbols)) {
                (Some(a), Some(b)) => a == b,
                (None, None) => a == b,
                _ => false,
            };
            owners_equal && aa.len() == ba.len() && aa.iter().zip(ba).all(|(a,b)| source_override_types_equal(a,b,symbols,facts))
        },
        (JavaType::Array(a), JavaType::Array(b)) => source_override_types_equal(a,b,symbols,facts),
        (JavaType::Intersection(a), JavaType::Intersection(b)) => a.len() == b.len()
            && a.iter().zip(b).all(|(a,b)| source_override_types_equal(a,b,symbols,facts)),
        (JavaType::Wildcard(a), JavaType::Wildcard(b)) => match (a,b) {
            (None,None) => true,
            (Some(WildcardBound::Extends(a)),Some(WildcardBound::Extends(b)))
            | (Some(WildcardBound::Super(a)),Some(WildcardBound::Super(b))) => source_override_types_equal(a,b,symbols,facts),
            _ => false,
        },
        _ => a == b,
    }
}

fn override_alpha_substitutions(method: &MethodSymbol) -> HashMap<String, JavaType> {
    method.method_type_params.iter().enumerate().map(|(index,name)|
        (name.clone(), JavaType::Named { name: format!("#override_method#{index}"), args: vec![] })).collect()
}

fn source_override_formals_equivalent(a: &MethodSymbol, b: &MethodSymbol, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    if a.method_type_params.len() != b.method_type_params.len() || a.params.len() != b.params.len() { return false; }
    let first = override_alpha_substitutions(a);
    let second = override_alpha_substitutions(b);
    let bounds = |method: &MethodSymbol, substitutions: &HashMap<String, JavaType>| {
        method.method_type_params.iter().enumerate().map(|(index,_)| {
            let bound = method.method_type_param_bounds.get(index).and_then(Clone::clone)
                .unwrap_or_else(|| JavaType::Named { name: "java.lang.Object".into(), args: vec![] });
            substitute_method_type_variables(&bound, substitutions)
        }).collect::<Vec<_>>()
    };
    let ab = bounds(a, &first); let bb = bounds(b, &second);
    ab.iter().zip(&bb).all(|(a,b)| source_override_types_equal(a,b,symbols,facts))
        && a.params.iter().zip(&b.params).all(|(a,b)| source_override_types_equal(
            &substitute_method_type_variables(&a.ty,&first), &substitute_method_type_variables(&b.ty,&second), symbols,facts))
}

/// `Some(true)` replaces an ancestor, `Some(false)` retains the effective
/// declaration; `None` preserves competitors for normal ambiguity rejection.
fn effective_hierarchy_method_preference(
    existing: &MethodSymbol,
    candidate: &MethodSymbol,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Option<bool> {
    if existing.is_static != candidate.is_static
        || !source_override_formals_equivalent(existing, candidate, symbols, facts) { return None; }
    let forward = invocation::override_return_subtype(candidate, existing, symbols, facts);
    let reverse = invocation::override_return_subtype(existing, candidate, symbols, facts);
    let existing_owner = exact_original_signature_owner(&existing.declaring_type, symbols);
    let candidate_owner = exact_original_signature_owner(&candidate.declaring_type, symbols);
    if let (Some(a), Some(b)) = (existing_owner, candidate_owner) {
        if a == b { return (forward && reverse).then_some(false); }
        let descends = |child: &str, parent: &str| symbols.source_hierarchy_walk(child).iter()
            .any(|(owner, _)| exact_original_signature_owner(owner, symbols) == Some(parent));
        let candidate_descends = descends(b, a);
        let existing_descends = descends(a, b);
        let body_contract = |method: &MethodSymbol| symbols.source_method_body_contracts
            .get(&(method.declaring_type.clone(), method.rust_name.clone())).copied().flatten();
        let existing_contract = body_contract(existing);
        let candidate_contract = body_contract(candidate);
        // An inherited abstract summary on a child is not a Java declaration
        // overriding the actual ancestor. Prefer the compatible real abstract
        // contract before applying declared-owner priority. The flag alone is
        // insufficient: require unique abstract-only body receipts, exact
        // source ancestry, equal full formals and a covariant return proof.
        let existing_abstract = existing_contract == Some((true, false));
        let candidate_abstract = candidate_contract == Some((true, false));
        if existing.inherited_contract && !candidate.inherited_contract
            && existing_abstract && candidate_abstract
            && existing_descends && !candidate_descends && forward { return Some(true); }
        if candidate.inherited_contract && !existing.inherited_contract
            && existing_abstract && candidate_abstract
            && candidate_descends && !existing_descends && reverse { return Some(false); }
        if candidate_descends && !existing_descends { return forward.then_some(true); }
        if existing_descends && !candidate_descends { return reverse.then_some(false); }
        let existing_interface = symbols.kind_by_type.get(a) == Some(&TypeKind::Interface);
        let candidate_interface = symbols.kind_by_type.get(b) == Some(&TypeKind::Interface);
        // A concrete inherited class method wins over an interface default even
        // when the declaring class itself does not implement that interface.
        if existing_contract.is_some_and(|(_, concrete)| concrete) && candidate_interface {
            return reverse.then_some(false);
        }
        if candidate_contract.is_some_and(|(_, concrete)| concrete) && existing_interface {
            return forward.then_some(true);
        }
        if !existing_contract.is_some_and(|(abstract_interface, _)| abstract_interface)
            || !candidate_contract.is_some_and(|(abstract_interface, _)| abstract_interface) { return None; }
    }
    // Preserve the existing synthesized-contract and compatible covariant
    // interface merge rules, without discarding incompatible return contracts.
    if existing.inherited_contract && forward { return Some(true); }
    if forward && !reverse { return Some(true); }
    if reverse { return Some(false); }
    None
}

fn collect_field_env(ty: &TypeDecl, symbols: &ProgramSymbols) -> TypeEnv {
    let mut env = TypeEnv::new();
    for field in symbols.fields_for_hierarchy(&ty.name).into_iter().filter(|field|!field.is_type_selector) {
        env.insert_field(field.java_name, field.ty);
    }
    for field in symbols.fields_for_enclosing_types(&ty.name).into_iter().filter(|field|!field.is_type_selector) {
        if env.field_type(&field.java_name).is_none() {
            env.insert_field(field.java_name, field.ty);
        }
    }
    env
}

fn resolve_block_calls(
    block: &mut Block,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    constructors: &[ConstructorSymbol],
    env: &mut TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
    expected_return_type: Option<&JavaType>,
) {
    for stmt in &mut block.statements {
        resolve_stmt_calls(
            stmt,
            current_type,
            symbols,
            methods,
            constructors,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
            expected_return_type,
        );
        env.learn_stmt(stmt);
    }
}

fn resolve_stmt_calls(
    stmt: &mut Stmt,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    constructors: &[ConstructorSymbol],
    env: &mut TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
    expected_return_type: Option<&JavaType>,
) {
    if let Stmt::LocalType(local)=stmt {
        if let Some(binding)=env.callable_type_scope_span().and_then(|span|symbols.active_local_type_binding(local,current_type,span)){env.install_active_local_type(binding);}else{env.note_local_type_prefix(local);}
    }
    let precondition_loop = matches!(stmt, Stmt::While { .. });
    match stmt {
        Stmt::VarDecl {
            initializer: Some(expr),
            ty,
            ..
        } => {
            resolve_expr_calls_with_target(
                expr,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                Some(ty),
            );
            apply_target_type_to_constructor_expr(expr, ty, symbols, external_facts);
            resolve_lambda_with_expected_type(
                expr,
                ty,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        Stmt::VarDecl { .. } => {}
        Stmt::Assign { target, value } => {
            resolve_expr_calls(
                target,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let target_type = infer_resolver_expr_type_with_facts(
                target,
                current_type,
                symbols,
                env,
                external_facts,
            );
            resolve_expr_calls_with_target(
                value,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                Some(&target_type),
            );
            apply_target_type_to_constructor_expr(value, &target_type, symbols, external_facts);
            resolve_lambda_with_expected_type(
                value,
                &target_type,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        Stmt::Expr(expr) => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        Stmt::Return(Some(expr)) => {
            resolve_expr_calls_with_target(
                expr,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
            if let Some(target) = expected_return_type {
                resolve_lambda_with_expected_type(
                    expr,
                    target,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
                apply_target_type_to_constructor_expr(expr, target, symbols, external_facts);
            }
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            resolve_expr_calls(
                condition,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let mut then_env = env.scoped_for_condition(condition, true);
            resolve_block_calls(
                then_block,
                current_type,
                symbols,
                methods,
                constructors,
                &mut then_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
            if let Some(block) = else_block {
                let mut else_env = env.scoped_for_condition(condition, false);
                resolve_block_calls(
                    block,
                    current_type,
                    symbols,
                    methods,
                    constructors,
                    &mut else_env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    expected_return_type,
                );
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            resolve_expr_calls(
                condition,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let mut body_env = if precondition_loop {
                env.scoped_for_condition(condition, true)
            } else { env.clone() };
            resolve_block_calls(
                body,
                current_type,
                symbols,
                methods,
                constructors,
                &mut body_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                resolve_stmt_calls(
                    stmt,
                    current_type,
                    symbols,
                    methods,
                    constructors,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    expected_return_type,
                );
                env.learn_stmt(stmt);
            }
            if let Some(condition) = condition {
                resolve_expr_calls(
                    condition,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            let mut body_env = condition.as_ref().map(|condition|
                env.scoped_for_condition(condition, true)).unwrap_or_else(|| env.clone());
            for expr in update {
                resolve_expr_calls(
                    expr,
                    current_type,
                    symbols,
                    methods,
                    &mut body_env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            resolve_block_calls(
                body,
                current_type,
                symbols,
                methods,
                constructors,
                &mut body_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
        }
        Stmt::EnhancedFor {
            var_type,
            var_name,
            iterable,
            body,
            ..
        } => {
            resolve_expr_calls(
                iterable,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let mut body_env = env.clone();
            body_env.insert_local(var_name.clone(), var_type.clone());
            resolve_block_calls(
                body,
                current_type,
                symbols,
                methods,
                constructors,
                &mut body_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
        }
        Stmt::Switch { selector, cases } => {
            resolve_expr_calls(
                selector,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            for case in cases {
                for label in &mut case.labels {
                    if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                        resolve_expr_calls(
                            expr,
                            current_type,
                            symbols,
                            methods,
                            env,
                            diagnostics,
                            facts,
                            external_facts,
                            enclosing_member,
                        );
                    }
                }
                let mut case_env = env.clone();
                for stmt in &mut case.statements {
                    resolve_stmt_calls(
                        stmt,
                        current_type,
                        symbols,
                        methods,
                        constructors,
                        &mut case_env,
                        diagnostics,
                        facts,
                        external_facts,
                        enclosing_member,
                        expected_return_type,
                    );
                    case_env.learn_stmt(stmt);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                resolve_stmt_calls(
                    resource,
                    current_type,
                    symbols,
                    methods,
                    constructors,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    expected_return_type,
                );
                env.learn_stmt(resource);
            }
            resolve_block_calls(
                body,
                current_type,
                symbols,
                methods,
                constructors,
                &mut env.clone(),
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_return_type,
            );
            for catch in catches {
                // Qualified-only native exception identities deliberately have
                // no global short alias. Resolve a written short catch through
                // this callable's positive lexical TYPE selection instead of
                // teaching runtime subtype checks to guess its package.
                for ty in &mut catch.types {
                    let JavaType::Named { name, args } = ty else { continue; };
                    if !args.is_empty() || name.contains('.') || env.is_type_parameter_name(name) {
                        continue;
                    }
                    let selected = env.scoped_type_prefix_bindings()
                        .and_then(|scope| scope.get(name)).flatten();
                    if let Some(selected) = selected
                        && selected != name.as_str()
                        && crate::stdlib::jdk_exception_binary_name(selected) == Some(selected)
                        && crate::stdlib::jdk_exception_binary_name(name).is_none()
                        && !symbols.kind_by_type.contains_key(selected)
                    {
                        *name = selected.to_owned();
                    }
                }
                let mut catch_env = env.clone();
                for ty in &catch.types {
                    catch_env.insert_local(catch.source_name.clone(), ty.clone());
                }
                resolve_block_calls(
                    &mut catch.body,
                    current_type,
                    symbols,
                    methods,
                    constructors,
                    &mut catch_env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    expected_return_type,
                );
            }
            if let Some(block) = finally_block {
                resolve_block_calls(
                    block,
                    current_type,
                    symbols,
                    methods,
                    constructors,
                    &mut env.clone(),
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    expected_return_type,
                );
            }
        }
        Stmt::Throw(expr) => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        Stmt::ConstructorInvocation {
            kind,
            args,
            resolved,
        } => {
            for arg in args.iter_mut() {
                resolve_expr_calls(
                    arg,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            let arg_types = args
                .iter()
                .map(|arg| {
                    infer_resolver_expr_type_with_facts(
                        arg,
                        current_type,
                        symbols,
                        env,
                        external_facts,
                    )
                })
                .collect::<Vec<_>>();
            let constructor_owner = match kind {
                ConstructorInvocationKind::This => Some(current_type.to_string()),
                ConstructorInvocationKind::Super => symbols
                    .extends_by_type
                    .get(symbols.source_type_name(current_type))
                    .cloned(),
            };
            if let Some(constructor_owner) = constructor_owner {
                let constructed_type = match kind {
                    ConstructorInvocationKind::This => JavaType::Named {
                        name: current_type.to_string(),
                        args: symbols
                            .type_params_for(current_type)
                            .unwrap_or(&[])
                            .iter()
                            .map(|name| JavaType::Named {
                                name: name.clone(),
                                args: Vec::new(),
                            })
                            .collect(),
                    },
                    ConstructorInvocationKind::Super => symbols
                        .extends_type_by_type
                        .get(symbols.source_type_name(current_type))
                        .cloned()
                        .unwrap_or_else(|| JavaType::Named {
                            name: constructor_owner.clone(),
                            args: Vec::new(),
                        }),
                };
                // Chain declarations already carry owner-qualified SOURCE
                // and CLASS formals. Preserve them here; requalification in
                // an opaque inherited namespace would lose SOURCE members.
                let constructor_candidates = if matches!(kind, ConstructorInvocationKind::This) {
                    constructors.to_vec()
                } else {
                    symbols.constructors_for(&constructor_owner).to_vec()
                };
                match resolve_same_class_constructor(
                    &arg_types,
                    &constructor_candidates,
                    symbols,
                    external_facts,
                    Some(&constructed_type),
                    env,
                ) {
                    Ok(Some(mut constructor)) => {
                        refresh_constructor_derived_fields(
                            &mut constructor,
                            Some(&arg_types),
                            symbols,
                            external_facts,
                        );
                        if let Some(receipt)=&mut constructor.invocation {
                            if let Err(message)=invocation::finish_poly(receipt,args,current_type,symbols,env,external_facts){diagnostics.error("unproven_invocation_poly_argument",message.clone());receipt.validation_error=Some(message);}
                        }
                        *resolved = Some(constructor);
                    }
                    Ok(None) => facts.unresolved_target_facts.push(UnresolvedTargetFact {
                        enclosing_type: current_type.to_string(),
                        enclosing_member: enclosing_member.map(str::to_string),
                        kind: UnresolvedTargetKind::ConstructorDelegation,
                        target_name: match kind {
                            ConstructorInvocationKind::This => "this".to_string(),
                            ConstructorInvocationKind::Super => "super".to_string(),
                        },
                        receiver_type: Some(JavaType::Named {
                            name: constructor_owner.clone(),
                            args: Vec::new(),
                        }),
                        arg_types,
                        is_anonymous_class: false,
                        provenance: FactProvenance::ParsedSource,
                    }),
                    Err(message) => diagnostics.error(
                        "resolve_constructor_ambiguous",
                        format!("constructor {:?}: {message}", kind),
                    ),
                }
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => resolve_block_calls(
            block,
            current_type,
            symbols,
            methods,
            constructors,
            &mut env.clone(),
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
            expected_return_type,
        ),
        _ => {}
    }
}

fn apply_target_type_to_constructor_expr(
    expr: &mut Expr,
    target_ty: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) {
    match expr {
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            apply_target_type_to_constructor_expr(then_expr, target_ty, symbols, external_facts);
            apply_target_type_to_constructor_expr(else_expr, target_ty, symbols, external_facts);
            return;
        }
        Expr::Switch { cases, .. } => {
            for case in cases {
                apply_target_type_to_constructor_expr(
                    &mut case.value,
                    target_ty,
                    symbols,
                    external_facts,
                );
            }
            return;
        }
        _ => {}
    }
    // Native collection constructors need not have a modeled overload. Their
    // diamond still has a contextual element/key/value type. Retain it on the
    // expression so later capability inference sees the same instantiated
    // payload that lowering uses. Source constructors continue through the
    // hierarchy-aware binder solver below, never this positional platform ABI.
    if let Expr::New {
        ty,
        infer_type_arguments: true,
        resolved: None,
        ..
    } = expr
        && let JavaType::Named { name, .. } = &*ty
        && let JavaType::Named {
            name: target_name, ..
        } = target_ty
        && symbols.type_params_for(name).is_none()
        && symbols.type_params_for(target_name).is_none()
        && crate::stdlib::is_known_java_platform_subtype(name, target_name)
        && crate::stdlib::java_collection_kind_for_type(ty).is_some()
        && crate::stdlib::java_collection_kind_for_type(target_ty).is_some()
    {
        *ty = inferred_constructed_type(ty, Some(target_ty), name, symbols, external_facts);
        return;
    }
    let Expr::New {
        ty,
        infer_type_arguments,
        args,
        resolved: Some(resolved),
        ..
    } = expr
    else {
        return;
    };
    if !*infer_type_arguments {
        return;
    }
    let arg_types = constructor_argument_types_after_targeting(args, resolved);
    let Some(contextual) = contextual_constructed_type(
        ty,
        target_ty,
        resolved,
        arg_types.as_deref(),
        symbols,
        external_facts,
    ) else {
        // Object/raw/non-nominal targets contribute no generic equations.
        // In particular they must not erase argument-inferred witnesses.
        return;
    };
    resolved.constructed_type = contextual;
    refresh_constructor_derived_fields(resolved, None, symbols, external_facts);
    apply_constructor_param_targets(args, resolved, symbols, external_facts);
    // Nested diamond arguments now have their own target constraints. Refresh
    // coercion evidence with those instantiated types, not the old raw types.
    let arg_types = constructor_argument_types_after_targeting(args, resolved);
    refresh_constructor_derived_fields(resolved, arg_types.as_deref(), symbols, external_facts);
}

fn constructor_argument_types_after_targeting(
    args: &[Expr],
    constructor: &ResolvedConstructor,
) -> Option<Vec<JavaType>> {
    let previous = constructor_arg_actual_types(constructor).unwrap_or_default();
    args.iter()
        .enumerate()
        .map(|(index, argument)| match argument {
            Expr::New {
                resolved: Some(nested),
                ..
            } => Some(nested.constructed_type.clone()),
            _ => previous.get(index).cloned(),
        })
        .collect()
}

fn contextual_constructed_type(
    parsed_ty: &JavaType,
    target_ty: &JavaType,
    constructor: &ResolvedConstructor,
    arg_types: Option<&[JavaType]>,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<JavaType> {
    let target_ty = crate::types::generic_read_type(target_ty);
    let JavaType::Named {
        name: target_name,
        args: target_args,
    } = &target_ty
    else {
        return None;
    };
    if target_args.is_empty() {
        return None;
    }
    let Some(type_params) = symbols.type_params_for(&constructor.declaring_type) else {
        let inferred = inferred_constructed_type(
            parsed_ty,
            Some(&target_ty),
            &constructor.declaring_type,
            symbols,
            external_facts,
        );
        return matches!(&inferred, JavaType::Named { args, .. } if !args.is_empty())
            .then_some(inferred);
    };
    let formal_owner = JavaType::Named {
        name: constructor.declaring_type.clone(),
        args: type_params
            .iter()
            .map(|name| JavaType::Named {
                name: name.clone(),
                args: vec![],
            })
            .collect(),
    };
    // Project the owner's formal frame through its real hierarchy. Copying
    // target arguments by position is wrong for Child<A,B> extends Base<B,A>.
    let formal_target_args = symbols.source_supertype_args(&formal_owner, target_name)?;
    let formal_target = JavaType::Named {
        name: target_name.clone(),
        args: formal_target_args,
    };
    let mut context = HashMap::new();
    collect_method_type_substitutions(
        &formal_target,
        &target_ty,
        &mut context,
        symbols,
        Some(type_params),
    );
    let mut arguments = arg_types
        .and_then(|types| {
            constructor_argument_type_substitutions(constructor, types, symbols, external_facts)
        })
        .unwrap_or_default();
    if let Some(receipt) = constructor.invocation.as_deref()
        && receipt.validation_error.is_none()
    {
        // These bindings came from the same selected declaration's candidate
        // equations, including callback results which have no standalone type.
        // A contextual wildcard leaves that internal witness intact.
        arguments.extend(receipt.owner_substitutions.iter().cloned());
    }
    let bounds = symbols
        .type_param_bounds_for(&constructor.declaring_type)
        .unwrap_or(&[]);
    let args = type_params
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let actual = arguments
                .get(parameter)
                .filter(|ty| constructor_witness_is_instantiated(ty, symbols));
            let target = context.get(parameter).or(actual)?;
            Some(match target {
                JavaType::Wildcard(Some(WildcardBound::Extends(bound))) => actual
                    .filter(|actual| java_type_assignable(actual, bound, symbols, external_facts))
                    .cloned()
                    .unwrap_or_else(|| (**bound).clone()),
                JavaType::Wildcard(Some(WildcardBound::Super(bound))) => actual
                    .filter(|actual| java_type_assignable(bound, actual, symbols, external_facts))
                    .cloned()
                    .unwrap_or_else(|| (**bound).clone()),
                JavaType::Wildcard(None) => actual.cloned().unwrap_or_else(|| {
                    bounds
                        .get(index)
                        .and_then(Option::as_ref)
                        .map(|bound| substitute_method_type_variables(bound, &context))
                        .unwrap_or_else(|| JavaType::Named {
                            name: "Object".into(),
                            args: vec![],
                        })
                }),
                other => other.clone(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(JavaType::Named {
        name: constructor.declaring_type.clone(),
        args,
    })
}

fn constructor_witness_is_instantiated(ty: &JavaType, symbols: &ProgramSymbols) -> bool {
    match ty {
        JavaType::Named { name, args } => {
            symbols
                .type_params_for(name)
                .is_none_or(|params| params.len() == args.len())
                && args
                    .iter()
                    .all(|arg| constructor_witness_is_instantiated(arg, symbols))
        }
        JavaType::Array(element) | JavaType::Nullable(element) => constructor_witness_is_instantiated(element, symbols),
        JavaType::Wildcard(_) | JavaType::Unknown(_) => false,
        _ => true,
    }
}

fn apply_constructor_param_targets(
    args: &mut [Expr],
    constructor: &ResolvedConstructor,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) {
    if let Some(receipt)=&constructor.invocation {
        for(arg,target)in args.iter_mut().zip(&receipt.argument_targets){apply_target_type_to_constructor_expr(arg,target,symbols,external_facts);}
    }else{
        for (arg, param) in args.iter_mut().zip(&constructor.params) {apply_target_type_to_constructor_expr(arg, &param.ty, symbols, external_facts);}
    }
}

fn constructor_params_for_constructed_type(
    constructor: &ResolvedConstructor,
    symbols: &ProgramSymbols,
) -> Vec<Param> {
    constructor_params_for_type(constructor, &constructor.constructed_type, symbols)
}

fn constructor_params_for_type(
    constructor: &ResolvedConstructor,
    constructed_type: &JavaType,
    symbols: &ProgramSymbols,
) -> Vec<Param> {
    let declaration = symbols
        .constructors_for(&constructor.declaring_type)
        .iter()
        .find(|declaration| {
            declaration.rust_name == constructor.rust_name
                && declaration.params.len() == constructor.params.len()
        });
    let member_type_params = declaration
        .map(|decl| decl.type_params.as_slice())
        .unwrap_or(&[]);
    let declared_params = declaration
        .map(|declaration| symbols.constructor_formal_params(declaration))
        .unwrap_or_else(||constructor.params.iter().map(|param|{
            let mut param=param.clone();
            param.ty=symbols.member_type_in_owner(&param.ty,&constructor.declaring_type,member_type_params);
            param
        }).collect());
    let JavaType::Named { name, args } = constructed_type else {
        return constructor.params.clone();
    };
    let Some(type_params) = symbols.type_params_for(name) else {
        return constructor.params.clone();
    };
    let substitutions = type_params
        .iter()
        .zip(args)
        .filter(|(param, _)| !member_type_params.contains(param))
        .map(|(param, arg)| (param.clone(), arg.clone()))
        .collect::<HashMap<_, _>>();
    declared_params
        .iter()
        .map(|param| Param {
            name: param.name.clone(),
            source_name: param.source_name.clone(),
            ty: substitute_method_type_variables(
                &param.ty,
                &substitutions,
            ),
            is_varargs: param.is_varargs,
            binding: param.binding.clone(),
        })
        .collect()
}

fn refresh_constructor_derived_fields(
    constructor: &mut ResolvedConstructor,
    arg_types: Option<&[JavaType]>,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) {
    if let Some(receipt)=constructor.invocation.as_deref() {
        let actuals=arg_types.map(<[JavaType]>::to_vec).unwrap_or_else(||receipt.argument_coercions.iter().map(|e|e.actual.clone()).collect());
        match invocation::refresh_constructor(receipt,&constructor.constructed_type,&actuals,symbols,external_facts) {
            Ok(updated)=>{constructor.params=updated.instantiated_params.clone();constructor.arg_coercions=updated.argument_coercions.clone();constructor.invocation=Some(Box::new(updated));}
            Err(message)=>{if let Some(receipt)=&mut constructor.invocation{receipt.validation_error=Some(message);}}
        }
        return;
    }
    let recovered_arg_types = arg_types
        .is_none()
        .then(|| constructor_arg_actual_types(constructor))
        .flatten();
    let effective_arg_types = arg_types.or(recovered_arg_types.as_deref());

    constructor.params = constructor_params_for_constructed_type(constructor, symbols);

    if let Some(arg_types) = effective_arg_types {
        let param_types = constructor
            .params
            .iter()
            .map(|param| param.ty.clone())
            .collect::<Vec<_>>();
        constructor.arg_coercions = java_coercion_evidence_for_params(
            &constructor.params,
            &param_types,
            arg_types,
            symbols,
            external_facts,
        );
    }
}

fn constructor_arg_actual_types(constructor: &ResolvedConstructor) -> Option<Vec<JavaType>> {
    let arg_count = constructor
        .arg_coercions
        .iter()
        .map(|coercion| coercion.arg_index)
        .max()
        .map_or(0, |index| index + 1);
    let mut arg_types = vec![None; arg_count];
    for coercion in &constructor.arg_coercions {
        if let Some(slot) = arg_types.get_mut(coercion.arg_index) {
            *slot = Some(coercion.actual.clone());
        }
    }
    arg_types.into_iter().collect()
}

fn inferred_constructed_type(
    parsed_ty: &JavaType,
    target_ty: Option<&JavaType>,
    declaring_type: &str,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> JavaType {
    let JavaType::Named { name, args } = parsed_ty else {
        return parsed_ty.clone();
    };
    if !args.is_empty() {
        return parsed_ty.clone();
    }
    let Some(JavaType::Named {
        name: target_name,
        args: target_args,
    }) = target_ty
    else {
        return JavaType::Named {
            name: declaring_type.to_string(),
            args: Vec::new(),
        };
    };
    if target_args.is_empty() {
        return JavaType::Named {
            name: declaring_type.to_string(),
            args: Vec::new(),
        };
    }
    let source_name = symbols.source_type_name(name);
    let source_target = symbols.source_type_name(target_name);
    if source_name != source_target
        && !crate::stdlib::is_known_java_subtype(source_name, source_target)
        && symbols
            .source_subtype_distance(source_name, source_target, external_facts)
            .is_none()
    {
        return JavaType::Named {
            name: declaring_type.to_string(),
            args: Vec::new(),
        };
    }
    JavaType::Named {
        name: declaring_type.to_string(),
        args: target_args.clone(),
    }
}

fn diamond_constructed_type_from_arguments(
    constructor: &ResolvedConstructor,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<JavaType> {
    let type_params = symbols.type_params_for(&constructor.declaring_type)?;
    if type_params.is_empty() {
        return None;
    }
    let substitutions =
        constructor_argument_type_substitutions(constructor, arg_types, symbols, external_facts)?;
    // Unconstrained parameters still need target typing; do not manufacture
    // an erasure and then treat it as inference evidence at later call sites.
    let args = type_params
        .iter()
        .map(|param| substitutions.get(param).cloned())
        .collect::<Option<Vec<_>>>()?;
    if constructor
        .params
        .iter()
        .zip(arg_types)
        .any(|(param, actual)| {
            !java_type_assignable(
                actual,
                &substitute_method_type_variables(&param.ty, &substitutions),
                symbols,
                external_facts,
            )
        })
    {
        return None;
    }
    Some(JavaType::Named {
        name: constructor.declaring_type.clone(),
        args,
    })
}

/// Retain partial lower constraints for contextual inference. A constructor
/// taking only Actual cannot infer its owner's other parameters from arguments
/// alone, but its Actual evidence must not be discarded for that reason.
fn constructor_argument_type_substitutions(
    constructor: &ResolvedConstructor,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<HashMap<String, JavaType>> {
    let type_params = symbols.type_params_for(&constructor.declaring_type)?;
    let raw_owner = JavaType::Named {
        name: constructor.declaring_type.clone(),
        args: vec![],
    };
    let declared_params = constructor_params_for_type(constructor, &raw_owner, symbols);
    let mut substitutions = HashMap::new();
    for (param, actual) in declared_params.iter().zip(arg_types) {
        let mut evidence = HashMap::new();
        collect_method_type_substitutions(
            &param.ty,
            actual,
            &mut evidence,
            symbols,
            Some(type_params),
        );
        for (name, actual) in evidence {
            if is_null_type(&actual) {
                continue;
            }
            if let Some(previous) = substitutions.get(&name) {
                let common = resolver_common_type(previous, &actual, symbols, external_facts);
                if matches!(common, JavaType::Unknown(_)) {
                    return None;
                }
                substitutions.insert(name, common);
            } else {
                substitutions.insert(name, actual);
            }
        }
    }
    Some(substitutions)
}

/// Select a modeled native interface's inherited constant in the original
/// Java VALUE namespace, before erasing an unqualified name to a Rust local.
/// Unknown ancestors and source-field collisions deliberately grant no native
/// owner. In particular, a sorted hierarchy traversal is not field precedence.
fn unqualified_inherited_native_constant_owner(
    name: &str,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<String> {
    if facts.disable_builtin_external_packs
        || env.local_type(name).is_some()
        || env.local_type(&crate::parser::to_snake_case(name)).is_some()
    {
        return None;
    }
    // Each candidate retains its actual declaring field owner. A diamond
    // reaching the same declaration is one candidate; different declarations
    // may never win merely by queue order.
    fn collect(
        owner: &str, name: &str, symbols: &ProgramSymbols, facts: &FactSet,
        visited: &mut HashSet<String>, candidates: &mut HashSet<String>,
    ) -> bool {
        let source = symbols.source_type_name(owner);
        if symbols.kind_by_type.contains_key(source) {
            if !visited.insert(source.to_owned()) { return true; }
            if symbols.fields_by_type.get(source).into_iter().flatten()
                .any(|field| !field.is_type_selector && field.java_name == name)
            {
                // Keep source member resolution authoritative. Even a
                // nonconstant or inaccessible source member is not evidence
                // that this spelling selects a native constant.
                return false;
            }
            for (position, parent) in symbols.extends_by_type.get(source).into_iter()
                .chain(symbols.implements_by_type.get(source).into_iter().flatten()).enumerate()
            {
                let selected = symbols.original_declarations_by_type.get(source)
                    .and_then(|id| symbols.original_native_parent_names.iter()
                        .find(|(original, slot, _)| original==id && *slot==position)
                        .map(|(_,_,owner)| owner.as_str()))
                    .unwrap_or(parent);
                if !collect(selected, name, symbols, facts, visited, candidates) {
                    return false;
                }
            }
            true
        } else {
            // Parent spellings were interpreted in the source-symbol input's
            // original unit. Only exact qualified native model keys count;
            // canonical_external_receiver_type_key would also admit leaves.
            let Some(fields) = crate::stdlib::native_interface_constant_field_names(owner)
                else { return false; };
            if fields.contains(&name) {
                // A user/source field policy cannot be silently replaced by
                // the builtin declaration/value model.
                if facts.external_field_facts.iter().any(|field|
                    field.field.type_name() == owner && field.field.field_name() == name
                        && field.provenance != FactProvenance::BuiltinExternalModel)
                {
                    return false;
                }
                candidates.insert(owner.to_owned());
            }
            true
        }
    }
    for scope in symbols.lexical_type_scope(current_type) {
        let mut candidates = HashSet::new();
        if !collect(&scope, name, symbols, facts, &mut HashSet::new(), &mut candidates) {
            return None;
        }
        match candidates.len() {
            0 => {},
            1 => return candidates.into_iter().next(),
            _ => return None,
        }
    }
    None
}

fn resolve_expr_calls(
    expr: &mut Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    resolve_expr_calls_with_target(expr, current_type, symbols, methods, env,
        diagnostics, facts, external_facts, enclosing_member, None);
}

#[allow(clippy::too_many_arguments)]
fn resolve_expr_calls_with_target(
    expr: &mut Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
    expected_type: Option<&JavaType>,
) {
    let initializer_expr_site=crate::original_java_authority::ResolverInitializerExpressionSite::of(expr);

    // Java inherited members precede static imports. Bind the declaration
    // owner while local/source VALUE scope and original ancestor types are
    // still available; ordinary qualified member planning owns the value.
    if let Expr::Var(name, value_origin) = expr
        && let Some(owner) = unqualified_inherited_native_constant_owner(
            name, current_type, symbols, env, facts,
        )
    {
        *expr = Expr::FieldAccess(Box::new(Expr::Var(owner, Default::default())), name.clone(), value_origin.clone());
    }
    // Bind explicit imported value fields before call/type inference. Deferring
    // this to rendering makes `VALUE.method()` invent a receiver type VALUE,
    // contaminating effects, storage and generated facade inventories.
    if let Expr::Var(name, value_origin) = expr
        && env
            .local_type(name)
            .or_else(|| env.local_type(&crate::parser::to_snake_case(name)))
            .is_none()
        && env
            .field_type(name)
            .or_else(|| env.field_type(&crate::parser::to_snake_case(name)))
            .is_none()
        && let Some(Some(owner)) = external_facts.static_member_imports.get(name)
        && (symbols
            .fields_for_hierarchy(owner)
            .iter()
            .any(|field| field.is_static && field.java_name == *name)
            || external_facts
                .lookup
                .external_field_for(owner, name)
                .cloned()
                .or_else(|| {
                    (!external_facts.disable_builtin_external_packs)
                        .then(|| crate::external_packs::external_field_for(owner, name))
                        .flatten()
                })
                .is_some_and(|field| {
                    matches!(
                        field.field_kind,
                        ExternalFieldKind::StaticFinal | ExternalFieldKind::EnumVariant
                    )
                }))
    {
        *expr = Expr::FieldAccess(Box::new(Expr::Var(owner.clone(), Default::default())), name.clone(), value_origin.clone());
    }
    match expr {
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => {
            resolve_expr_calls(
                receiver,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            record_unresolved_field_access(
                expr,
                current_type,
                symbols,
                env,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        Expr::ArrayAccess(array, index) => {
            resolve_expr_calls(
                array,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            resolve_expr_calls(
                index,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        Expr::Binary { op, left, right } => {
            resolve_expr_calls(
                left,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let mut scoped_env;
            let right_env = if matches!(op, crate::java_ir::BinaryOp::And | crate::java_ir::BinaryOp::Or) {
                scoped_env = env.scoped_for_condition(left, *op == crate::java_ir::BinaryOp::And);
                &mut scoped_env
            } else { env };
            let assignment_target = matches!(op, crate::java_ir::BinaryOp::Assign)
                .then(|| infer_resolver_expr_type_with_facts(left, current_type, symbols, env, external_facts));
            resolve_expr_calls_with_target(
                right, current_type, symbols, methods, right_env, diagnostics,
                facts, external_facts, enclosing_member, assignment_target.as_ref(),
            );
            if let Some(target) = &assignment_target {
                apply_target_type_to_constructor_expr(right, target, symbols, external_facts);
                resolve_lambda_with_expected_type(right, target, current_type, symbols,
                    methods, right_env, diagnostics, facts, external_facts, enclosing_member);
            }
        }
        Expr::Unary { expr, .. } => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            resolve_expr_calls(
                condition,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
            let mut then_env = env.scoped_for_condition(condition, true);
            let mut else_env = env.scoped_for_condition(condition, false);
            resolve_expr_calls_with_target(
                then_expr,
                current_type,
                symbols,
                methods,
                &mut then_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_type,
            );
            resolve_expr_calls_with_target(
                else_expr,
                current_type,
                symbols,
                methods,
                &mut else_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                expected_type,
            );
        }
        Expr::Switch { selector, cases } => {
            resolve_expr_calls(selector, current_type, symbols, methods, env,
                diagnostics, facts, external_facts, enclosing_member);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(value) = label {
                        resolve_expr_calls(value, current_type, symbols, methods, env,
                            diagnostics, facts, external_facts, enclosing_member);
                    }
                }
                resolve_expr_calls_with_target(&mut case.value, current_type, symbols,
                    methods, env, diagnostics, facts, external_facts, enclosing_member, expected_type);
            }
        }
        Expr::Call {
            origin,
            receiver,
            name,
            args,
            resolved,
            type_args,
            ..
        } => {
            if let Some(receiver) = receiver {
                resolve_expr_calls(
                    receiver,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            let receiver_type = receiver.as_deref().map(|receiver| {
                infer_resolver_expr_type_with_facts(
                    receiver,
                    current_type,
                    symbols,
                    env,
                    external_facts,
                )
            });
            let defer_stream_lambda_arg =
                should_defer_stream_lambda_arg_resolution(receiver_type.as_ref(), name, args);
            let explicit_composition_argument = receiver_type.as_ref().and_then(|receiver_ty| {
                if type_args.len() != 1
                    || crate::stdlib::NativeFunctionalComposition::for_call(name, args.len())
                        .is_none()
                {
                    return None;
                }
                if matches!(receiver_ty, JavaType::Named { name, .. }
                    if symbols.source_type_kind(name).is_some())
                {
                    return None;
                }
                crate::stdlib::NativeGenericCompositionContract::for_call(
                    receiver_ty,
                    name,
                    args.len(),
                )
                .map(|contract| contract.instantiate(&type_args[0]).0)
            });
            let diamond_targets = receiver.as_deref().filter(|_| external_facts.replay_source_diamond_targets).and_then(|receiver| {
                original_source_diamond_call_targets(
                    origin, receiver, name, args, type_args, current_type, symbols, env,
                )
            });
            for (arg_index, arg) in args.iter_mut().enumerate() {
                if defer_stream_lambda_arg && arg_index == 0 {
                    continue;
                }
                resolve_expr_calls_with_target(
                    arg,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                    diamond_targets.as_ref().and_then(|(_, targets)| targets[arg_index].as_ref()),
                );
                if arg_index == 0
                    && let Some(expected) = &explicit_composition_argument
                {
                    resolve_lambda_with_expected_type(
                        arg,
                        expected,
                        current_type,
                        symbols,
                        methods,
                        env,
                        diagnostics,
                        facts,
                        external_facts,
                        enclosing_member,
                    );
                }
            }

            resolve_stream_map_lambda_arg(
                receiver_type.as_ref(),
                name,
                args,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );

            let arg_types = args
                .iter()
                .map(|arg| {
                    infer_resolver_expr_type_with_facts(
                        arg,
                        current_type,
                        symbols,
                        env,
                        external_facts,
                    )
                })
                .collect::<Vec<_>>();
            if let Some(call) = native_throwable_text::resolve(
                origin, receiver.as_deref(), name, args, type_args, current_type,
                symbols, env, external_facts,
            ) { *resolved = Some(call); return; }
            if let Some(call) = native_object_clone::resolve(
                receiver.as_deref(), name, args, &arg_types, type_args, current_type,
                symbols, env, external_facts,
            ) { *resolved = Some(call); return; }
            if let Some(call) = native_object_text::resolve(
                receiver.as_deref(), name, args, &arg_types, type_args, current_type,
                symbols, env, external_facts,
            ) { *resolved = Some(call); return; }
            if let Some(call) = receiver.as_deref().and_then(|receiver| {
                native_optional_empty_call(receiver, name, args, type_args, None, current_type, symbols, env)
            }) { *resolved = Some(call); return; }
            if let Some(call) = receiver.as_deref().and_then(|receiver| {
                native_stream_generate_call(receiver, name, args, type_args, None,
                    current_type, symbols, env, external_facts)
            }) {
                resolve_lambda_with_expected_type(
                    &mut args[0], &call.arg_target_types[0], current_type, symbols,
                    methods, env, diagnostics, facts, external_facts, enclosing_member,
                );
                *resolved = Some(call);
                return;
            }
            if let Some(call) = receiver.as_deref().and_then(|receiver| {
                native_iterator_factory_call(
                    receiver,
                    name,
                    &arg_types,
                    symbols,
                    env,
                    external_facts,
                )
            }) {
                *resolved = Some(call);
                return;
            }
            if receiver.is_none()
                || receiver
                    .as_deref()
                    .is_some_and(|expr| matches!(expr, Expr::This))
            {
                if receiver.is_none()
                    && let Some(enum_call) =
                        source_enum_synthetic_call(current_type, name, arg_types.len(), symbols)
                {
                    *resolved = Some(enum_call);
                    return;
                }
                let unqualified_methods = if receiver.is_none() {
                    symbols.methods_for_unqualified_call(current_type)
                } else {
                    methods.to_vec()
                };
                let interface_this = receiver.as_deref().filter(|value|matches!(value,Expr::This))
                    .filter(|_|symbols.source_type_kind(current_type)==Some(TypeKind::Interface))
                    .map(|_|JavaType::Named{name:current_type.to_string(),args:Vec::new()});
                match resolve_same_class_call_with_type_args_and_exprs_and_target(
                    name,
                    &arg_types,
                    &unqualified_methods,
                    symbols,
                    external_facts,
                    interface_this.as_ref(),
                    env,
                    type_args,
                    Some((args.as_slice(), current_type)),
                    expected_type,
                ) {
                    Ok(Some(mut selection)) => {
                        resolve_target_typed_lambda_args(
                            args,
                            &selection.params,
                            current_type,
                            symbols,
                            methods,
                            env,
                            diagnostics,
                            facts,
                            external_facts,
                            enclosing_member,
                        );
                        if let Some(receipt)=&mut selection.call.invocation {
                            if let Err(message)=invocation::finish_poly(receipt,args,current_type,symbols,env,external_facts) {
                                diagnostics.error("unproven_invocation_poly_argument",message.clone());receipt.validation_error=Some(message);
                            }
                        }
                        *resolved = Some(selection.call);
                    }
                    Ok(None) => facts.unresolved_target_facts.push(UnresolvedTargetFact {
                        enclosing_type: current_type.to_string(),
                        enclosing_member: enclosing_member.map(str::to_string),
                        kind: UnresolvedTargetKind::MethodCall,
                        target_name: name.clone(),
                        receiver_type: if receiver.is_none()
                            && crate::stdlib::is_known_receiverless_static_utility_method(
                                name,
                                arg_types.len(),
                            ) {
                            None
                        } else {
                            Some(JavaType::Named {
                                name: current_type.to_string(),
                                args: Vec::new(),
                            })
                        },
                        arg_types,
                        is_anonymous_class: false,
                        provenance: FactProvenance::ParsedSource,
                    }),
                    Err(message) => diagnostics.error(
                        "resolve_call_ambiguous",
                        format!("{message}; caller={current_type}::{}; call={name}; actual_arguments={arg_types:?}; explicit_type_arguments={type_args:?}", enclosing_member.unwrap_or("<initializer>")),
                    ),
                }
            } else if let Some(receiver_ty) = receiver.as_deref().and_then(|receiver| {
                source_static_type_receiver(receiver, current_type, symbols, env)
            }) {
                let receiver_methods = symbols
                    .methods_for_hierarchy(&receiver_ty)
                    .into_iter()
                    .filter(|method| method.is_static)
                    .collect::<Vec<_>>();
                match resolve_same_class_call_with_type_args_and_exprs_and_target(
                    name,
                    &arg_types,
                    &receiver_methods,
                    symbols,
                    external_facts,
                    None,
                    env,
                    type_args,
                    Some((args.as_slice(), current_type)),
                    expected_type,
                ) {
                    Ok(Some(mut selection)) => {
                        resolve_target_typed_lambda_args(
                            args,
                            &selection.params,
                            current_type,
                            symbols,
                            methods,
                            env,
                            diagnostics,
                            facts,
                            external_facts,
                            enclosing_member,
                        );
                        if let Some(receipt)=&mut selection.call.invocation {
                            if let Err(message)=invocation::finish_poly(receipt,args,current_type,symbols,env,external_facts) {
                                diagnostics.error("unproven_invocation_poly_argument",message.clone());receipt.validation_error=Some(message);
                            }
                        }
                        *resolved = Some(selection.call);
                    }
                    Ok(None) => facts.unresolved_target_facts.push(UnresolvedTargetFact {
                        enclosing_type: current_type.to_string(),
                        enclosing_member: enclosing_member.map(str::to_string),
                        kind: UnresolvedTargetKind::MethodCall,
                        target_name: name.clone(),
                        receiver_type: Some(JavaType::Named {
                            name: receiver_ty,
                            args: Vec::new(),
                        }),
                        arg_types,
                        is_anonymous_class: false,
                        provenance: FactProvenance::ParsedSource,
                    }),
                    Err(message) => diagnostics.error(
                        "resolve_call_ambiguous",
                        format!("{message}; caller={current_type}::{}; call={name}; actual_arguments={arg_types:?}; explicit_type_arguments={type_args:?}", enclosing_member.unwrap_or("<initializer>")),
                    ),
                }
            } else if let Some((receiver_ty, receiver_actual_ty)) =
                receiver.as_deref().and_then(|receiver| {
                    source_receiver_type_for_method(
                        receiver,
                        name,
                        arg_types.len(),
                        current_type,
                        symbols,
                        env,
                    )
                })
            {
                let receiver_methods = symbols.methods_for_hierarchy(&receiver_ty);
                match resolve_same_class_call_with_type_args_and_exprs_and_target(
                    name,
                    &arg_types,
                    &receiver_methods,
                    symbols,
                    external_facts,
                    Some(&receiver_actual_ty),
                    env,
                    type_args,
                    Some((args.as_slice(), current_type)),
                    expected_type,
                ) {
                    Ok(Some(mut selection)) => {
                        if let Some((original, _)) = &diamond_targets
                            && (selection.call.declaring_type != original.declaring_type
                                || selection.call.rust_name != original.rust_name)
                        {
                            diagnostics.error(
                                "original_source_diamond_overload_mismatch",
                                format!("target-typed argument changed the selected source overload of {name}"),
                            );
                            return;
                        }
                        resolve_target_typed_lambda_args(
                            args,
                            &selection.params,
                            current_type,
                            symbols,
                            methods,
                            env,
                            diagnostics,
                            facts,
                            external_facts,
                            enclosing_member,
                        );
                        if let Some(receipt)=&mut selection.call.invocation {
                            if let Err(message)=invocation::finish_poly(receipt,args,current_type,symbols,env,external_facts) {
                                diagnostics.error("unproven_invocation_poly_argument",message.clone());receipt.validation_error=Some(message);
                            }
                        }
                        *resolved = Some(selection.call);
                    }
                    Ok(None) => facts.unresolved_target_facts.push(UnresolvedTargetFact {
                        enclosing_type: current_type.to_string(),
                        enclosing_member: enclosing_member.map(str::to_string),
                        kind: UnresolvedTargetKind::MethodCall,
                        target_name: name.clone(),
                        receiver_type: Some(JavaType::Named {
                            name: receiver_ty,
                            args: Vec::new(),
                        }),
                        arg_types,
                        is_anonymous_class: false,
                        provenance: FactProvenance::ParsedSource,
                    }),
                    Err(message) => diagnostics.error(
                        "resolve_call_ambiguous",
                        format!("{message}; caller={current_type}::{}; call={name}; actual_arguments={arg_types:?}; explicit_type_arguments={type_args:?}", enclosing_member.unwrap_or("<initializer>")),
                    ),
                }
            } else if let Some(identity_call) = receiver.as_deref().and_then(|receiver| {
                let receiver_ty = infer_resolver_expr_type_with_facts(
                    receiver,
                    current_type,
                    symbols,
                    env,
                    external_facts,
                );
                let owner = match &receiver_ty {
                    JavaType::Named { name, .. } | JavaType::Unknown(name) => name,
                    _ => return None,
                };
                if symbols.source_type_kind(owner).is_some() {
                    return None;
                }
                let target = crate::call_plan::plan_native_java_static_owner_call(
                    owner,
                    name,
                    Some(args),
                    env,
                )?;
                let index = target.checked_identity_argument_index()?;
                Some(ResolvedCall {
                    invocation: None,
                    type_args: Vec::new(),
                    declaring_type: crate::stdlib::canonical_external_receiver_type_key(owner),
                    rust_name: crate::parser::to_snake_case(name),
                    kind: CallKind::Static,
                    return_type: arg_types.get(index)?.clone(),
                    // This generic identity boundary preserves its argument's
                    // carrier until all arguments have been evaluated. A
                    // non-null formal ABI would unwrap it too early.
                    arg_target_types: Vec::new(),
                    arg_coercions: Vec::new(),
                })
            }) {
                *resolved = Some(identity_call);
            } else if let Some(enum_call) = receiver.as_deref().and_then(|receiver| {
                external_enum_synthetic_call(
                    receiver,
                    name,
                    arg_types.len(),
                    current_type,
                    symbols,
                    env,
                    external_facts,
                )
            }) {
                *resolved = Some(enum_call);
            } else {
                let receiver_type = receiver.as_deref().map(|receiver| {
                    unresolved_receiver_type(receiver, current_type, symbols, env, external_facts)
                });
                facts.unresolved_target_facts.push(UnresolvedTargetFact {
                    enclosing_type: current_type.to_string(),
                    enclosing_member: enclosing_member.map(str::to_string),
                    kind: UnresolvedTargetKind::MethodCall,
                    target_name: name.clone(),
                    receiver_type,
                    arg_types,
                    is_anonymous_class: false,
                    provenance: FactProvenance::ParsedSource,
                });
            }
        }
        Expr::New { origin,
            ty,
            infer_type_arguments,
            qualifier,
            args,
            body,
            resolved,
        } => {
            if let Some(qualifier) = qualifier {
                resolve_expr_calls(
                    qualifier,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            for arg in args.iter_mut() {
                resolve_expr_calls(
                    arg,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
            if let JavaType::Named { name, .. } | JavaType::Unknown(name) = &*ty {
                let arg_types = args
                    .iter()
                    .map(|arg| {
                        infer_resolver_expr_type_with_facts(
                            arg,
                            current_type,
                            symbols,
                            env,
                            external_facts,
                        )
                    })
                    .collect::<Vec<_>>();
                let constructor_candidates = symbols.constructors_for_new_in_body(name, current_type,env);
                let owner_diamond = *infer_type_arguments
                    && symbols.type_params_for(name).is_some_and(|params| !params.is_empty())
                    && !matches!(symbols.source_type_kind(name), Some(TypeKind::Interface));
                let selection = if owner_diamond {
                    resolve_diamond_class_constructor(
                        &arg_types, args, expected_type, current_type,
                        &constructor_candidates, symbols, external_facts, env,
                    )
                } else if body.is_some() {
                    resolve_anonymous_class_constructor(
                        name,
                        &arg_types,
                        &constructor_candidates,
                        symbols,
                        external_facts,
                        Some(ty),
                        env,
                    )
                } else {
                    resolve_same_class_constructor(
                        &arg_types,
                        &constructor_candidates,
                        symbols,
                        external_facts,
                        Some(ty),
                        env,
                    )
                };
                match selection {
                    Ok(Some(mut constructor)) => {
                        if !owner_diamond {
                            constructor.constructed_type = if *infer_type_arguments {
                                diamond_constructed_type_from_arguments(
                                    &constructor,
                                    &arg_types,
                                    symbols,
                                    external_facts,
                                )
                            } else {
                                None
                            }
                            .unwrap_or_else(|| {
                                inferred_constructed_type(
                                    ty,
                                    None,
                                    &constructor.declaring_type,
                                    symbols,
                                    external_facts,
                                )
                            });
                        }
                        refresh_constructor_derived_fields(
                            &mut constructor,
                            Some(&arg_types),
                            symbols,
                            external_facts,
                        );
                        apply_constructor_param_targets(
                            args,
                            &constructor,
                            symbols,
                            external_facts,
                        );
                        let actual_params=constructor.invocation.as_deref().map(invocation::actual_params).unwrap_or_else(||constructor.params.clone());
                        resolve_target_typed_lambda_args(
                            args,
                            &actual_params,
                            current_type,
                            symbols,
                            methods,
                            env,
                            diagnostics,
                            facts,
                            external_facts,
                            enclosing_member,
                        );
                        if let Some(receipt)=&mut constructor.invocation {
                            if let Err(message)=invocation::finish_poly(receipt,args,current_type,symbols,env,external_facts){diagnostics.error("unproven_invocation_poly_argument",message.clone());receipt.validation_error=Some(message);}
                        }
                        *resolved = Some(constructor);
                    }
                    Ok(None) => facts.unresolved_target_facts.push(UnresolvedTargetFact {
                        enclosing_type: current_type.to_string(),
                        enclosing_member: enclosing_member.map(str::to_string),
                        kind: UnresolvedTargetKind::ConstructorCall,
                        target_name: name.clone(),
                        receiver_type: Some(ty.clone()),
                        arg_types,
                        is_anonymous_class: body.is_some(),
                        provenance: FactProvenance::ParsedSource,
                    }),
                    Err(message) => diagnostics.error(
                        "resolve_constructor_ambiguous",
                        format!("constructor {name}: {message}"),
                    ),
                }
            }
            if let Some(members) = body {
                let initializer_owner=origin.anonymous_class().and_then(|original|external_facts.initializer_permit.as_ref()?.owner_for_anonymous(initializer_expr_site,original));
                let mut anonymous_env = env.clone();
                let mut fields = match &*ty {
                    JavaType::Named { name, .. } | JavaType::Unknown(name) => symbols
                        .fields_for_hierarchy(name)
                        .into_iter()
                        .map(|field| {
                            let ty = symbols.field_type_for_receiver(&field, ty);
                            (field.java_name, ty)
                        })
                        .collect::<Vec<_>>(),
                    _ => Vec::new(),
                };
                fields.extend(members.iter().filter_map(|member| match member {
                    Member::Field(field) => Some((field.name.clone(), field.ty.clone())),
                    _ => None,
                }));
                anonymous_env.enter_anonymous_field_scope(fields);
                for member in members {
                    match member {
                        Member::InstanceInitializer(init)=>{
                            let scoped=external_facts.for_initializer(initializer_owner.as_ref(),init);
                            if (init.original_initializer_context.is_some()||external_facts.initializer_permit.as_ref().is_some_and(|permit|permit.has_verified_program()))&&scoped.is_none(){
                                diagnostics.error("original_initializer_type_scope_pending","anonymous initializer TYPE roles lack their exact current owner scope");
                                continue;
                            }
                            let external=scoped.as_ref().unwrap_or(external_facts);
                            let mut body_env=anonymous_env.clone();
                            if let Some(scope)=&external.initializer_scope{scope.install_aliases(&mut body_env);}
                            let member=init.analysis_frame().name.clone();
                            resolve_block_calls(init.body_mut(),current_type,symbols,methods,&[],&mut body_env,diagnostics,facts,external,Some(&member),None);
                        }
                        Member::Field(field) => {
                            if let Some(initializer) = &mut field.initializer {
                                resolve_expr_calls_with_target(
                                    initializer,
                                    current_type,
                                    symbols,
                                    methods,
                                    &mut anonymous_env,
                                    diagnostics,
                                    facts,
                                    external_facts,
                                    Some(&field.name),
                                    Some(&field.ty),
                                );
                                resolve_lambda_with_expected_type(
                                    initializer,
                                    &field.ty,
                                    current_type,
                                    symbols,
                                    methods,
                                    &anonymous_env,
                                    diagnostics,
                                    facts,
                                    external_facts,
                                    Some(&field.name),
                                );
                            }
                        }
                        Member::Method(method) => {
                            if let Some(body) = &mut method.body {
                                let mut body_env = anonymous_env.clone();
                                insert_resolver_parameter_types(&mut body_env, &method.params);
                                resolve_block_calls(
                                    body,
                                    current_type,
                                    symbols,
                                    methods,
                                    &[],
                                    &mut body_env,
                                    diagnostics,
                                    facts,
                                    external_facts,
                                    Some(&method.name),
                                    Some(&method.return_type),
                                );
                            }
                        }
                        Member::Constructor(ctor) => {
                            if let Some(body) = &mut ctor.body {
                                let mut body_env = anonymous_env.clone();
                                insert_resolver_parameter_types(&mut body_env, &ctor.params);
                                resolve_block_calls(
                                    body,
                                    current_type,
                                    symbols,
                                    methods,
                                    &[],
                                    &mut body_env,
                                    diagnostics,
                                    facts,
                                    external_facts,
                                    Some(&ctor.name),
                                    None,
                                );
                            }
                        }
                        Member::Type(ty) => {
                            // A local type declared inside a body: only its own
                            // members are in play, so its counts stand alone.
                            let mut local_counts = ProgramMethodCounts::new();
                            collect_program_method_counts(ty, &mut local_counts);
                            assign_type_rust_names(ty, diagnostics, &local_counts);
                        }
                        _ => {}
                    }
                }
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            // Dimensions and initializer elements execute in the enclosing
            // lexical scope. Preserve the same selected overload/declaration
            // metadata as ordinary calls before later phases plan their ABI.
            for value in dimensions
                .iter_mut()
                .chain(initializer.iter_mut().flatten())
            {
                resolve_expr_calls(
                    value,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
        }
        Expr::ArrayInitializer(values) => {
            for value in values {
                resolve_expr_calls(
                    value,
                    current_type,
                    symbols,
                    methods,
                    env,
                    diagnostics,
                    facts,
                    external_facts,
                    enclosing_member,
                );
            }
        }
        Expr::Cast { expr, .. } => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        Expr::InstanceOf { expr, .. } => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        Expr::Lambda { .. } => {}
        _ => {}
    }
}

fn should_defer_stream_lambda_arg_resolution(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
) -> bool {
    if !is_stream_lambda_arg_name(name) || args.len() != 1 {
        return false;
    }
    matches!(
        receiver_type,
        Some(JavaType::Named {
            name: receiver_name,
            ..
        }) if receiver_name == "Stream"
    ) && matches!(args.first(), Some(Expr::Lambda { .. }))
}

#[allow(clippy::too_many_arguments)]
fn resolve_stream_map_lambda_arg(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &mut [Expr],
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    if !is_stream_lambda_arg_name(name) || args.len() != 1 {
        return;
    }
    let Some(JavaType::Named {
        name: receiver_name,
        args: receiver_args,
    }) = receiver_type
    else {
        return;
    };
    if receiver_name != "Stream" {
        return;
    }
    let Some(stream_element) = receiver_args.first() else {
        return;
    };
    resolve_lambda_with_single_param_type(
        &mut args[0],
        stream_element,
        current_type,
        symbols,
        methods,
        env,
        diagnostics,
        facts,
        external_facts,
        enclosing_member,
    );
}

fn is_stream_lambda_mapper_name(name: &str) -> bool {
    matches!(name, "map" | "mapToInt" | "mapToLong" | "mapToDouble")
}

fn is_stream_lambda_arg_name(name: &str) -> bool {
    is_stream_lambda_mapper_name(name) || name == "flatMap"
}

#[allow(clippy::too_many_arguments)]
fn resolve_target_typed_lambda_args(
    args: &mut [Expr],
    params: &[Param],
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    for (arg, param) in args.iter_mut().zip(params) {
        resolve_lambda_with_expected_type(
            arg,
            &param.ty,
            current_type,
            symbols,
            methods,
            env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_lambda_with_single_param_type(
    expr: &mut Expr,
    expected_param_ty: &JavaType,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    let Expr::Lambda { params, body, ..} = expr else {
        return;
    };

    let mut lambda_env = env.clone();
    if let Some(lambda_param) = params.first() {
        let param_ty = lambda_param
            .ty
            .clone()
            .unwrap_or_else(|| expected_param_ty.clone());
        lambda_env.insert_local(lambda_param.name.clone(), param_ty);
    }

    match body {
        LambdaBody::Expr(expr) => resolve_expr_calls(
            expr,
            current_type,
            symbols,
            methods,
            &lambda_env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
        ),
        LambdaBody::Block(block) => resolve_block_calls(
            block,
            current_type,
            symbols,
            methods,
            &[],
            &mut lambda_env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
            None,
        ),
    }
}

/// Supply the result-context equation for a source poly invocation whose
/// method binder has no argument witness (notably identity(null)). Keep
/// argument-inferred and explicit witnesses authoritative, and recheck bounds.
fn target_uninferred_source_method_call(
    expr: &mut Expr,
    expected: &JavaType,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &FactSet,
) {
    // A void-compatible statement expression discards the invocation result;
    // it supplies no Java assignment constraint for the method's binders.
    // Its arguments and the enclosing SAM compatibility/throws are resolved
    // independently, including nested poly expressions.
    if *expected == JavaType::Void { return; }
    let Expr::Call {
        resolved: Some(call),
        args,
        ..
    } = expr
    else {
        return;
    };
    let Some(method) = symbols
        .methods_by_type
        .get(&call.declaring_type)
        .and_then(|methods| {
            methods
                .iter()
                .find(|method| method.rust_name == call.rust_name)
        })
    else {
        return;
    };
    if method.method_type_params.is_empty() || call.arg_coercions.len() != args.len() {
        return;
    }
    let Some(old)=call.invocation.as_deref()else{return;};
    let updated=invocation::refresh_call_result_target(old,&method.return_type,expected,&call.type_args,(args,current_type),env,symbols,external_facts);
    match updated {
        Ok(updated)=>{
            call.return_type=inference_capture::public_result_type(&updated,&method.return_type);
            call.arg_target_types=updated.instantiated_params.iter().map(|p|p.ty.clone()).collect();
            call.arg_coercions=updated.argument_coercions.clone();call.invocation=Some(Box::new(updated));
        },
        Err(message)=>{if let Some(receipt)=&mut call.invocation{receipt.validation_error=Some(message);}},
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_lambda_with_expected_type(
    expr: &mut Expr,
    expected_ty: &JavaType,
    current_type: &str,
    symbols: &ProgramSymbols,
    methods: &[MethodSymbol],
    env: &TypeEnv,
    diagnostics: &mut DiagnosticBag,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    if let Expr::Ternary { then_expr, else_expr, .. } = expr {
        // Conditional result expressions are poly expressions; target their
        // arms without changing the condition's own invocation context.
        resolve_lambda_with_expected_type(then_expr, expected_ty, current_type, symbols,
            methods, env, diagnostics, facts, external_facts, enclosing_member);
        resolve_lambda_with_expected_type(else_expr, expected_ty, current_type, symbols,
            methods, env, diagnostics, facts, external_facts, enclosing_member);
        return;
    }
    target_uninferred_source_method_call(expr, expected_ty, current_type, symbols, env, external_facts);
    if let Expr::Call { receiver: Some(receiver), name, args, type_args, resolved  , .. } = expr
        && let Some(call) = native_optional_empty_call(
            receiver, name, args, type_args, Some(expected_ty), current_type, symbols, env,
        )
    { *resolved = Some(call); return; }
    if let Expr::Call { receiver: Some(receiver), name, args, type_args, resolved  , .. } = expr
        && let Some(call) = native_stream_generate_call(
            receiver, name, args, type_args, Some(expected_ty), current_type, symbols, env, external_facts,
        )
    {
        resolve_lambda_with_expected_type(
            &mut args[0], &call.arg_target_types[0], current_type, symbols, methods,
            env, diagnostics, facts, external_facts, enclosing_member,
        );
        *resolved = Some(call);
        return;
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        type_args,
        ..
    } = expr
    {
        if crate::stdlib::NativeFunctionalComposition::for_call(name, args.len()).is_none() {
            return;
        }
        // Native generic defaults have a method type variable independent of
        // the receiver's type variables. The target result supplies that
        // variable when the argument is an otherwise untyped lambda.
        let receiver_ty = infer_resolver_expr_type_with_facts(
            receiver,
            current_type,
            symbols,
            env,
            external_facts,
        );
        let source_owned = matches!(&receiver_ty, JavaType::Named { name, .. }
            if symbols.source_type_kind(name).is_some());
        if !source_owned
            && let Some(contract) = crate::stdlib::NativeGenericCompositionContract::for_call(
                &receiver_ty,
                name,
                args.len(),
            )
            && let Some(argument_ty) = if type_args.len() == 1 {
                Some(contract.instantiate(&type_args[0]).0)
            } else {
                contract.argument_type_for_result(expected_ty)
            }
        {
            resolve_lambda_with_expected_type(
                &mut args[0],
                &argument_ty,
                current_type,
                symbols,
                methods,
                env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        return;
    }
    let Expr::Lambda { params, body, ..} = expr else {
        return;
    };
    let (expected_params, expected_return) = if let Some(functional_method) =
        symbols.source_functional_interface_method(expected_ty)
    {
        let substitutions = functional_interface_type_substitutions(expected_ty, symbols);
        (
            functional_method
                .params
                .iter()
                .map(|param| substitute_method_type_variables(&param.ty, &substitutions))
                .collect::<Vec<_>>(),
            substitute_method_type_variables(&functional_method.return_type, &substitutions),
        )
    } else {
        let JavaType::Named { name, args } = expected_ty else {
            return;
        };
        // A source declaration, including a non-SAM lookalike, always owns its
        // contract. Native SAM signatures reuse the same canonical model as
        // lowering rather than leaving their lambda bodies unresolved.
        if symbols.source_type_kind(name).is_some() {
            return;
        }
        let Some(sam) = crate::effective_facts::EffectiveFacts::new(external_facts)
            .native_functional_carrier(expected_ty)
        else {
            return;
        };
        let (Some(inputs), Some(result)) = (sam.input_types(args), sam.return_type(args)) else {
            return;
        };
        (inputs, result)
    };

    let mut lambda_env = env.clone();
    for (lambda_param, method_param_ty) in params.iter_mut().zip(expected_params) {
        let param_ty = lambda_param.ty.get_or_insert(method_param_ty).clone();
        lambda_env.insert_local(lambda_param.name.clone(), param_ty);
    }

    match body {
        LambdaBody::Expr(expr) => {
            resolve_expr_calls_with_target(
                expr,
                current_type,
                symbols,
                methods,
                &lambda_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
                (expected_return!=JavaType::Void).then_some(&expected_return),
            );
            if expected_return!=JavaType::Void {
                apply_target_type_to_constructor_expr(expr, &expected_return, symbols, external_facts);
            }
            // An expression-bodied callback may itself return a lambda. It
            // needs the returned interface's contract, not the outer inputs.
            resolve_lambda_with_expected_type(
                expr,
                &expected_return,
                current_type,
                symbols,
                methods,
                &lambda_env,
                diagnostics,
                facts,
                external_facts,
                enclosing_member,
            );
        }
        LambdaBody::Block(block) => resolve_block_calls(
            block,
            current_type,
            symbols,
            methods,
            &[],
            &mut lambda_env,
            diagnostics,
            facts,
            external_facts,
            enclosing_member,
            Some(&expected_return),
        ),
    }
}

fn record_unresolved_field_access(
    expr: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &mut FactSet,
    external_facts: &ResolverExternalFacts<'_>,
    enclosing_member: Option<&str>,
) {
    let Expr::FieldAccess(receiver, field, _) = expr else {
        return;
    };
    if infer_resolver_member_access_type_with_facts(
        receiver,
        field,
        current_type,
        symbols,
        env,
        external_facts,
    )
    .is_some()
    {
        return;
    }
    if matches!(receiver.as_ref(), Expr::This) && env.field_type(field).is_some() {
        return;
    }
    if qualified_this_type_name(receiver, field, symbols).is_some() {
        return;
    }
    if let Some(receiver_type_name) = field_receiver_type_name(receiver, current_type, symbols, env)
        && symbols
            .field_for_from(&receiver_type_name, field, current_type)
            .is_some_and(|symbol| field_access_is_allowed(receiver, symbol, symbols, env))
    {
        return;
    }
    if let Some(receiver_type_name) = field_receiver_type_name(receiver, current_type, symbols, env)
        && symbols
            .external_super_field_type_for(&receiver_type_name, field)
            .is_some()
    {
        return;
    }
    if type_qualified_static_field(receiver, field, current_type, symbols, env).is_some() {
        return;
    }
    if is_package_qualified_type_fragment(expr, env) {
        return;
    }
    facts.unresolved_target_facts.push(UnresolvedTargetFact {
        enclosing_type: current_type.to_string(),
        enclosing_member: enclosing_member.map(str::to_string),
        kind: UnresolvedTargetKind::FieldAccess,
        target_name: field.clone(),
        receiver_type: Some(unresolved_receiver_type(
            receiver,
            current_type,
            symbols,
            env,
            external_facts,
        )),
        arg_types: Vec::new(),
        is_anonymous_class: false,
        provenance: FactProvenance::ParsedSource,
    });
}

fn is_package_qualified_type_fragment(expr: &Expr, env: &TypeEnv) -> bool {
    let Some(segments) = field_access_segments(expr) else {
        return false;
    };
    let [root, rest @ ..] = segments.as_slice() else {
        return false;
    };
    if rest.is_empty() || env.local_type(root).is_some() || env.field_type(root).is_some() {
        return false;
    }
    let Some(last) = segments.last() else {
        return false;
    };
    let prefix = &segments[..segments.len() - 1];
    if segments.iter().all(|segment| is_package_segment(segment)) {
        return true;
    }
    segments.len() >= 3
        && prefix.iter().all(|segment| is_package_segment(segment))
        && starts_like_type_name(last)
}

fn field_access_segments(expr: &Expr) -> Option<Vec<String>> {
    match expr {
        Expr::Var(name, _) => Some(vec![name.clone()]),
        Expr::FieldAccess(receiver, field, _) => {
            let mut segments = field_access_segments(receiver)?;
            segments.push(field.clone());
            Some(segments)
        }
        _ => None,
    }
}

fn is_package_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

fn starts_like_type_name(segment: &str) -> bool {
    segment
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
}

fn field_receiver_type_name(
    receiver: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<String> {
    match receiver {
        Expr::This | Expr::Super => Some(current_type.to_string()),
        Expr::FieldAccess(inner_receiver, field_name, _)
            if qualified_this_type_name(inner_receiver, field_name, symbols).is_some() =>
        {
            qualified_this_type_name(inner_receiver, field_name, symbols)
        }
        Expr::Var(name, _) => env.local_type(name).map(java_type_simple_name).or_else(|| {
            env.field_type(name)
                .map(java_type_simple_name)
                .or_else(|| Some(name.clone()))
        }),
        Expr::FieldAccess(inner_receiver, field_name, _) => {
            if let Some(field) =
                type_qualified_static_field(inner_receiver, field_name, current_type, symbols, env)
            {
                return Some(java_type_simple_name(&field.ty));
            }
            let owner_type = field_receiver_type_name(inner_receiver, current_type, symbols, env)?;
            symbols
                .field_for_from(&owner_type, field_name, current_type)
                .map(|field| java_type_simple_name(&field.ty))
                .or_else(|| {
                    Some(java_type_simple_name(&infer_resolver_expr_type(
                        receiver,
                        current_type,
                        symbols,
                        env,
                    )))
                })
        }
        other => Some(java_type_simple_name(&infer_resolver_expr_type(
            other,
            current_type,
            symbols,
            env,
        ))),
    }
}

fn qualified_this_type_name(
    receiver: &Expr,
    field_name: &str,
    symbols: &ProgramSymbols,
) -> Option<String> {
    if field_name != "this" {
        return None;
    }
    let Expr::Var(name, _) = receiver else {
        return None;
    };
    let source_name = symbols.source_type_name(name);
    if source_name == name && !symbols.fields_by_type.contains_key(source_name) {
        None
    } else {
        Some(source_name.to_string())
    }
}

fn field_access_is_allowed(
    receiver: &Expr,
    symbol: &FieldSymbol,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> bool {
    match receiver {
        Expr::Var(name, _)
            if env.local_type(name).is_none()
                && env.field_type(name).is_none()
                && symbols.source_type_name(name) == symbol.declaring_type =>
        {
            symbol.is_static
        }
        _ => true,
    }
}

fn type_qualified_static_field<'a>(
    receiver: &Expr,
    field_name: &str,
    current_type: &str,
    symbols: &'a ProgramSymbols,
    env: &TypeEnv,
) -> Option<&'a FieldSymbol> {
    let Expr::Var(name, _) = receiver else {
        return None;
    };
    if env.local_type(name).is_some() || env.field_type_exact(name).is_some()
        || env.type_param_bound(name).is_some() || env.scoped_type_prefix_bindings().is_some_and(|scope|scope.is_value_prefix(name))
    {
        return None;
    }
    let source_name=symbols.source_type_name_in_body(name,current_type,env)?;
    symbols.static_field_for_from(&source_name, field_name, current_type)
}

fn java_type_simple_name(java_ty: &JavaType) -> String {
    match java_ty {
        JavaType::Nullable(inner) => java_type_simple_name(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.clone(),
        JavaType::String => "String".to_string(),
        JavaType::Array(_) => "Array".to_string(),
        JavaType::Primitive(primitive) => format!("{primitive:?}"),
        JavaType::Void => "void".to_string(),
        JavaType::Wildcard(_) => "wildcard".to_string(),
        JavaType::Intersection(bounds) => bounds
            .first()
            .map(java_type_simple_name)
            .unwrap_or_else(|| "Object".to_string()),
    }
}

fn nested_simple_type_name(type_name: &str) -> &str {
    type_name.rsplit('.').next().unwrap_or(type_name)
}

fn unresolved_receiver_type(
    receiver: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> JavaType {
    match receiver {
        Expr::This | Expr::Super => JavaType::Named {
            name: current_type.to_string(),
            args: Vec::new(),
        },
        Expr::FieldAccess(inner_receiver, field_name, _)
            if qualified_this_type_name(inner_receiver, field_name, symbols).is_some() =>
        {
            JavaType::Named {
                name: qualified_this_type_name(inner_receiver, field_name, symbols).unwrap(),
                args: Vec::new(),
            }
        }
        other => {
            infer_resolver_expr_type_with_facts(other, current_type, symbols, env, external_facts)
        }
    }
}

fn functional_interface_type_substitutions(
    expected_ty: &JavaType,
    symbols: &ProgramSymbols,
) -> HashMap<String, JavaType> {
    let JavaType::Named { name, args } = expected_ty else {
        return HashMap::new();
    };
    symbols
        .type_params_for(name)
        .unwrap_or(&[])
        .iter()
        .zip(args)
        .map(|(param, arg)| (param.clone(), arg.clone()))
        .collect()
}

/// Share the resolver's field/hierarchy/generic lookup with semantic consumers
/// that already own the immutable source symbol table. A local TypeEnv alone
/// does not know the fields of arbitrary source-typed receivers.
pub(crate) fn infer_source_expr_type_with_facts(
    expr: &Expr,
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> JavaType {
    infer_resolver_expr_type_with_facts(
        expr,
        current_type,
        &source_symbols.symbols,
        env,
        &ResolverExternalFacts::new(facts),
    )
}

fn infer_resolver_expr_type(
    expr: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> JavaType {
    let facts = FactSet::default();
    let external_facts = ResolverExternalFacts::new(&facts);
    infer_resolver_expr_type_with_facts(expr, current_type, symbols, env, &external_facts)
}

#[cfg(test)]
std::thread_local! {
    static INFERENCE_CALL_COUNT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

fn infer_resolver_expr_type_with_facts(
    expr: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> JavaType {
    #[cfg(test)]
    INFERENCE_CALL_COUNT.with(|count| {
        if let Some(current) = count.get() {
            count.set(Some(current + 1));
        }
    });
    match expr {
        Expr::Call {
            resolved: Some(call),
            ..
        } => call.return_type.clone(),
        Expr::Call {
            receiver,
            name,
            args,
            resolved: None,
            type_args,
            ..
        } => {
            let receiver_type = receiver.as_deref().map(|receiver| {
                infer_resolver_expr_type_with_facts(
                    receiver,
                    current_type,
                    symbols,
                    env,
                    external_facts,
                )
            });
            let receiver_owner = receiver_type.as_ref().and_then(|ty| match ty {
                JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name.as_str()),
                _ => None,
            });
            if let Some(call) = receiver.as_deref().and_then(|receiver| {
                native_optional_empty_call(receiver, name, args, type_args, None, current_type, symbols, env)
            }) { return call.return_type; }
            if let Some(call) = receiver.as_deref().and_then(|receiver| {
                native_stream_generate_call(receiver, name, args, type_args, None,
                    current_type, symbols, env, external_facts)
            }) { return call.return_type; }
            if type_args.len() == 1
                && receiver_owner.is_some_and(|owner| symbols.source_type_kind(owner).is_none())
                && let Some(contract) = receiver_type.as_ref().and_then(|receiver| {
                    crate::stdlib::NativeGenericCompositionContract::for_call(
                        receiver,
                        name,
                        args.len(),
                    )
                })
            {
                return contract.instantiate(&type_args[0]).1;
            }
            if let Some(owner) = receiver_owner
                && symbols.source_type_kind(owner).is_none()
                && let Some(target) = crate::call_plan::plan_native_java_static_owner_call(
                    owner,
                    name,
                    Some(args),
                    env,
                )
            {
                if let Some(index) = target.checked_identity_argument_index()
                    && let Some(value) = args.get(index)
                {
                    // Java-level type inference preserves the entire declared
                    // type. Carrier nullability is projected later by shape
                    // inference; a real Optional<T> must not become T here.
                    return infer_resolver_expr_type_with_facts(
                        value,
                        current_type,
                        symbols,
                        env,
                        external_facts,
                    );
                }
                if let Some(result) = crate::call_plan::native_java_call_lowered_type(&target) {
                    return result.into_slot_shape().java_ty;
                }
            }
            if name == "nonNull"
                && !args.is_empty()
                && (receiver.is_none()
                    || receiver_owner.is_some_and(|owner| {
                        symbols.source_type_kind(owner).is_none()
                            && crate::javalibs::imported_static_method_returns_first_arg(
                                owner,
                                name,
                                args.len(),
                            )
                    }))
            {
                return infer_resolver_expr_type_with_facts(
                    &args[0],
                    current_type,
                    symbols,
                    env,
                    external_facts,
                );
            }
            if let Some(java_ty) = infer_stream_map_return_type(
                receiver_type.as_ref(),
                name,
                args,
                current_type,
                symbols,
                env,
                external_facts,
            ) {
                return java_ty;
            }
            if let Some(java_ty) = infer_stream_method_reference_map_return_type(
                receiver_type.as_ref(),
                name,
                args,
                current_type,
                symbols,
                env,
                external_facts,
            ) {
                return java_ty;
            }
            if let Some(java_ty) = infer_stream_lambda_flat_map_return_type(
                receiver_type.as_ref(),
                name,
                args,
                current_type,
                symbols,
                env,
                external_facts,
            ) {
                return java_ty;
            }
            if let Some(java_ty) = infer_stream_method_reference_flat_map_return_type(
                receiver_type.as_ref(),
                name,
                args,
            ) {
                return java_ty;
            }
            if let Some(java_ty) =
                infer_stream_to_array_generator_return_type(receiver_type.as_ref(), name, args)
            {
                return java_ty;
            }
            let arg_types = args
                .iter()
                .map(|arg| {
                    infer_resolver_expr_type_with_facts(
                        arg,
                        current_type,
                        symbols,
                        env,
                        external_facts,
                    )
                })
                .collect::<Vec<_>>();
            if receiver.is_none()
                && let Some(enum_call) =
                    source_enum_synthetic_call(current_type, name, arg_types.len(), symbols)
            {
                return enum_call.return_type;
            }
            if let Some(enum_call) = receiver_type.as_ref().and_then(|receiver| {
                external_enum_synthetic_call_for_type(receiver, name, arg_types.len())
            }) {
                return enum_call.return_type;
            }
            if receiver.is_none()
                || receiver
                    .as_deref()
                    .is_some_and(|expr| matches!(expr, Expr::This))
            {
                let methods = if receiver.is_none() {
                    symbols.methods_for_unqualified_call(current_type)
                } else {
                    symbols.methods_for_hierarchy(current_type)
                };
                let interface_this = receiver.as_deref().filter(|value|matches!(value,Expr::This))
                    .filter(|_|symbols.source_type_kind(current_type)==Some(TypeKind::Interface))
                    .map(|_|JavaType::Named{name:current_type.to_string(),args:Vec::new()});
                if let Ok(Some(selection)) = resolve_same_class_call(
                    name,
                    &arg_types,
                    &methods,
                    symbols,
                    external_facts,
                    interface_this.as_ref(),
                    env,
                ) {
                    return selection.call.return_type;
                }
            }
            if let Some((receiver_ty, receiver_actual_ty)) = receiver
                .as_deref()
                .zip(receiver_type.clone())
                .and_then(|(receiver, actual)| {
                    // This immutable query already knows the receiver;
                    // preserve its facts instead of traversing it again.
                    source_receiver_type_for_method_from_known_actual(
                        receiver,
                        name,
                        arg_types.len(),
                        current_type,
                        actual,
                        symbols,
                        env,
                    )
                })
            {
                let receiver_methods = symbols.methods_for_hierarchy(&receiver_ty);
                if let Ok(Some(selection)) = resolve_same_class_call(
                    name,
                    &arg_types,
                    &receiver_methods,
                    symbols,
                    external_facts,
                    Some(&receiver_actual_ty),
                    env,
                ) {
                    return selection.call.return_type;
                }
            }
            // Null has no exact external fact key. A current native coder
            // descriptor can still prove its logical result for SOURCE overloads.
            if let Some(java_ty) = receiver_type.as_ref().and_then(|receiver| {
                if matches!(crate::types::without_nullable(receiver), JavaType::Named { name, .. }
                    if symbols.source_type_kind(name).is_some()) {
                    return None;
                }
                crate::native_charset_coder_provider::null_argument_return_type(
                    receiver, name, &arg_types, env, external_facts.facts,
                )
            }) {
                return java_ty;
            }
            // A native Spliterator invocation still needs its logical result
            // during SOURCE overload resolution (for example check(cursor
            // .tryAdvance(action))). This selects the finite native model;
            // it does not grant a physical carrier or lowering permission.
            if let Some(java_ty) = receiver_type.as_ref().and_then(|receiver| {
                crate::native_spliterator_call::selected_default_return_type(
                    expr, receiver, env, external_facts.facts,
                )
            }) {
                return java_ty;
            }
            if let Some(java_ty) = known_resolver_external_method_return_type_for_call(
                receiver_type.as_ref(),
                name,
                &arg_types,
                symbols,
            ) {
                return java_ty;
            }
            if let Some(java_ty) = external_fact_method_return_type_for_call(
                receiver_type.as_ref(),
                name,
                &arg_types,
                external_facts,
                symbols,
            ) {
                return java_ty;
            }
            crate::stdlib::known_external_method_return_type_for_call(
                receiver_type.as_ref(),
                name,
                &arg_types,
            )
            .unwrap_or_else(|| JavaType::Unknown(name.clone()))
        }
        Expr::Unary { op, expr: inner } => {
            // Keep nested fields/calls on the same source-aware resolver.
            // TypeEnv alone does not contain arbitrary receiver fields.
            let operand = infer_resolver_expr_type_with_facts(
                inner, current_type, symbols, env, external_facts,
            );
            let proven_unboxed = match &operand {
                JavaType::Named { name, args } if args.is_empty()
                    && !env.is_type_parameter_name(name) =>
                    native_boxed_primitive_type(name, symbols, external_facts),
                _ => None,
            };
            crate::types::unary_result_type(*op, &operand, proven_unboxed)
                .unwrap_or_else(|| crate::types::unknown_unary_operand(operand))
        }
        // Compound assignment produces the converted LHS type. Keep this
        // source-aware: TypeEnv alone does not contain arbitrary source
        // receiver fields, including fields reached through resolved calls.
        Expr::Binary { op: crate::java_ir::BinaryOp::CompoundAssign(_), left, .. } =>
            infer_resolver_expr_type_with_facts(left, current_type, symbols, env, external_facts),
        Expr::This | Expr::Super => JavaType::Named {
            name: current_type.to_string(),
            args: Vec::new(),
        },
        Expr::FieldAccess(receiver, field, _) => {
            if let Some(java_ty) = infer_resolver_member_access_type_with_facts(
                receiver,
                field,
                current_type,
                symbols,
                env,
                external_facts,
            ) {
                return java_ty;
            }
            if let Some(type_name) = qualified_this_type_name(receiver, field, symbols) {
                return JavaType::Named {
                    name: type_name,
                    args: Vec::new(),
                };
            }
            if let Some(symbol) =
                type_qualified_static_field(receiver, field, current_type, symbols, env)
            {
                return symbol.ty.clone();
            }
            if let Some(receiver_type_name) =
                field_receiver_type_name(receiver, current_type, symbols, env)
                && let Some(symbol) =
                    symbols.field_for_from(&receiver_type_name, field, current_type)
                && field_access_is_allowed(receiver, symbol, symbols, env)
            {
                let actual = infer_resolver_expr_type_with_facts(
                    receiver,
                    current_type,
                    symbols,
                    env,
                    external_facts,
                );
                return symbols.field_type_for_receiver(symbol, &actual);
            }
            if let Some(receiver_type_name) =
                field_receiver_type_name(receiver, current_type, symbols, env)
                && let Some(java_ty) =
                    symbols.external_super_field_type_for(&receiver_type_name, field)
            {
                return java_ty;
            }
            infer_expr_type(expr, env)
        }
        Expr::ArrayAccess(array, _) => crate::types::sequence_element_type(
            &infer_resolver_expr_type_with_facts(array, current_type, symbols, env, external_facts),
        )
        .unwrap_or_else(|| infer_expr_type(expr, env)),
        Expr::Ternary { then_expr, else_expr, .. } => {
            let yes=infer_resolver_expr_type_with_facts(then_expr,current_type,symbols,env,external_facts);
            let no=infer_resolver_expr_type_with_facts(else_expr,current_type,symbols,env,external_facts);
            crate::primitive_conditional_type::result_type(then_expr,&yes,else_expr,&no)
                .unwrap_or_else(||resolver_common_type(&yes,&no,symbols,external_facts))
        },
        Expr::New {
            resolved: Some(resolved),
            ..
        } => resolved.constructed_type.clone(),
        Expr::New { ty, .. } | Expr::Cast { ty, .. } => ty.clone(),
        Expr::ClassLiteral(ty, _) => crate::types::class_literal_type(ty),
        other => infer_expr_type(other, env),
    }
}

fn source_enum_synthetic_call(
    current_type: &str,
    name: &str,
    arg_count: usize,
    symbols: &ProgramSymbols,
) -> Option<ResolvedCall> {
    if !symbols.is_source_enum_type(current_type) {
        return None;
    }
    let return_type = match (name, arg_count) {
        ("values", 0) => JavaType::Array(Box::new(JavaType::Named {
            name: current_type.to_string(),
            args: Vec::new(),
        })),
        _ => return None,
    };
    Some(ResolvedCall {
        invocation: None,
        type_args: Vec::new(),
        declaring_type: current_type.to_string(),
        rust_name: crate::parser::to_snake_case(name),
        kind: CallKind::Static,
        return_type,
        arg_target_types: Vec::new(),
        arg_coercions: Vec::new(),
    })
}

fn external_enum_synthetic_call(
    receiver: &Expr,
    name: &str,
    arg_count: usize,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> Option<ResolvedCall> {
    if !matches!((name, arg_count), ("values", 0) | ("valueOf", 1)) {
        return None;
    }
    let receiver_ty =
        infer_resolver_expr_type_with_facts(receiver, current_type, symbols, env, external_facts);
    external_enum_synthetic_call_for_type(&receiver_ty, name, arg_count)
}

fn external_enum_synthetic_call_for_type(
    receiver_ty: &JavaType,
    name: &str,
    arg_count: usize,
) -> Option<ResolvedCall> {
    let (JavaType::Named {
        name: receiver_name,
        ..
    }
    | JavaType::Unknown(receiver_name)) = receiver_ty
    else {
        return None;
    };
    let return_type = crate::stdlib::known_external_enum_synthetic_call_return_type(
        &receiver_name,
        name,
        arg_count,
    )?;
    Some(ResolvedCall {
        invocation: None,
        type_args: Vec::new(),
        declaring_type: crate::stdlib::canonical_external_receiver_type_key(&receiver_name),
        rust_name: crate::parser::to_snake_case(name),
        kind: CallKind::Static,
        return_type,
        arg_target_types: if name == "valueOf" && arg_count == 1 {
            vec![JavaType::String]
        } else {
            Vec::new()
        },
        arg_coercions: Vec::new(),
    })
}

/// A direct source diamond argument needs the selected declaration's formal
/// before its own constructor can be resolved. The original observation
/// supplies declaration identity. The receiver supplies the type arguments.
fn original_source_diamond_call_targets<'a>(
    origin: &crate::original_java_authority::CallExprOrigin,
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    explicit_type_args: &[JavaType],
    lexical_owner: &str,
    symbols: &'a ProgramSymbols,
    env: &TypeEnv,
) -> Option<(&'a MethodSymbol, Vec<Option<JavaType>>)> {
    use crate::original_java_authority::{InvocationMode, OriginalExecutableContext, ReceiverRole};

    if matches!(receiver, Expr::This | Expr::Super)
        || !explicit_type_args.is_empty()
        || !args.iter().any(|arg| matches!(arg, Expr::New {
            infer_type_arguments: true, qualifier: None, body: None, ..
        }))
    {
        return None;
    }
    let site = origin.original_site()?;
    let catalogue = symbols.original_method_selection_replay.as_ref()?.method_selections()?;
    let original = catalogue.selection_for_call_snapshot(site).ok()??;
    let lexical = symbols.current_unique_original_owner(lexical_owner)?;
    if original.java_name() != name
        || original.invocation_mode() != InvocationMode::Virtual
        || original.receiver_role() != ReceiverRole::Expression
        || original.declared_varargs()
        || !matches!(original.context(), OriginalExecutableContext::NamedCallable(declaration)
            if declaration.is_direct_method_of(lexical) || declaration.is_direct_constructor_of(lexical))
    {
        return None;
    }

    let (receiver_owner, receiver_actual) =
        source_receiver_type_for_method(receiver, name, args.len(), lexical_owner, symbols, env)?;
    let receiver_id = symbols.current_unique_original_owner(&receiver_owner)?;
    let declaration = original.target_source_declaration()?;
    if original.target_source_owner()? != receiver_id || !declaration.is_direct_method_of(receiver_id) {
        return None;
    }
    let JavaType::Named { args: receiver_args, .. } = &receiver_actual else { return None; };
    let mut exact = symbols.methods_by_type.get(&receiver_owner)?.iter().filter(|method| {
        method.original_declaration.as_ref() == Some(declaration)
            && !method.inherited_contract && !method.is_static && method.java_name == name
            && method.method_type_params.is_empty()
            && method.params.len() == args.len()
            && method.owner_type_params.len() == receiver_args.len()
    });
    let method = exact.next()?;
    if exact.next().is_some() || receiver_args.iter().any(|arg| matches!(arg, JavaType::Wildcard(_))) {
        return None;
    }
    let substitutions = receiver_type_substitutions(method, Some(&receiver_actual), symbols);
    let targets = args.iter().zip(&method.params).map(|(arg, formal)| {
        let Expr::New { ty: JavaType::Named { name, .. }, infer_type_arguments: true, qualifier: None, body: None, .. } = arg
        else { return None; };
        let expected = substitute_method_type_variables(&formal.ty, &substitutions);
        let JavaType::Named { name: expected_name, args: expected_args } =
            crate::types::without_nullable(&expected)
        else { return None; };
        let constructed_owner = symbols.source_type_name_in_body(name, lexical_owner, env)?;
        let expected_owner = symbols.current_original_type_owner(expected_name)?;
        (constructed_owner == expected_owner && !expected_args.is_empty()).then_some(expected)
    }).collect::<Vec<_>>();
    targets.iter().any(Option::is_some).then_some((method, targets))
}

fn source_receiver_type(
    receiver: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<(String, JavaType)> {
    let actual = infer_resolver_expr_type(receiver, current_type, symbols, env);
    source_receiver_type_from_known_actual(receiver, current_type, actual, symbols, env)
}

fn source_receiver_type_from_known_actual(
    receiver: &Expr,
    current_type: &str,
    receiver_actual_ty: JavaType,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<(String, JavaType)> {
    if matches!(receiver, Expr::Super) {
        let current_source = symbols.source_type_name(current_type);
        let super_ty = symbols.extends_type_by_type.get(current_source)?.clone();
        let super_name = symbols
            .source_type_name(&java_type_simple_name(&super_ty))
            .to_string();
        return symbols
            .methods_by_type
            .contains_key(&super_name)
            .then_some((super_name, super_ty));
    }
    if let JavaType::Named { name, args } = &receiver_actual_ty
        && args.is_empty()
        && let Some(bound) = env
            .type_param_bound(name)
            .cloned()
            .or_else(|| symbols.type_param_bound_for(current_type, name))
        && let Some(bound_name) = primary_named_intersection_bound(&bound)
    {
        return Some((symbols.source_type_name(bound_name).to_string(), bound));
    }
    source_receiver_type_from_actual(receiver_actual_ty, symbols)
}

fn source_receiver_type_for_method(
    receiver: &Expr,
    method_name: &str,
    arg_count: usize,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<(String, JavaType)> {
    let actual = infer_resolver_expr_type(receiver, current_type, symbols, env);
    source_receiver_type_for_method_from_known_actual(
        receiver,
        method_name,
        arg_count,
        current_type,
        actual,
        symbols,
        env,
    )
}

fn source_receiver_type_for_method_from_known_actual(
    receiver: &Expr,
    method_name: &str,
    arg_count: usize,
    current_type: &str,
    receiver_actual_ty: JavaType,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<(String, JavaType)> {
    let selection=scoped_source_receiver(receiver,current_type,symbols,env);
    if let ScopedSourceReceiver::Type(owner)=&selection {
        return Some((owner.clone(),JavaType::Named{name:owner.clone(),args:Vec::new()}));
    }
    if matches!(selection,ScopedSourceReceiver::Unproved) && env.scoped_type_prefix_bindings().is_some()
        && let Some(parts)=field_access_segments(receiver)
        && let Some((owner,_))=source_receiver_type_from_actual(receiver_actual_ty.clone(),symbols)
        && symbols.source_type_name(&parts.join("."))==owner
    {return None;}
    if !matches!(selection,ScopedSourceReceiver::Value)
        && is_package_qualified_type_fragment(receiver,env)
        && let Some(parts)=field_access_segments(receiver)
        && parts.last().is_some_and(|part|starts_like_type_name(part))
    {
        // A strong body namespace already declined this TYPE. Global alias
        // chains may inventory a local class, but cannot select it before or
        // outside its declaration. Actual VALUE receivers keep their type path.
        if env.scoped_type_prefix_bindings().is_some(){return None;}
        return source_receiver_type_from_actual(JavaType::Named{name:parts.join("."),args:vec![]},symbols)
            .filter(|(owner,_)|!symbols.is_body_local_type(owner));
    }
    let JavaType::Named { name, args } = &receiver_actual_ty else {
        return source_receiver_type_from_known_actual(
            receiver,
            current_type,
            receiver_actual_ty.clone(),
            symbols,
            env,
        );
    };
    if !args.is_empty() {
        return source_receiver_type_from_known_actual(
            receiver,
            current_type,
            receiver_actual_ty.clone(),
            symbols,
            env,
        );
    }
    let Some(bound) = env
        .type_param_bound(name)
        .cloned()
        .or_else(|| symbols.type_param_bound_for(current_type, name))
    else {
        return source_receiver_type_from_known_actual(
            receiver,
            current_type,
            receiver_actual_ty.clone(),
            symbols,
            env,
        );
    };
    let mut candidates = Vec::new();
    collect_intersection_bound_candidates(&bound, &mut candidates);
    candidates
        .into_iter()
        .filter_map(|candidate| {
            let bound_name = primary_named_intersection_bound(candidate)?;
            let owner = symbols.source_type_name(bound_name).to_string();
            (symbols
                .methods_for_hierarchy(&owner)
                .iter()
                .any(|method| {
                    !method.is_static
                        && method.java_name == method_name
                        && method.params.len() == arg_count
                }) || symbols.source_type_kind(&owner)==Some(TypeKind::Interface)
                    && crate::stdlib::is_known_object_inherited_method(method_name,arg_count))
                .then(|| (owner, candidate.clone()))
        })
        .next()
        .or_else(|| {
            source_receiver_type_from_known_actual(
                receiver,
                current_type,
                receiver_actual_ty.clone(),
                symbols,
                env,
            )
        })
}

fn collect_intersection_bound_candidates<'a>(bound: &'a JavaType, out: &mut Vec<&'a JavaType>) {
    match bound {
        JavaType::Intersection(bounds) => {
            for bound in bounds {
                collect_intersection_bound_candidates(bound, out);
            }
        }
        _ => out.push(bound),
    }
}

fn primary_named_intersection_bound(bound: &JavaType) -> Option<&str> {
    match bound {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        JavaType::Intersection(bounds) => bounds.first().and_then(primary_named_intersection_bound),
        _ => None,
    }
}

/// A TYPE qualifier is distinct from a Java VALUE receiver. Both may share
/// source spelling; only real Field producers participate in VALUE precedence.
enum ScopedSourceReceiver { Type(String), Value, Unproved }

fn scoped_source_receiver(receiver:&Expr,current_type:&str,symbols:&ProgramSymbols,env:&TypeEnv)->ScopedSourceReceiver{
    let Some(parts)=field_access_segments(receiver)else{return ScopedSourceReceiver::Value;};
    let Some(root)=parts.first()else{return ScopedSourceReceiver::Unproved;};
    if env.local_type(root).is_some() || env.field_type_exact(root).is_some()
        || env.is_type_parameter_name(root)
        || env.scoped_type_prefix_bindings().is_some_and(|scope|scope.is_value_prefix(root)){
        return ScopedSourceReceiver::Value;
    }
    for index in 1..parts.len(){
        let prefix=parts[..index].join(".");
        let Some(owner)=symbols.source_type_name_in_body(&prefix,current_type,env)else{continue;};
        let canonical=crate::parser::to_snake_case(&parts[index]);
        // Filter by producer role BEFORE selecting: a nested TYPE pseudo-field
        // must never mask a real VALUE declaration or stop TYPE descent.
        let mut pending=vec![owner];let mut visited=HashSet::new();
        while let Some(owner)=pending.pop(){
            let owner=symbols.source_type_name(&owner).to_string();if !visited.insert(owner.clone()){continue;}
            if symbols.fields_by_type.get(&owner).into_iter().flatten().any(|field|!field.is_type_selector
                && field_name_matches(field,&parts[index],&canonical)){return ScopedSourceReceiver::Value;}
            pending.extend(symbols.extends_by_type.get(&owner).cloned());
            pending.extend(symbols.implements_by_type.get(&owner).into_iter().flatten().cloned());
        }
    }
    let written=parts.join(".");
    let Some(owner)=symbols.source_type_name_in_body(&written,current_type,env)else{return ScopedSourceReceiver::Unproved;};
    if symbols.methods_by_type.contains_key(&owner){ScopedSourceReceiver::Type(owner)}else{ScopedSourceReceiver::Unproved}
}

fn source_static_type_receiver(receiver:&Expr,current_type:&str,symbols:&ProgramSymbols,env:&TypeEnv)->Option<String>{
    match scoped_source_receiver(receiver,current_type,symbols,env){ScopedSourceReceiver::Type(owner)=>Some(owner),_=>None}
}

fn source_receiver_type_from_actual(
    receiver_actual_ty: JavaType,
    symbols: &ProgramSymbols,
) -> Option<(String, JavaType)> {
    match &receiver_actual_ty {
        JavaType::Named { name, args } => {
            let source_name = symbols.source_type_name(name).to_string();
            if !args.is_empty() && !symbols.source_type_accepts_actual_type(&receiver_actual_ty) {
                return None;
            }
            symbols
                .methods_by_type
                .contains_key(&source_name)
                .then_some((source_name, receiver_actual_ty))
        }
        JavaType::Unknown(name) => {
            let source_name = symbols.source_type_name(name).to_string();
            symbols
                .methods_by_type
                .contains_key(&source_name)
                .then_some((source_name, receiver_actual_ty))
        }
        _ => None,
    }
}

fn infer_stream_map_return_type(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> Option<JavaType> {
    if !is_stream_lambda_mapper_name(name) || args.len() != 1 {
        return None;
    }
    let stream_element = match receiver_type {
        Some(JavaType::Named { name, args }) if name == "Stream" => args.first()?,
        _ => return None,
    };
    let Expr::Lambda { params, body, ..} = &args[0] else {
        return None;
    };

    let mut lambda_env = env.clone();
    if let Some(lambda_param) = params.first() {
        let param_ty = lambda_param
            .ty
            .clone()
            .unwrap_or_else(|| stream_element.clone());
        lambda_env.insert_local(lambda_param.name.clone(), param_ty);
    }

    let mapped = match body {
        LambdaBody::Expr(expr) => infer_resolver_expr_type_with_facts(
            expr,
            current_type,
            symbols,
            &lambda_env,
            external_facts,
        ),
        LambdaBody::Block(_) => JavaType::Unknown("lambda".to_string()),
    };

    Some(match name {
        "mapToInt" => JavaType::Named {
            name: "IntStream".to_string(),
            args: Vec::new(),
        },
        "mapToLong" => JavaType::Named {
            name: "LongStream".to_string(),
            args: Vec::new(),
        },
        "mapToDouble" => JavaType::Named {
            name: "DoubleStream".to_string(),
            args: Vec::new(),
        },
        _ => JavaType::Named {
            name: "Stream".to_string(),
            args: vec![mapped],
        },
    })
}

/// Resolve the written qualifier before expanding imports. A source member
/// type or value binding must never leave native intrinsic metadata behind.
fn unshadowed_intrinsic_static_owner(
    receiver: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<String> {
    let written = match receiver {
        Expr::Var(owner, _) => owner.clone(),
        other => crate::stdlib::qualified_static_owner_java_name(other)?,
    };
    let root = written.split('.').next()?;
    if env.local_type(root).is_some() || env.field_type(root).is_some() || env.is_type_parameter_name(root){return None;}
    let owner=symbols.source_type_name_in_body(&written,current_type,env)?;
    symbols.source_type_kind(&owner).is_none().then_some(owner)
}

/// Instantiate the genuine Java Optional result before nullable storage
/// overlays are applied. A null Optional reference is a separate layer.
fn native_optional_empty_call(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    type_args: &[JavaType],
    expected: Option<&JavaType>,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> Option<ResolvedCall> {
    if type_args.len() > 1 { return None; }
    let owner = unshadowed_intrinsic_static_owner(receiver, current_type, symbols, env)?;
    let crate::call_plan::CallTargetPlan::NativeJavaStatic { method } =
        crate::call_plan::plan_native_java_static_owner_call(&owner, name, Some(args), env)? else { return None; };
    if !matches!(method, crate::call_plan::NativeJavaStaticMethod::OptionalEmpty
        | crate::call_plan::NativeJavaStaticMethod::OptionalOf
        | crate::call_plan::NativeJavaStaticMethod::OptionalOfNullable) { return None; }
    let simple = owner.strip_prefix("java.util.").unwrap_or(&owner);
    if !matches!(simple, "Optional" | "OptionalInt" | "OptionalLong" | "OptionalDouble") { return None; }
    let canonical_owner = format!("java.util.{simple}");
    let primitive = crate::stdlib::primitive_optional_payload(&canonical_owner);
    if primitive.is_some() && (name == "ofNullable" || !type_args.is_empty()) { return None; }
    let expected_element = expected.and_then(|ty| {
        let ty = crate::types::nullable_element_type(ty).unwrap_or_else(|| ty.clone());
        match ty {
            JavaType::Named { name, args } if name == "java.util.Optional" && args.len() == 1
                && symbols.source_type_kind(&name).is_none() => args.into_iter().next(),
            _ => None,
        }
    });
    let result = primitive.map(JavaType::Primitive).or_else(|| type_args.first().cloned())
        .or(expected_element).or_else(|| args.first().map(|arg| {
            let actual = infer_expr_type(arg, env);
            crate::types::nullable_element_type(&actual).unwrap_or_else(|| crate::types::generic_read_type(&actual))
        })).filter(|ty| !is_null_type(ty))
        .unwrap_or_else(|| JavaType::Named { name: "java.lang.Object".into(), args: Vec::new() });
    Some(ResolvedCall {
        invocation: None,
        declaring_type: canonical_owner.clone(), rust_name: crate::parser::to_snake_case(name), kind: CallKind::Static,
        type_args: if primitive.is_some() { vec![] } else { vec![result.clone()] },
        return_type: JavaType::Named { name: canonical_owner, args: if primitive.is_some() { vec![] } else { vec![result.clone()] } },
        arg_target_types: if args.is_empty() { vec![] } else { vec![result] }, arg_coercions: Vec::new(),
    })
}

/// The logical generic factory contract is independent of solved nullable
/// result storage. Explicit method arguments win over contextual inference.
fn native_stream_generate_call(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    type_args: &[JavaType],
    expected: Option<&JavaType>,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &ResolverExternalFacts<'_>,
) -> Option<ResolvedCall> {
    if name != "generate" || args.len() != 1 || type_args.len() > 1 { return None; }
    // A lexical member type owns its original Java spelling before an
    // imported platform alias is expanded. Otherwise a nested Stream can
    // leave a native Supplier formal on an ordinary source-owned call.
    unshadowed_intrinsic_static_owner(receiver, current_type, symbols, env)?;
    let crate::call_plan::CallTargetPlan::NativeCollectionStatic {
        method: crate::call_plan::NativeCollectionStaticMethod::StreamGenerate,
    } = crate::call_plan::plan_native_collection_static_call(
        Some(receiver), name, None, env, facts,
    )? else { return None; };
    let expected_element = expected.and_then(|ty| match ty {
        JavaType::Named { name, args } if args.len() == 1
            && symbols.source_type_kind(name).is_none()
            && crate::stdlib::canonical_external_receiver_type_key(name) == "Stream" => args.first(),
        _ => None,
    });
    let result = type_args.first().cloned().or_else(|| expected_element.cloned())
        .or_else(|| supplier_nominal_result_type(&args[0], current_type, symbols, env, facts))
        .unwrap_or_else(|| JavaType::Named { name: "java.lang.Object".into(), args: Vec::new() });
    let result = if matches!(&result, JavaType::Unknown(name) if name == "null") {
        JavaType::Named { name: "java.lang.Object".into(), args: Vec::new() }
    } else { result };
    Some(ResolvedCall {
        invocation: None,
        declaring_type: "java.util.stream.Stream".into(), rust_name: "generate".into(),
        kind: CallKind::Static, type_args: vec![result.clone()],
        return_type: JavaType::Named {
            name: "java.util.stream.Stream".into(), args: vec![result.clone()],
        },
        arg_target_types: vec![JavaType::Named {
            name: "java.util.function.Supplier".into(),
            args: vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(result))))],
        }],
        arg_coercions: Vec::new(),
    })
}

pub(crate) fn native_supplier_nominal_result_type(
    supplier: &Expr,
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    supplier_nominal_result_type(supplier, current_type, &source_symbols.symbols,
        env, &ResolverExternalFacts::new(facts))
}

fn supplier_nominal_result_type(
    supplier: &Expr,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &ResolverExternalFacts<'_>,
) -> Option<JavaType> {
    match supplier {
        Expr::Lambda { params, body, ..} if params.is_empty() => match body {
            LambdaBody::Expr(value) => Some(infer_resolver_expr_type_with_facts(
                value, current_type, symbols, env, facts,
            )),
            LambdaBody::Block(block) => supplier_block_nominal_result_type(
                block, current_type, symbols, &mut env.clone(), facts,
            ),
        },
        Expr::MethodReference { target, method, receiver, ..} => {
            if method == "new" {
                let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(target) else { return None; };
                let owner=symbols.source_type_name_in_body(&name,current_type,env)?;
                let ty = JavaType::Named { name: owner, args };
                return resolve_same_class_constructor(
                    &[], &symbols.constructors_for_new_in_body(&name,current_type,env), symbols,
                    facts, Some(&ty), env,
                ).ok().flatten().map(|call| call.constructed_type);
            }
            if let Some(receiver) = receiver.as_deref()
                && !matches!(receiver, Expr::Var(_, _) | Expr::This | Expr::Super)
            {
                let ty = infer_resolver_expr_type_with_facts(receiver, current_type, symbols, env, facts);
                let methods = symbols.methods_for_hierarchy(&java_type_simple_name(&ty));
                if let Ok(Some(selected)) = resolve_same_class_call(
                    method, &[], &methods, symbols, facts, Some(&ty), env,
                ) { return Some(selected.call.return_type); }
            }
            resolve_source_method_reference_with_symbols(
                target, method, &[], current_type, symbols, env, facts,
            ).map(|call| call.return_type).or_else(|| {
                let ty = method_reference_target_type(target, env, symbols)
                    .unwrap_or_else(|| crate::parser::parse_hierarchy_type(
                        env.static_type_alias(target).unwrap_or(target),
                    ));
                crate::stdlib::known_external_method_return_type_for_call(Some(&ty), method, &[])
            })
        },
        other => {
            let ty = infer_resolver_expr_type_with_facts(other, current_type, symbols, env, facts);
            let JavaType::Named { name, args } = &ty else { return None; };
            if symbols.source_type_kind(name).is_some() {
                let actual = symbols.source_supertype_args(&ty, "java.util.function.Supplier")
                    .or_else(|| symbols.source_supertype_args(&ty, "Supplier"))?;
                return actual.first().map(crate::types::generic_read_type);
            }
            let sam = crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(&ty)?;
            (sam.inputs().is_empty() && sam.method() == "get")
                .then(|| sam.return_type(args)).flatten()
        },
    }
}

fn supplier_block_nominal_result_type(
    block: &Block,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &mut TypeEnv,
    facts: &ResolverExternalFacts<'_>,
) -> Option<JavaType> {
    let mut result: Option<JavaType> = None;
    for stmt in &block.statements {
        let next = match stmt {
            Stmt::VarDecl { name, ty, .. } => { env.insert_local(name.clone(), ty.clone()); None },
            Stmt::Return(Some(value)) => Some(infer_resolver_expr_type_with_facts(
                value, current_type, symbols, env, facts,
            )),
            Stmt::If { then_block, else_block, .. } => {
                let a = supplier_block_nominal_result_type(then_block, current_type, symbols, &mut env.clone(), facts);
                let b = else_block.as_ref().and_then(|block| supplier_block_nominal_result_type(
                    block, current_type, symbols, &mut env.clone(), facts,
                ));
                match (a,b) { (Some(a),Some(b)) => Some(resolver_common_type(&a,&b,symbols,facts)),
                    (a,b) => a.or(b) }
            },
            Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. }
            | Stmt::While { body: block, .. } | Stmt::DoWhile { body: block, .. }
            | Stmt::For { body: block, .. } | Stmt::EnhancedFor { body: block, .. } =>
                supplier_block_nominal_result_type(block, current_type, symbols, &mut env.clone(), facts),
            _ => None,
        };
        if let Some(next) = next {
            result = Some(match result { Some(previous) => resolver_common_type(&previous,&next,symbols,facts), None => next });
        }
    }
    result
}

fn native_iterator_factory_call(
    receiver: &Expr,
    name: &str,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    use crate::call_plan::{CallTargetPlan, NativeCollectionStaticMethod};
    if !matches!(arg_types.len(), 1 | 2) {
        return None;
    }
    let written = match receiver {
        Expr::Var(name, _) => env.static_type_alias(name).unwrap_or(name).to_string(),
        receiver => crate::stdlib::qualified_static_owner_java_name(receiver)?,
    };
    if symbols.source_type_kind(&written).is_some() {
        return None;
    }
    let CallTargetPlan::NativeCollectionStatic { method } =
        crate::call_plan::plan_native_collection_static_call(
            Some(receiver),
            name,
            None,
            env,
            facts,
        )?
    else {
        return None;
    };
    if let NativeCollectionStaticMethod::PrimitiveStreamGenerate { kind } = method {
        if arg_types.len() != 1 {
            return None;
        }
        return Some(ResolvedCall {
            invocation: None,
            declaring_type: format!("java.util.stream.{}", kind.java_name()),
            rust_name: "generate".into(),
            kind: CallKind::Static,
            type_args: Vec::new(),
            return_type: JavaType::Named {
                name: format!("java.util.stream.{}", kind.java_name()),
                args: Vec::new(),
            },
            arg_target_types: vec![JavaType::Named {
                name: format!("java.util.function.{}", kind.supplier_name()),
                args: Vec::new(),
            }],
            arg_coercions: Vec::new(),
        });
    }
    if arg_types.len() != 2 {
        return None;
    }
    let input =
        crate::types::optional_element_type(&arg_types[0]).unwrap_or_else(|| arg_types[0].clone());
    let (owner, input_name, output_name, second) = match method {
        NativeCollectionStaticMethod::SpliteratorUnknownSize => (
            "java.util.Spliterators",
            "java.util.Iterator",
            "java.util.Spliterator",
            PrimitiveType::Int,
        ),
        NativeCollectionStaticMethod::StreamFromSpliterator => (
            "java.util.stream.StreamSupport",
            "java.util.Spliterator",
            "java.util.stream.Stream",
            PrimitiveType::Boolean,
        ),
        _ => return None,
    };
    let key = crate::stdlib::canonical_external_receiver_type_key(input_name);
    let short_key = input_name.rsplit('.').next()?;
    let element = match &input {
        JavaType::Named { name, args }
            if (crate::stdlib::canonical_external_receiver_type_key(name) == key
                || crate::stdlib::canonical_external_receiver_type_key(name) == short_key)
                && args.len() == 1
                && symbols.source_type_kind(name).is_none() =>
        {
            Some(args[0].clone())
        }
        _ => None,
    }
    .or_else(|| symbols.source_single_arg_supertype_arg(&input, input_name))
    .or_else(|| {
        (symbols.source_type_kind(short_key).is_none())
            .then(|| symbols.source_single_arg_supertype_arg(&input, short_key))
            .flatten()
    })?;
    Some(ResolvedCall {
        invocation: None,
        declaring_type: owner.into(),
        rust_name: crate::parser::to_snake_case(name),
        kind: CallKind::Static,
        type_args: vec![element.clone()],
        return_type: JavaType::Named {
            name: output_name.into(),
            args: vec![element.clone()],
        },
        arg_target_types: vec![
            JavaType::Named {
                name: input_name.into(),
                args: vec![element],
            },
            JavaType::Primitive(second),
        ],
        arg_coercions: Vec::new(),
    })
}

fn known_resolver_external_method_return_type_for_call(
    receiver_type: Option<&JavaType>,
    name: &str,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
) -> Option<JavaType> {
    if !matches!(
        receiver_type,
        Some(JavaType::Named { name, .. } | JavaType::Unknown(name))
            if crate::javalibs::is_broad_utils_type_name(name)
    ) || name != "stream"
        || arg_types.len() != 1
    {
        return None;
    }
    let element = symbols.source_single_arg_supertype_arg(&arg_types[0], "Iterable")?;
    Some(JavaType::Named {
        name: "Stream".to_string(),
        args: vec![element],
    })
}

fn infer_stream_method_reference_map_return_type(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &FactSet,
) -> Option<JavaType> {
    if name != "map" || args.len() != 1 {
        return None;
    }
    let stream_element = match receiver_type {
        Some(JavaType::Named { name, args }) if name == "Stream" => args.first()?,
        _ => return None,
    };
    let Expr::MethodReference { target, method, .. } = &args[0] else {
        return None;
    };

    let mapped = infer_method_reference_return_type(
        target,
        method,
        stream_element,
        current_type,
        symbols,
        env,
        external_facts,
    )?;
    Some(JavaType::Named {
        name: "Stream".to_string(),
        args: vec![mapped],
    })
}

fn infer_stream_lambda_flat_map_return_type(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> Option<JavaType> {
    if name != "flatMap" || args.len() != 1 {
        return None;
    }
    let stream_element = match receiver_type {
        Some(JavaType::Named { name, args }) if name == "Stream" => args.first()?,
        _ => return None,
    };
    let Expr::Lambda { params, body, ..} = &args[0] else {
        return None;
    };

    let mut lambda_env = env.clone();
    if let Some(lambda_param) = params.first() {
        let param_ty = lambda_param
            .ty
            .clone()
            .unwrap_or_else(|| stream_element.clone());
        lambda_env.insert_local(lambda_param.name.clone(), param_ty);
    }

    let LambdaBody::Expr(expr) = body else {
        return None;
    };
    let JavaType::Named {
        name: body_name,
        args: body_args,
    } = infer_resolver_expr_type_with_facts(
        expr,
        current_type,
        symbols,
        &lambda_env,
        external_facts,
    )
    else {
        return None;
    };
    if body_name != "Stream" {
        return None;
    }
    Some(JavaType::Named {
        name: "Stream".to_string(),
        args: vec![body_args.first()?.clone()],
    })
}

fn infer_stream_method_reference_flat_map_return_type(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
) -> Option<JavaType> {
    if name != "flatMap" || args.len() != 1 {
        return None;
    }
    let stream_element = match receiver_type {
        Some(JavaType::Named { name, args }) if name == "Stream" => args.first()?,
        _ => return None,
    };
    let Expr::MethodReference { target, method, .. } = &args[0] else {
        return None;
    };
    if method != "stream" || !matches!(target.as_str(), "Collection" | "Iterable") {
        return None;
    }
    let element = match stream_element {
        JavaType::Named { args, .. } => args.first()?.clone(),
        _ => return None,
    };
    Some(JavaType::Named {
        name: "Stream".to_string(),
        args: vec![element],
    })
}

fn infer_stream_to_array_generator_return_type(
    receiver_type: Option<&JavaType>,
    name: &str,
    args: &[Expr],
) -> Option<JavaType> {
    if name != "toArray" || args.len() != 1 {
        return None;
    }
    match receiver_type {
        Some(JavaType::Named { name, .. }) if name == "Stream" => {}
        _ => return None,
    }
    let Expr::MethodReference { target, method, .. } = &args[0] else {
        return None;
    };
    if method != "new" {
        return None;
    }
    let java_ty = crate::parser::parse_type(target);
    matches!(java_ty, JavaType::Array(_)).then_some(java_ty)
}

fn infer_method_reference_return_type(
    target: &str,
    method: &str,
    stream_element: &JavaType,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &FactSet,
) -> Option<JavaType> {
    if target == "String" && method == "valueOf" {
        return Some(JavaType::String);
    }

    if matches!(target, "this" | "super") {
        let methods = symbols.methods_for_hierarchy(current_type);
        let selection = resolve_same_class_call(
            method,
            std::slice::from_ref(stream_element),
            &methods,
            symbols,
            external_facts,
            None,
            env,
        )
        .ok()
        .flatten()
        .or_else(|| {
            let snake_case = crate::parser::to_snake_case(method);
            (snake_case != method)
                .then(|| {
                    resolve_same_class_call(
                        &snake_case,
                        std::slice::from_ref(stream_element),
                        &methods,
                        symbols,
                        external_facts,
                        None,
                        env,
                    )
                    .ok()
                    .flatten()
                })
                .flatten()
        })?;
        return Some(selection.call.return_type);
    }

    if let Some(receiver_type) = method_reference_target_type(target, env, symbols) {
        let arg_types = std::slice::from_ref(stream_element);
        if let Some(java_ty) = crate::stdlib::known_external_method_return_type_for_call(
            Some(&receiver_type),
            method,
            arg_types,
        ) {
            return Some(java_ty);
        }

        let receiver_name = java_type_simple_name(&receiver_type);
        let receiver_methods = symbols.methods_for_hierarchy(&receiver_name);
        if let Ok(Some(selection)) = resolve_same_class_call(
            method,
            arg_types,
            &receiver_methods,
            symbols,
            external_facts,
            Some(&receiver_type),
            env,
        ) {
            return Some(selection.call.return_type);
        }
    }

    let receiver_type = if matches!(target, "this" | "super") {
        stream_element.clone()
    } else {
        JavaType::Named {
            name: target.to_string(),
            args: Vec::new(),
        }
    };

    if let Some(java_ty) = crate::stdlib::known_external_method_return_type_for_receiver(
        Some(&receiver_type),
        method,
        0,
    ) {
        return Some(java_ty);
    }

    let receiver_name = java_type_simple_name(&receiver_type);
    symbols
        .methods_for_hierarchy(&receiver_name)
        .into_iter()
        .find(|candidate| {
            candidate.java_name == crate::parser::to_snake_case(method)
                && candidate.params.is_empty()
        })
        .map(|candidate| candidate.return_type)
}

fn method_reference_target_type(
    target: &str,
    env: &TypeEnv,
    symbols: &ProgramSymbols,
) -> Option<JavaType> {
    env.method_reference_value_binding(target, symbols.source_type_kind(target).is_some())
        .map(|binding| binding.java_type().clone())
}

/// Give native method references the same typed invocation as a lambda.
/// This is shared by effect analysis and lowering; source overloads keep
/// their existing source resolver. Bound receivers must still be retained
/// and null-checked eagerly by the lowering capture adapter.
pub(crate) fn native_method_reference_lambda(
    target: &str,
    method: &str,
    inputs: &[JavaType],
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
) -> Option<Expr> {
    native_method_reference_lambda_with_receiver(
        target,
        None,
        method,
        inputs,
        source_symbols,
        env,
        facts,
        external_index,
    )
}

#[cfg(test)]
#[path = "resolve_original_provider_constructor_tests.rs"]
mod original_provider_constructor_contracts;

pub(crate) fn native_method_reference_lambda_with_receiver(
    target: &str,
    receiver: Option<&Expr>,
    method: &str,
    inputs: &[JavaType],
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
) -> Option<Expr> {
    use crate::call_plan::CallTargetPlan;
    if matches!(target, "this" | "self") {
        return None;
    }
    let owner = env.static_type_alias(target).unwrap_or(target);
    let bound = receiver
        .and_then(|receiver| {
            if matches!(receiver, Expr::Var(_, _) | Expr::This | Expr::Super) {
                return None;
            }
            let ty = infer_expr_type(receiver, env);
            (!matches!(ty, JavaType::Unknown(_))).then_some(ty)
        })
        .or_else(|| method_reference_target_type(target, env, &source_symbols.symbols));
    let target_type = bound
        .clone()
        .unwrap_or_else(|| crate::parser::parse_hierarchy_type(owner));
    let target_type = crate::types::optional_element_type(&target_type).unwrap_or(target_type);
    if crate::effective_facts::EffectiveFacts::new(facts)
        .parsed_source_controls_native_carrier(&target_type)
        || source_symbols
            .symbols
            .source_type_kind(&java_type_simple_name(&target_type))
            .is_some()
    {
        return None;
    }
    let params = inputs
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            let name = format!("__java_reference_arg_{index}");
            crate::java_ir::LambdaParam {
                binding: None,
                source_name: name.clone(),
                name,
                ty: Some(ty.clone()),
            }
        })
        .collect::<Vec<_>>();
    let mut types = env.clone();
    for param in &params {
        types.insert_local(param.name.clone(), param.ty.clone().unwrap());
    }
    let arguments = params
        .iter()
        .map(|param| Expr::Var(param.name.clone(), Default::default()))
        .collect::<Vec<_>>();
    if method == "new" {
        // Native constructor callbacks need the same typed body for effect
        // inference as emission. Creating the reference is infallible; array
        // null/range/name failures belong to invocation of its SAM contract.
        let native_string = crate::call_plan::plan_native_string_constructor(
            &target_type, arguments.len(), Some((&arguments, &types)), facts,
        ).is_some();
        let original_provider = (|| {
            let recipe = crate::external_original_reference_provider::selected(&target_type, &types, facts)?;
            let actual_types = arguments.iter().map(|arg| infer_expr_type(arg, &types)).collect::<Vec<_>>();
            let constructor = facts.external_constructor_for(recipe.owner(), &actual_types)?;
            if constructor.provenance != crate::facts::FactProvenance::ExternalLibraryPack
                || constructor.arg_types.len() != actual_types.len()
                || constructor.arg_types.iter().zip(&actual_types).any(|(expected, actual)| {
                    // A mapped generic Rust constructor can publish an
                    // arity-only schema. Admit only this actual String SAM
                    // input; never retype all one-arg overloads as String.
                    if matches!(expected, JavaType::Unknown(_)) {
                        return actual_types.len() != 1
                            || crate::types::without_nullable(actual) != &JavaType::String;
                    }
                    crate::types::without_nullable(expected) != crate::types::without_nullable(actual)
                })
            { return None; }
            let mapping = facts.external_crate_constructor_mapping_for(recipe.owner(), arguments.len())?;
            let result = facts.external_constructor_rust_result_for(recipe.owner(), arguments.len())?;
            if mapping.provenance != crate::facts::FactProvenance::ExternalLibraryPack
                || mapping.pack_name.as_deref() != Some(recipe.pack()?.pack_name.as_str())
                || result.provenance != crate::facts::FactProvenance::ExternalLibraryPack
            { return None; }
            let plan = crate::call_plan::plan_new_target_for_args_with_facts(
                &target_type, None, &crate::representation::RepresentationPlan::default(), facts, &arguments, &types,
            );
            let external = plan.external_crate()?;
            (external.crate_name() == recipe.operations().rust_target
                && external.type_name() == recipe.operations().rust_type_name
                && external.rust_name() == mapping.rust_name).then_some(())
        })().is_some();
        let native_file = crate::call_plan::native_file_string_constructor(
            &target_type, None, &arguments, &types, facts,
        ).is_some();
        if !native_string && !original_provider && !native_file { return None; }
        return Some(Expr::Lambda { origin: Default::default(),
            params,
            body: LambdaBody::Expr(Box::new(Expr::New { origin: Default::default(),
                ty: target_type,
                infer_type_arguments: false,
                qualifier: None,
                args: arguments,
                body: None,
                resolved: None,
            })),
        });
    }
    let lexical = receiver
        .cloned()
        .unwrap_or_else(|| crate::parser::parse_expr(target));
    let static_target = crate::call_plan::plan_call_target_with_external_index_and_args(
        Some(&lexical),
        method,
        &arguments,
        None,
        facts,
        external_index,
        &types,
    );
    let (receiver, args) = if bound.is_none()
        && matches!(static_target, CallTargetPlan::NativeJavaStatic { .. })
    {
        (lexical, arguments)
    } else {
        let (receiver, args) = if bound.is_some() {
            (lexical, arguments)
        } else {
            let (input, _) = inputs.split_first()?;
            let input = crate::types::optional_element_type(input).unwrap_or_else(|| input.clone());
            java_type_match_score(&input, &target_type, &source_symbols.symbols, facts)?;
            (arguments.first()?.clone(), arguments[1..].to_vec())
        };
        let native_sam_call = crate::effective_facts::EffectiveFacts::new(facts)
            .native_functional_carrier(&target_type)
            .is_some_and(|sam| sam.method() == method && sam.inputs().len() == args.len());
        if !native_sam_call
            && !matches!(
                crate::call_plan::plan_call_target_with_external_index_and_args(
                    Some(&receiver),
                    method,
                    &args,
                    None,
                    facts,
                    external_index,
                    &types,
                ),
                CallTargetPlan::NativeJavaInstance { .. }
                    | CallTargetPlan::NativeCollectionMethod { .. }
                    | CallTargetPlan::ExternalFacadeReceiver { .. }
            )
            // A selected native ABI can admit Java invocation conversions
            // (notably unboxing) before the target classifier recognizes the
            // synthetic SAM body. Keep that typed invocation for result and
            // effect analysis instead of dropping its contract.
            && crate::call_plan::facade_abi_for_receiver_call(
                &receiver, method, &args, facts, external_index, &types,
            ).is_none()
        {
            return None;
        }
        (receiver, args)
    };
    Some(Expr::Lambda { origin: Default::default(),
        params,
        body: LambdaBody::Expr(Box::new(Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(receiver)),
            name: method.to_string(),
            args,
            resolved: None,
        })),
    })
}

/// Resolve the SAM's complete input list, including the receiver input of an
/// unbound reference. Selection uses the ordinary Java overload resolver.
pub(crate) fn resolve_source_method_reference_with_input_types(
    target: &str,
    method: &str,
    inputs: &[JavaType],
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    resolve_source_method_reference_with_symbols(
        target, method, inputs, current_type, &source_symbols.symbols, env, facts,
    )
}

fn resolve_source_method_reference_with_symbols(
    target: &str,
    method: &str,
    inputs: &[JavaType],
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    let bound_type = if matches!(target, "this" | "self") {
        Some(JavaType::Named {
            name: current_type.to_string(),
            args: Vec::new(),
        })
    } else {
        method_reference_target_type(target, env, symbols)
    };
    let owner = bound_type
        .as_ref()
        .map(java_type_simple_name)
        .unwrap_or_else(|| {
            // Search lexical scope using the Java spelling, never the expanded
            // import owner: Base -> q.Base must not become Host.q.Base.
            symbols.source_type_name_in_body(target,current_type,env).unwrap_or_default()
        });
    let methods = symbols.methods_for_hierarchy(&owner);
    let select = |static_call: bool, args: &[JavaType], receiver: Option<&JavaType>| {
        let candidates = methods
            .iter()
            .filter(|method| method.is_static == static_call)
            .cloned()
            .collect::<Vec<_>>();
        resolve_same_class_call(method, args, &candidates, symbols, facts, receiver, env)
            .ok()
            .flatten()
            .map(|selection| selection.call)
    };
    if let Some(bound_type) = bound_type {
        return select(false, inputs, Some(&bound_type));
    }
    let static_call = select(true, inputs, None);
    let receiver_type = JavaType::Named {
        name: owner,
        args: Vec::new(),
    };
    let unbound = inputs.split_first().and_then(|(receiver, args)| {
        java_type_match_score(receiver, &receiver_type, symbols, facts)
            .and_then(|_| select(false, args, Some(receiver)))
    });
    match (static_call, unbound) {
        (Some(call), None) | (None, Some(call)) => Some(call),
        _ => None,
    }
}

/// The selected Java reference has an implicit receiver input only for a
/// type-qualified instance invocation. Declaration arity cannot identify this:
/// expanded varargs can consume zero or several SAM inputs.
pub(crate) fn source_method_reference_receiver_is_input(
    target: &str,
    receiver: Option<&Expr>,
    call: &ResolvedCall,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
) -> bool {
    call.kind == CallKind::Instance
        && !matches!(target, "this" | "self" | "super")
        && receiver.is_none_or(|receiver| matches!(receiver, Expr::Var(_, _)))
        && method_reference_target_type(target, env, &source_symbols.symbols).is_none()
}

/// A creation cast can reuse an enclosing callback contract only when it
/// names exactly the same Java SAM. Equal erasures or compatible wildcard
/// descriptors are insufficient: the cast itself owns overload selection.
pub(crate) fn exact_functional_creation_cast_inner<'a>(
    arg: &'a Expr,
    expected_nominal_sam: &JavaType,
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<&'a Expr> {
    let Expr::Cast { ty, expr, .. } = arg else {
        return None;
    };
    if !matches!(expr.as_ref(), Expr::Lambda { .. } | Expr::MethodReference { .. }) {
        return None;
    }
    let symbols = &source_symbols.symbols;
    let canonical = |ty: &JavaType, selected_nominal: bool| -> Option<JavaType> {
        let JavaType::Named { name, args } = ty else {
            // In particular, a marker-bearing intersection is not an identity
            // cast to one of its component interfaces.
            return None;
        };
        let owner = if selected_nominal
            && (name.contains('.') || name.contains('$'))
            && symbols.source_type_kind(name).is_some()
        {
            // The formal can already contain a selected canonical owner.
            // Never turn imported q.Base into a lexical Host.q.Base here.
            symbols.source_type_name(name).to_string()
        } else {
            // Resolve the cast's original Java spelling before expanding an
            // import alias, matching ordinary method-reference selection.
            symbols.source_type_name_in_body(name,current_type,env)?
        };
        let candidate = JavaType::Named { name: owner.clone(), args: args.clone() };
        if symbols.source_type_kind(&owner).is_some() {
            source_symbols.source_functional_interface_call(&candidate)?;
            return Some(candidate);
        }
        crate::effective_facts::EffectiveFacts::new(facts)
            .native_functional_carrier(&candidate)?;
        let external_owner = crate::stdlib::canonical_external_receiver_type_key(&owner);
        Some(JavaType::Named {
            // Carrier recognition accepts the platform's short and qualified
            // spellings. Use its nominal owner normalization too; do not use
            // equal invocation shapes or arbitrary qualified-name suffixes.
            name: crate::stdlib::native_functional_owner(&external_owner).to_string(),
            // Deliberately structural: do not guess binder identity or erase
            // distinctions between Number, Integer and wildcard arguments.
            args: args.clone(),
        })
    };
    let cast_descriptor = canonical(ty, false)?;
    let expected_descriptor = canonical(expected_nominal_sam, true).or_else(|| {
        // This query is used only at a known callback boundary. Its solved
        // physical slot can have an outer nullable carrier; a genuine source
        // SAM named Optional was already recognized by the direct query.
        crate::types::optional_element_type(expected_nominal_sam)
            .and_then(|payload| canonical(&payload, true))
    })?;
    (cast_descriptor == expected_descriptor).then_some(expr.as_ref())
}

pub(crate) fn resolve_source_method_reference_with_receiver(
    target: &str,
    receiver: Option<&Expr>,
    method: &str,
    inputs: &[JavaType],
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    if let Some(receiver) = receiver
        && !matches!(receiver, Expr::Var(_, _) | Expr::This | Expr::Super)
        && let Some(call) = resolve_source_call_with_types(
            Some(receiver),
            method,
            inputs,
            current_type,
            source_symbols,
            env,
            facts,
        )
    {
        return Some(call);
    }
    resolve_source_method_reference_with_input_types(
        target,
        method,
        inputs,
        current_type,
        source_symbols,
        env,
        facts,
    )
}

pub(crate) fn resolve_source_call_with_types(
    receiver: Option<&Expr>,
    name: &str,
    arg_types: &[JavaType],
    current_type: &str,
    source_symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    let symbols = &source_symbols.symbols;
    let (methods, actual) = match receiver {
        None | Some(Expr::This) => (
            symbols.methods_for_unqualified_call(current_type),
            Some(JavaType::Named {
                name: current_type.to_string(),
                args: Vec::new(),
            }),
        ),
        Some(receiver) => {
            let actual = infer_expr_type(receiver, env);
            let actual = crate::types::optional_element_type(&actual).unwrap_or(actual);
            let owner = java_type_simple_name(&actual);
            let owner = env.static_type_alias(&owner).unwrap_or(&owner);
            let mut methods = symbols.methods_for_hierarchy(owner);
            if matches!(receiver, Expr::Var(name, _) if env.local_type(name).is_none() && env.field_type(name).is_none())
            {
                methods.retain(|method| method.is_static);
                (methods, None)
            } else {
                (methods, Some(actual))
            }
        }
    };
    resolve_same_class_call(
        name,
        arg_types,
        &methods,
        symbols,
        facts,
        actual.as_ref(),
        env,
    )
    .ok()
    .flatten()
    .or_else(|| {
        let normalized = crate::parser::to_snake_case(name);
        (normalized != name)
            .then(|| {
                resolve_same_class_call(
                    &normalized,
                    arg_types,
                    &methods,
                    symbols,
                    facts,
                    actual.as_ref(),
                    env,
                )
                .ok()
                .flatten()
            })
            .flatten()
    })
    .map(|selection| selection.call)
}

/// Select a declaration in an inline lexical method group using the ordinary
/// Java overload/substitution rules. Candidate labels are selection-only;
/// they never publish a fictitious named class or emitted callable identity.
pub(crate) fn select_scoped_instance_method<'a>(
    methods: &[&'a MethodDecl],
    name: &str,
    arg_types: &[JavaType],
    lexical_owner: &str,
    symbols: &SourceSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<&'a MethodDecl> {
    let candidates = methods
        .iter()
        .enumerate()
        .map(|(index, method)| MethodSymbol {
            inherited_contract: method.modifiers.contains(&Modifier::InheritedContract),
            original_declaration: None,
            declaring_type: lexical_owner.to_string(),
            owner_type_params: Vec::new(),
            owner_type_param_bounds: Vec::new(),
            method_type_params: method.type_params.clone(),
            method_type_param_bounds: method.type_param_bounds.clone(),
            java_name: method.name.clone(),
            rust_name: format!("__java_scoped_candidate_{index}"),
            params: method.params.clone(),
            return_type: method.return_type.clone(),
            declared_throws: method.throws.clone(),
            is_static: method.modifiers.contains(&Modifier::Static),
        })
        .collect::<Vec<_>>();
    let selected = resolve_same_class_call(
        name,
        arg_types,
        &candidates,
        &symbols.symbols,
        facts,
        None,
        env,
    )
    .ok()
    .flatten()?;
    let index = candidates
        .iter()
        .position(|candidate| candidate.rust_name == selected.call.rust_name)?;
    Some(methods[index])
}

fn resolver_common_type(
    left: &JavaType,
    right: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> JavaType {
    if left == right {
        return left.clone();
    }
    if is_null_type(left) && !matches!(right, JavaType::Primitive(_)) {
        return right.clone();
    }
    if is_null_type(right) && !matches!(left, JavaType::Primitive(_)) {
        return left.clone();
    }
    if java_type_assignable(left, right, symbols, external_facts) {
        return right.clone();
    }
    if java_type_assignable(right, left, symbols, external_facts) {
        return left.clone();
    }
    if let Some(common) = known_family_common_type(left, right, symbols, external_facts) {
        return common;
    }
    JavaType::Unknown("common_type".to_string())
}

pub(crate) fn is_null_type(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Unknown(name) if name == "null")
}

fn known_family_common_type(
    left: &JavaType,
    right: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<JavaType> {
    let common_families = ["List", "Set", "Collection", "Iterable", "Map", "Object"];
    common_families
        .iter()
        .find_map(|family| common_family_type(left, right, family, symbols, external_facts))
}

fn common_family_type(
    left: &JavaType,
    right: &JavaType,
    family: &str,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<JavaType> {
    let target = JavaType::Named {
        name: family.to_string(),
        args: common_family_args(left, right, family, symbols, external_facts)?,
    };
    java_type_assignable(left, &target, symbols, external_facts)
        .then_some(())
        .and_then(|_| {
            java_type_assignable(right, &target, symbols, external_facts).then_some(target)
        })
}

fn common_family_args(
    left: &JavaType,
    right: &JavaType,
    family: &str,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<Vec<JavaType>> {
    match family {
        "List" | "Set" | "Collection" | "Iterable" => {
            let left_element = single_generic_arg(left)?;
            let right_element = single_generic_arg(right)?;
            Some(vec![resolver_common_type(
                left_element,
                right_element,
                symbols,
                external_facts,
            )])
        }
        "Map" => {
            let (left_key, left_value) = two_generic_args(left)?;
            let (right_key, right_value) = two_generic_args(right)?;
            Some(vec![
                resolver_common_type(left_key, right_key, symbols, external_facts),
                resolver_common_type(left_value, right_value, symbols, external_facts),
            ])
        }
        "Object" => Some(Vec::new()),
        _ => None,
    }
}

fn single_generic_arg(ty: &JavaType) -> Option<&JavaType> {
    match ty {
        JavaType::Named { args, .. } => args.first(),
        _ => None,
    }
}

fn two_generic_args(ty: &JavaType) -> Option<(&JavaType, &JavaType)> {
    match ty {
        JavaType::Named { args, .. } => match args.as_slice() {
            [left, right] => Some((left, right)),
            _ => None,
        },
        _ => None,
    }
}

/// A current source declaration owns this TYPE/name result. In particular a
/// nested enum constant must retain its qualified owner before the external
/// enum heuristic can reduce it to an unrelated leaf spelling. This grants no
/// storage/header/copy or invocation permission.
fn current_source_type_qualified_member_type(
    receiver:&Expr,member:&str,current_type:&str,symbols:&ProgramSymbols,env:&TypeEnv,
)->Option<JavaType> {
    symbols.select_source_static_field(receiver,member,current_type,env).map(|field|field.java_type)
}

fn infer_resolver_member_access_type_with_facts(
    receiver: &Expr,
    member: &str,
    current_type: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    external_facts: &ResolverExternalFacts<'_>,
) -> Option<JavaType> {
    if let Some(java_ty)=current_source_type_qualified_member_type(receiver,member,current_type,symbols,env) {
        return Some(java_ty);
    }
    if let Some(java_ty) = crate::types::infer_member_access_type_with_facts(receiver, member, env, external_facts) {
        return Some(java_ty);
    }
    let receiver_ty =
        infer_resolver_expr_type_with_facts(receiver, current_type, symbols, env, external_facts);
    if member == "length" && matches!(receiver_ty, JavaType::Array(_) | JavaType::String) {
        return Some(JavaType::Primitive(crate::java_ir::PrimitiveType::Int));
    }
    if member == "length" && matches!(receiver_ty, JavaType::Unknown(_)) {
        return Some(JavaType::Primitive(crate::java_ir::PrimitiveType::Int));
    }
    if let Some((receiver_type_name, _)) =
        source_receiver_type(receiver, current_type, symbols, env)
        && let Some(symbol) = symbols.field_for_from(&receiver_type_name, member, current_type)
        && field_access_is_allowed(receiver, symbol, symbols, env)
    {
        return Some(symbols.field_type_for_receiver(symbol, &receiver_ty));
    }
    if let Some((receiver_type_name, _)) =
        source_receiver_type(receiver, current_type, symbols, env)
        && let Some(java_ty) = symbols.external_super_field_type_for(&receiver_type_name, member)
    {
        return Some(java_ty);
    }
    if let Some(java_ty) =
        collection_element_static_constant_type(&receiver_ty, member, external_facts)
    {
        return Some(java_ty);
    }
    if let Some(java_ty) =
        known_external_or_pack_field_type_for_receiver(&receiver_ty, member, external_facts)
    {
        return Some(java_ty);
    }
    if let Expr::Var(receiver_name, _) = receiver
        && env.local_type(receiver_name).is_none()
        && env.field_type(receiver_name).is_none()
    {
        return crate::stdlib::conservative_external_enum_field_type_for_type_qualifier(
            receiver_name,
            member,
        );
    }
    None
}

fn collection_element_static_constant_type(
    receiver_ty: &JavaType,
    member: &str,
    external_facts: &FactSet,
) -> Option<JavaType> {
    let JavaType::Named { name, args } = receiver_ty else {
        return None;
    };
    if !is_collection_like_type_name(name) {
        return None;
    }
    let element_ty = args.first()?;
    known_external_or_pack_field_type_for_receiver(element_ty, member, external_facts)
}

fn known_external_or_pack_field_type_for_receiver(
    receiver_ty: &JavaType,
    member: &str,
    external_facts: &FactSet,
) -> Option<JavaType> {
    if let Some(receiver_name) = crate::stdlib::external_named_receiver_owner_key(receiver_ty)
        && let Some(field) = external_facts.external_field_for(&receiver_name, member)
        && let Some(field_type) = field.field_type.clone()
    {
        return Some(field_type);
    }
    if let Some(receiver_name) = crate::stdlib::external_named_receiver_owner_key(receiver_ty)
        && let Some(field) = crate::external_packs::external_field_for(&receiver_name, member)
        && let Some(field_type) = field.field_type
    {
        return Some(field_type);
    }
    crate::stdlib::known_external_field_type_for_receiver(receiver_ty, member)
}

// Canonical Java descriptor keys for existing builtin generic schema families.
// This only joins backend-veto lookups; it never supplies TYPE/member authority.
fn native_generic_schema_owner(owner:&str)->String {
    let canonical=match owner {
        "Iterator"|"JavaIterator"=>"java.util.Iterator",
        "ListIterator"|"JavaListIterator"=>"java.util.ListIterator",
        "Enumeration"=>"java.util.Enumeration",
        "Iterable"=>"java.lang.Iterable",
        "ThreadLocal"=>"java.lang.ThreadLocal",
        "Runnable"=>"java.lang.Runnable",
        "Comparator"=>"java.util.Comparator",
        "Callable"=>"java.util.concurrent.Callable",
        "Stream"=>"java.util.stream.Stream",
        "IntStream"=>"java.util.stream.IntStream",
        "LongStream"=>"java.util.stream.LongStream",
        "DoubleStream"=>"java.util.stream.DoubleStream",
        "Collection"|"List"|"Set"|"SortedSet"|"NavigableSet"|"ArrayList"|"LinkedList"
        |"HashSet"|"LinkedHashSet"|"TreeSet"|"Queue"|"Deque"|"ArrayDeque"|"PriorityQueue"
        |"Vector"|"Stack"|"Map"|"SortedMap"|"NavigableMap"|"HashMap"|"LinkedHashMap"|"TreeMap"=>return format!("java.util.{owner}"),
        _ if !owner.contains('.')&&crate::stdlib::functional_interface_shape(owner).is_some()=>return format!("java.util.function.{owner}"),
        _=>owner,
    };
    canonical.to_string()
}

fn external_fact_method_return_type_for_call(
    receiver_type: Option<&JavaType>,
    name: &str,
    arg_types: &[JavaType],
    external_facts: &ResolverExternalFacts<'_>,
    symbols: &ProgramSymbols,
) -> Option<JavaType> {
    let receiver = receiver_type.map(|ty|crate::types::nullable_element_type(ty).unwrap_or_else(||ty.clone()));
    // Logical language String has the canonical Java owner too; this NAME
    // normalization is not a physical/header permission.
    let receiver_name = receiver.as_ref().and_then(|ty| match ty {
        JavaType::String=>Some("java.lang.String".to_string()),
        _=>crate::stdlib::external_named_receiver_owner_key(ty),
    });
    let effect = external_facts.lookup.external_api_effect_for_call(
        receiver_name.as_deref(),name,arg_types,
    ).or_else(|| {
        let owner=receiver_name.as_deref()?;
        if symbols.source_type_kind(owner).is_some() { return None; }
        external_facts.lookup.external_api_effect_for_selected_primitive_invocation(owner,name,arg_types)
    }).filter(|effect| receiver_name.as_deref().is_none_or(|owner|
        external_facts.facts.model_fact_applies_to_owner(owner,effect.provenance)));
    let pending=||JavaType::Unknown(format!("selected external schema: {name}"));
    // Selection is terminal, including an explicitly unknown return. Returning
    // None here would let the following unguarded legacy fallback undo it.
    if let Some(effect)=effect.filter(|effect|effect.provenance!=FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(effect.provenance)>=crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel)) {
        return Some(effect.return_type.clone().unwrap_or_else(pending));
    }
    if let Some(receiver)=receiver.as_ref() {
        let effective=crate::effective_facts::EffectiveFacts::new(external_facts.facts);
        let source_owner=matches!(receiver,JavaType::Named{name,..}if symbols.source_type_kind(name).is_some());
        let string_identity=matches!(receiver,JavaType::String)
            || matches!(receiver,JavaType::Named{name,args}if name=="java.lang.String"&&args.is_empty());
        let string_schema=string_identity.then(||crate::stdlib::java_string_runtime_method_return_type(name,arg_types.len())).flatten();
        let generic_schema=crate::stdlib::known_generic_external_method_return_type_for_call(receiver,name,arg_types);
        let written_owner=if string_identity {Some("java.lang.String")}else{match receiver{JavaType::Named{name,..}=>Some(name.as_str()),_=>None}};
        let canonical=written_owner.map(native_generic_schema_owner);
        let owner=canonical.as_deref();
        let replacement=written_owner.into_iter().chain(owner).any(|owner|crate::native_jdk_string::replacement_backend_selected(owner,&effective));
        if (source_owner||replacement||owner.is_some_and(|owner|!effective.allows_platform_hierarchy_fallback(owner)))
            && (string_schema.is_some()||generic_schema.is_some()) {
            return Some(pending());
        }
        if !source_owner && crate::native_jdk_string::owner(receiver,&effective).is_some()
            && let Some(result)=string_schema {
            return Some(result);
        }
        if !source_owner && !replacement
            && owner.is_some_and(|owner|effective.allows_platform_hierarchy_fallback(owner))
            && effect.is_some_and(|effect|crate::effective_facts::fact_precedence_key(effect.provenance)<=crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel)&&effect.receiver_type.is_some())
            && let Some(result)=generic_schema {
            return Some(result);
        }
    }
    effect.and_then(|effect|effect.return_type.clone())
}

fn is_collection_like_type_name(name: &str) -> bool {
    matches!(
        name.rsplit('.').next().unwrap_or(name),
        "Collection"
            | "List"
            | "Set"
            | "SortedSet"
            | "NavigableSet"
            | "EnumSet"
            | "ArrayList"
            | "HashSet"
            | "LinkedHashSet"
            | "TreeSet"
    )
}

fn resolve_same_class_call(
    name: &str,
    arg_types: &[JavaType],
    methods: &[MethodSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    receiver_actual_ty: Option<&JavaType>,
    scope: &TypeEnv,
) -> Result<Option<MethodResolution>, String> {
    resolve_same_class_call_with_type_args(
        name,
        arg_types,
        methods,
        symbols,
        external_facts,
        receiver_actual_ty,
        scope,
        &[],
    )
}

fn resolve_same_class_call_with_type_args(
    name: &str,
    arg_types: &[JavaType],
    methods: &[MethodSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    receiver_actual_ty: Option<&JavaType>,
    scope: &TypeEnv,
    explicit_type_args: &[JavaType],
) -> Result<Option<MethodResolution>, String> {
    resolve_same_class_call_with_type_args_and_exprs(name,arg_types,methods,symbols,external_facts,receiver_actual_ty,scope,explicit_type_args,None)
}

fn resolve_same_class_call_with_type_args_and_exprs(
    name: &str,
    arg_types: &[JavaType],
    methods: &[MethodSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    receiver_actual_ty: Option<&JavaType>,
    scope: &TypeEnv,
    explicit_type_args: &[JavaType],
    expressions: Option<(&[Expr], &str)>,
) -> Result<Option<MethodResolution>, String> {
    resolve_same_class_call_with_type_args_and_exprs_and_target(name,arg_types,methods,symbols,external_facts,receiver_actual_ty,scope,explicit_type_args,expressions,None)
}

/// Public Object declarations are members of an interface VALUE receiver even
/// when no source MethodDecl exists for them. Keep this inventory fact-aware:
/// ProgramSymbols' hierarchy cache is deliberately source-only and fact-free.
fn source_interface_object_members(
    name:&str, args:&[JavaType], methods:&[MethodSymbol], receiver:Option<&JavaType>,
    symbols:&ProgramSymbols, scope:&TypeEnv, facts:&FactSet,
)->Vec<MethodSymbol>{
    if !crate::stdlib::is_known_object_inherited_method(name,args.len()){return Vec::new();}
    let Some(JavaType::Named{name:written,..})=receiver.map(crate::types::without_nullable)else{return Vec::new();};
    if scope.is_type_parameter_name(written){return Vec::new();}
    let receiver_owner=symbols.source_type_name(written);
    if symbols.source_type_kind(receiver_owner)!=Some(TypeKind::Interface)
        ||symbols.current_unique_original_owner(receiver_owner).is_none(){return Vec::new();}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    let object="java.lang.Object";
    if !allows_native_owner(object,symbols,facts)
        ||crate::native_jdk_string::replacement_backend_selected(object,&effective)
        ||crate::native_jdk_string::replacement_backend_selected(receiver_owner,&effective){return Vec::new();}
    let replaced=|p|matches!(p,FactProvenance::UserOverride|FactProvenance::ExternalLibraryPack);
    for owner in [receiver_owner,object]{
        if facts.external_api_effect_for_call(Some(owner),name,args).is_some_and(|f|replaced(f.provenance))
            ||facts.facade_abi_for_external_call(owner,name,args.len(),args).is_some_and(|f|replaced(f.provenance))
            ||facts.external_rust_result_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|f|replaced(f.provenance))
            ||facts.external_rust_return_type_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|f|replaced(f.provenance))
            ||facts.external_crate_api_mapping_for_receiver(owner,name,Some(args.len())).is_some_and(|f|replaced(f.provenance)){return Vec::new();}
    }
    let object_type=JavaType::Named{name:object.into(),args:vec![]};
    let params=if name=="equals"{vec![Param{name:"other".into(),source_name:"other".into(),ty:object_type,is_varargs:false,binding:None}]}else{Vec::new()};
    let return_type=match name{
        "equals"=>JavaType::Primitive(PrimitiveType::Boolean),
        "hashCode"=>JavaType::Primitive(PrimitiveType::Int),
        "toString"=>JavaType::String,
        "getClass"=>JavaType::Named{name:"java.lang.Class".into(),args:vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
            JavaType::Named{name:receiver_owner.into(),args:vec![]}))))]},
        _=>return Vec::new(),
    };
    let native=MethodSymbol{inherited_contract:false,original_declaration:None,declaring_type:object.into(),owner_type_params:Vec::new(),owner_type_param_bounds:Vec::new(),
        method_type_params:Vec::new(),method_type_param_bounds:Vec::new(),java_name:name.into(),rust_name:crate::parser::to_snake_case(name),params,return_type,is_static:false,declared_throws:Vec::new()};
    // An actual source redeclaration owns its erased slot. Other overloads stay
    // alongside Object's declaration and use the ordinary JLS selector below.
    let bounds=symbols.erasure_bounds_for_type(receiver_owner);
    let slot=semantic_hierarchy_method_signature(&native,&bounds,symbols);
    if methods.iter().any(|method|!method.is_static&&semantic_hierarchy_method_signature(method,&bounds,symbols)==slot){Vec::new()}else{vec![native]}
}

fn resolve_same_class_call_with_type_args_and_exprs_and_target(
    name: &str,
    arg_types: &[JavaType],
    methods: &[MethodSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    receiver_actual_ty: Option<&JavaType>,
    scope: &TypeEnv,
    explicit_type_args: &[JavaType],
    expressions: Option<(&[Expr], &str)>,
    expected: Option<&JavaType>,
) -> Result<Option<MethodResolution>, String> {
    let native_object_members=source_interface_object_members(name,arg_types,methods,receiver_actual_ty,symbols,scope,external_facts);
    let completed_methods=(!native_object_members.is_empty()).then(||{
        let mut complete=methods.to_vec();complete.extend(native_object_members);complete
    });
    let methods=completed_methods.as_deref().unwrap_or(methods);

    let candidates = methods
        .iter()
        .filter(|method| {
            method.java_name == name
                && params_accept_arg_count(&method.params, arg_types.len())
                && (explicit_type_args.is_empty()
                    || method.method_type_params.is_empty()
                    || explicit_type_args.len() == method.method_type_params.len())
        })
        .collect::<Vec<_>>();
    let candidates = deduplicated_effective_method_candidates(
        candidates,
        receiver_actual_ty,
        symbols,
        external_facts,
    );
    if candidates.is_empty() {
        if !explicit_type_args.is_empty()
            && methods.iter().any(|method| {
                method.java_name == name && params_accept_arg_count(&method.params, arg_types.len())
            })
        {
            return Err(format!(
                "no overload of {name} accepts {} explicit method type arguments",
                explicit_type_args.len()
            ));
        }
        return Ok(None);
    }

    let source_arg_types = arg_types;
    let captures = inference_capture::capture_arguments(arg_types, scope, symbols, &candidates);
    let (arg_types, scope) = captures.as_ref().map_or((arg_types, scope), |captures| {
        (captures.types.as_slice(), &captures.scope)
    });

    let Some((selected, invocation_receipt)) = invocation::methods_with_target(
        &candidates, arg_types, symbols, external_facts, receiver_actual_ty, scope, explicit_type_args, expressions, expected,
    )? else { return Err(format!("no overload of {name} matches argument types {source_arg_types:?}")); };
    let selected_return_type = invocation::selected_result_read_type(&invocation_receipt, &selected.return_type);
    let substituted_params = invocation::actual_params(&invocation_receipt);
    let param_types = invocation_receipt.instantiated_params.iter().map(|p|p.ty.clone()).collect::<Vec<_>>();
    let arg_coercions = invocation_receipt.argument_coercions.clone();
    let mut resolution = MethodResolution {
        call: ResolvedCall {
            invocation: Some(Box::new(invocation_receipt)),
            type_args: if selected.method_type_params.is_empty() {
                Vec::new()
            } else {
                explicit_type_args.to_vec()
            },
            declaring_type: selected.declaring_type.clone(),
            rust_name: selected.rust_name.clone(),
            kind: if selected.is_static {
                CallKind::Static
            } else {
                CallKind::Instance
            },
            return_type: selected_return_type,
            arg_target_types: param_types,
            arg_coercions,
        },
        params: substituted_params,
    };
    if let Some(captures) = captures {
        resolution.call.return_type = captures.restore_value_type(&resolution.call.return_type);
        for target in &mut resolution.call.arg_target_types {
            *target = captures.restore(target);
        }
        for evidence in &mut resolution.call.arg_coercions {
            evidence.actual = captures.restore(&evidence.actual);
            evidence.target = captures.restore(&evidence.target);
        }
        for param in &mut resolution.params {
            param.ty = captures.restore(&param.ty);
        }
        if let Some(receipt) = &mut resolution.call.invocation { captures.restore_receipt(receipt); }
    }
    Ok(Some(resolution))
}

fn deduplicated_effective_method_candidates<'a>(
    candidates: Vec<&'a MethodSymbol>,
    receiver_actual_ty: Option<&JavaType>,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Vec<&'a MethodSymbol> {
    let mut selected = Vec::new();
    let mut indexes = HashMap::new();
    let scope_bounds = match receiver_actual_ty {
        Some(JavaType::Named { name, .. }) => symbols.erasure_bounds_for_type(name),
        _ => HashMap::new(),
    };
    for method in candidates {
        let substitutions = receiver_type_substitutions(method, receiver_actual_ty, symbols);
        let substituted = substitute_method_symbol(method, &substitutions);
        let key = semantic_hierarchy_method_signature(&substituted, &scope_bounds, symbols);
        if let Some(&index) = indexes.get(&key) {
            let existing: &MethodSymbol = selected[index];
            let existing_substitutions =
                receiver_type_substitutions(existing, receiver_actual_ty, symbols);
            let existing_effective = substitute_method_symbol(existing, &existing_substitutions);
            match effective_hierarchy_method_preference(&existing_effective, &substituted, symbols, external_facts) {
                Some(true) => selected[index] = method,
                Some(false) => {},
                None => selected.push(method),
            }
        } else {
            indexes.insert(key, selected.len());
            selected.push(method);
        }
    }
    selected
}

fn method_type_substitutions(
    method: &MethodSymbol,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    scope: &TypeEnv,
) -> HashMap<String, JavaType> {
    let mut substitutions = HashMap::new();
    if method.method_type_params.is_empty() {
        return substitutions;
    }
    for (param, actual) in method.params.iter().zip(arg_types) {
        inference_capture::collect_invariant_substitutions(
            &param.ty,
            actual,
            false,
            &mut substitutions,
            symbols,
            &method.method_type_params,
        );
    }
    for (param, arg_ty) in method.params.iter().zip(arg_types) {
        collect_type_substitutions_with_scope(
            Some(scope),
            &param.ty,
            arg_ty,
            &mut substitutions,
            Some(symbols),
            Some(&method.method_type_params),
        );
    }
    // A null argument supplies no concrete lower bound. If a binder has no
    // return-context constraint and every parameter mentioning it is null,
    // Java inference can use its declared upper bound (Object if unbounded).
    // Do not leak the callee binder into the caller or invent a facade named T.
    for (index, parameter) in method.method_type_params.iter().enumerate() {
        if substitutions.contains_key(parameter)
            || contains_type_parameter(&method.return_type, parameter)
        {
            continue;
        }
        let mut occurrences = method
            .params
            .iter()
            .zip(arg_types)
            .filter(|(param, _)| contains_type_parameter(&param.ty, parameter))
            .peekable();
        if occurrences.peek().is_none() || !occurrences.all(|(_, actual)| is_null_type(actual)) {
            continue;
        }
        let bound = method
            .method_type_param_bounds
            .get(index)
            .and_then(Option::as_ref)
            .cloned()
            .unwrap_or(JavaType::Named {
                name: "java.lang.Object".into(),
                args: Vec::new(),
            });
        let bound = substitute_method_type_variables(&bound, &substitutions);
        if method
            .method_type_params
            .iter()
            .any(|name| contains_type_parameter(&bound, name))
        {
            continue;
        }
        substitutions.insert(parameter.clone(), bound);
    }
    substitutions
}

fn receiver_type_substitutions(
    method: &MethodSymbol,
    receiver_actual_ty: Option<&JavaType>,
    symbols: &ProgramSymbols,
) -> HashMap<String, JavaType> {
    let Some(JavaType::Named { name, args }) = receiver_actual_ty else {
        return HashMap::new();
    };
    let receiver_bounds = symbols.type_param_bounds_for(name).unwrap_or(&[]);
    // Hierarchy method symbols are already specialized into the receiver's
    // lexical generic frame. Bind that frame to actual arguments, not the
    // original ancestor's (possibly differently named/reordered) parameters.
    let receiver_params = symbols
        .type_params_for(name)
        .unwrap_or(&method.owner_type_params);
    owner_type_argument_substitutions(
        receiver_params,
        &method.method_type_params,
        args,
        receiver_bounds,
    )
}

/// One owner/member binding rule for methods and constructors. A member's
/// own generic binder shadows an identically named enclosing-class binder.
pub(crate) fn owner_type_argument_substitutions(
    owner_params: &[String],
    member_params: &[String],
    args: &[JavaType],
    bounds: &[Option<JavaType>],
) -> HashMap<String, JavaType> {
    owner_params
        .iter()
        .zip(args.iter().enumerate())
        .filter(|(param_name, _)| !member_params.contains(param_name))
        .map(|(param_name, (index, arg))| {
            (
                param_name.clone(),
                wildcard_actual_or_declared_bound(arg, bounds.get(index)),
            )
        })
        .collect()
}

fn method_call_type_substitutions(
    method: &MethodSymbol,
    arg_types: &[JavaType],
    receiver_actual_ty: Option<&JavaType>,
    symbols: &ProgramSymbols,
    scope: &TypeEnv,
) -> HashMap<String, JavaType> {
    let mut substitutions = receiver_type_substitutions(method, receiver_actual_ty, symbols);
    substitutions.extend(method_type_substitutions(method, arg_types, symbols, scope));
    substitutions
}

fn method_call_type_substitutions_with_explicit(
    method: &MethodSymbol,
    arg_types: &[JavaType],
    receiver_actual_ty: Option<&JavaType>,
    symbols: &ProgramSymbols,
    scope: &TypeEnv,
    explicit_type_args: &[JavaType],
) -> HashMap<String, JavaType> {
    let mut substitutions =
        method_call_type_substitutions(method, arg_types, receiver_actual_ty, symbols, scope);
    substitutions.extend(
        method
            .method_type_params
            .iter()
            .cloned()
            .zip(explicit_type_args.iter().cloned()),
    );
    substitutions
}

fn method_arguments_satisfy_contract(
    method: &MethodSymbol,
    arg_types: &[JavaType],
    substitutions: &HashMap<String, JavaType>,
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> bool {
    let valid_bounds = method
        .method_type_params
        .iter()
        .zip(&method.method_type_param_bounds)
        .all(|(param, bound)| {
            let (Some(actual), Some(bound)) = (substitutions.get(param), bound) else {
                return true;
            };
            let bound = substitute_method_type_variables(bound, substitutions);
            let accepts = |bound: &JavaType| {
                scoped_type_arguments_are_compatible(
                    actual,
                    bound,
                    scope,
                    symbols,
                    external_facts,
                    &mut HashSet::new(),
                ) && java_type_assignable(actual, bound, symbols, external_facts)
            };
            match &bound {
                JavaType::Intersection(bounds) => bounds.iter().all(accepts),
                bound => accepts(bound),
            }
        });
    valid_bounds
        && (!arg_types
            .iter()
            .any(|ty| inference_capture::contains_capture(ty, scope))
            || callable_arguments_respect_scope(
                &method.params,
                arg_types,
                substitutions,
                scope,
                symbols,
                external_facts,
            ))
}

fn wildcard_actual_or_declared_bound(
    arg: &JavaType,
    declared_bound: Option<&Option<JavaType>>,
) -> JavaType {
    match arg {
        JavaType::Wildcard(None) => declared_bound
            .and_then(|bound| bound.clone())
            .unwrap_or_else(|| arg.clone()),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound))) => {
            bound.as_ref().clone()
        }
        _ => arg.clone(),
    }
}

fn collect_method_type_substitutions(
    param_ty: &JavaType,
    arg_ty: &JavaType,
    substitutions: &mut HashMap<String, JavaType>,
    symbols: &ProgramSymbols,
    method_type_params: Option<&[String]>,
) {
    collect_type_substitutions(
        param_ty,
        arg_ty,
        substitutions,
        Some(symbols),
        method_type_params,
    );
}

/// Recover callable-binder instantiations from the resolver's selected signature.
/// Argument targets have already been projected through source inheritance and
/// substituted, so downstream capability planning must not infer them again
/// from argument spelling or pair unrelated generic positions.
pub(crate) fn resolved_method_type_substitutions(
    owner_type_params: &[String],
    method: &MethodDecl,
    call: &ResolvedCall,
) -> HashMap<String, JavaType> {
    // A published result is a readable upper view, not new input evidence.
    // Reuse the certified selected bindings when this is the exact logical
    // callable signature; inverse inference from its result could otherwise
    // turn a receiver wildcard into permission to write Object/String.
    if let Some(receipt) = call.invocation.as_deref().filter(|receipt|
        call.invocation_is_consistent()
            && receipt.declaration.java_name == method.name
            && receipt.declaration.owner_type_params == owner_type_params
            && receipt.declaration.type_params == method.type_params
            && receipt.declaration.type_param_bounds == method.type_param_bounds
            && receipt.declaration.declared_params.len() == method.params.len()
            && receipt.declaration.declared_params.iter().zip(&method.params)
                .all(|(selected, current)| selected.ty == current.ty && selected.is_varargs == current.is_varargs)
            && invocation::selected_result_read_type(receipt, &method.return_type) == call.return_type)
    {
        return receipt.substitutions.iter().cloned().collect();
    }
    let type_params = owner_type_params
        .iter()
        .filter(|name| !method.type_params.contains(name))
        .chain(&method.type_params)
        .cloned()
        .collect::<Vec<_>>();
    let mut substitutions = method
        .type_params
        .iter()
        .cloned()
        .zip(call.type_args.iter().cloned())
        .collect::<HashMap<_, _>>();
    for (param, target) in method.params.iter().zip(&call.arg_target_types) {
        collect_type_substitutions(
            &param.ty,
            target,
            &mut substitutions,
            None,
            Some(&type_params),
        );
    }
    collect_type_substitutions(
        &method.return_type,
        &call.return_type,
        &mut substitutions,
        None,
        Some(&type_params),
    );
    substitutions
}

fn same_constructor_name(left: &str, right: &str) -> bool {
    left == right
        || ((!left.contains('.') || !right.contains('.'))
            && crate::facts::external_type_name_matches(left, right))
}

fn collect_type_substitutions(
    param_ty: &JavaType,
    arg_ty: &JavaType,
    substitutions: &mut HashMap<String, JavaType>,
    symbols: Option<&ProgramSymbols>,
    method_type_params: Option<&[String]>,
) {
    collect_type_substitutions_with_scope(
        None,
        param_ty,
        arg_ty,
        substitutions,
        symbols,
        method_type_params,
    );
}

fn collect_type_substitutions_with_scope(
    scope: Option<&TypeEnv>,
    param_ty: &JavaType,
    arg_ty: &JavaType,
    substitutions: &mut HashMap<String, JavaType>,
    symbols: Option<&ProgramSymbols>,
    method_type_params: Option<&[String]>,
) {
    fn aligned_constructor(left: &JavaType, right: &JavaType) -> bool {
        match (left, right) {
            (
                JavaType::Named {
                    name: left,
                    args: left_args,
                },
                JavaType::Named {
                    name: right,
                    args: right_args,
                },
            ) => same_constructor_name(left, right) && left_args.len() == right_args.len(),
            (JavaType::Array(_), JavaType::Array(_)) => true,
            _ => false,
        }
    }
    if let (
        Some(scope),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound))),
        JavaType::Named { name, args },
    ) = (scope, param_ty, arg_ty)
        && args.is_empty()
        && scope.is_inference_capture(name)
        && !matches!(bound.as_ref(), JavaType::Named { name, args }
            if args.is_empty() && is_method_type_variable(name, method_type_params))
        && let Some(upper) = scope.type_param_bound(name)
    {
        // A structural covariant constraint can inspect the capture's upper
        // bound to infer nested binders. A direct T or invariant position must
        // keep the distinct capture identity instead of widening its payload.
        collect_type_substitutions_with_scope(
            Some(scope),
            bound,
            upper,
            substitutions,
            symbols,
            method_type_params,
        );
        return;
    }
    let is_binder = matches!(param_ty, JavaType::Named { name, args }
        if args.is_empty() && is_method_type_variable(name, method_type_params));
    if symbols.is_none() && !is_binder && !aligned_constructor(param_ty, arg_ty) {
        // This path consumes an already-selected source signature, not fresh
        // Java overload evidence. Its ABI may retain an outer nullable
        // carrier. Align only when removing that carrier proves the same
        // constructor/arity; never infer a binder from an unrelated position.
        // A bare T still binds an entire Optional<X>, and Optional<T> matched
        // to Optional<X> keeps its genuine Java constructor intact.
        if let Some(inner) = crate::types::optional_element_type(arg_ty)
            && aligned_constructor(param_ty, &inner)
        {
            collect_type_substitutions_with_scope(
                scope,
                param_ty,
                &inner,
                substitutions,
                symbols,
                method_type_params,
            );
            return;
        }
        if let Some(inner) = crate::types::optional_element_type(param_ty)
            && aligned_constructor(&inner, arg_ty)
        {
            collect_type_substitutions_with_scope(
                scope,
                &inner,
                arg_ty,
                substitutions,
                symbols,
                method_type_params,
            );
            return;
        }
    }
    match (param_ty, arg_ty) {
        (JavaType::Named { name, args }, actual)
            if args.is_empty() && is_method_type_variable(name, method_type_params) =>
        {
            // Null, unresolved calls, and un-targeted lambdas/references are
            // not concrete types from which to infer a fresh method binder.
            if !matches!(actual, JavaType::Unknown(_)) {
                substitutions
                    .entry(name.clone())
                    .or_insert_with(|| actual.clone());
            }
        }
        (JavaType::Array(param_inner), JavaType::Array(arg_inner)) => {
            collect_type_substitutions_with_scope(
                scope,
                param_inner,
                arg_inner,
                substitutions,
                symbols,
                method_type_params,
            );
        }
        (JavaType::Wildcard(Some(param_bound)), JavaType::Wildcard(Some(arg_bound))) => {
            let param_inner = match param_bound {
                crate::java_ir::WildcardBound::Extends(inner)
                | crate::java_ir::WildcardBound::Super(inner) => inner,
            };
            let arg_inner = match arg_bound {
                crate::java_ir::WildcardBound::Extends(inner)
                | crate::java_ir::WildcardBound::Super(inner) => inner,
            };
            collect_type_substitutions_with_scope(
                scope,
                param_inner,
                arg_inner,
                substitutions,
                symbols,
                method_type_params,
            );
        }
        (JavaType::Wildcard(Some(param_bound)), actual) => {
            let param_inner = match param_bound {
                crate::java_ir::WildcardBound::Extends(inner)
                | crate::java_ir::WildcardBound::Super(inner) => inner,
            };
            collect_type_substitutions_with_scope(
                scope,
                param_inner,
                actual,
                substitutions,
                symbols,
                method_type_params,
            );
        }
        (param, JavaType::Wildcard(Some(arg_bound))) => {
            let arg_inner = match arg_bound {
                crate::java_ir::WildcardBound::Extends(inner)
                | crate::java_ir::WildcardBound::Super(inner) => inner,
            };
            collect_type_substitutions_with_scope(
                scope,
                param,
                arg_inner,
                substitutions,
                symbols,
                method_type_params,
            );
        }
        (
            JavaType::Named {
                name: param_name,
                args: param_args,
                ..
            },
            JavaType::Named {
                name: arg_name,
                args: arg_args,
            },
        ) => {
            let projected_arg =
                symbols.and_then(|symbols| symbols.source_supertype_args(arg_ty, param_name));
            let effective_arg_args = if let Some(projected) = projected_arg.as_deref() {
                projected
            } else if same_constructor_name(param_name, arg_name) {
                arg_args
            } else if symbols.is_some_and(|symbols| {
                symbols.source_type_kind(param_name).is_none()
                    && symbols.source_type_kind(arg_name).is_none()
                    && crate::stdlib::is_known_java_platform_subtype(arg_name, param_name)
            }) {
                // JDK collection supertypes preserve their generic positions.
                // Source declarations instead require the inheritance
                // projection above, including any reordered parameters.
                arg_args
            } else {
                return;
            };
            if param_args.len() != effective_arg_args.len() {
                return;
            }
            for (param_arg, arg_arg) in param_args.iter().zip(effective_arg_args) {
                collect_type_substitutions_with_scope(
                    scope,
                    param_arg,
                    arg_arg,
                    substitutions,
                    symbols,
                    method_type_params,
                );
            }
        }
        _ => {}
    }
}

pub(crate) fn substitute_method_type_variables(
    ty: &JavaType,
    substitutions: &HashMap<String, JavaType>,
) -> JavaType {
    match ty {
        JavaType::Named { name, args } if args.is_empty() && substitutions.contains_key(name) => {
            substitutions.get(name).cloned().unwrap()
        }
        JavaType::Unknown(name) if substitutions.contains_key(name) => {
            // Solved generic slots can retain a type parameter as Unknown;
            // an explicit binder substitution is equally authoritative there.
            substitutions.get(name).cloned().unwrap()
        }
        JavaType::Nullable(inner) => crate::types::nullable_java_type(substitute_method_type_variables(
            inner,
            substitutions,
        )),
        JavaType::Array(inner) => JavaType::Array(Box::new(substitute_method_type_variables(
            inner,
            substitutions,
        ))),
        JavaType::Named { name, args } => JavaType::Named {
            name: name.clone(),
            args: args
                .iter()
                .map(|arg| substitute_method_type_variables(arg, substitutions))
                .collect(),
        },
        JavaType::Wildcard(Some(bound)) => JavaType::Wildcard(Some(match bound {
            crate::java_ir::WildcardBound::Extends(inner) => {
                crate::java_ir::WildcardBound::Extends(Box::new(substitute_method_type_variables(
                    inner,
                    substitutions,
                )))
            }
            crate::java_ir::WildcardBound::Super(inner) => crate::java_ir::WildcardBound::Super(
                Box::new(substitute_method_type_variables(inner, substitutions)),
            ),
        })),
        other => other.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_diamond_class_constructor(
    arg_types: &[JavaType],
    args: &[Expr],
    expected: Option<&JavaType>,
    current_type: &str,
    constructors: &[ConstructorSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    scope: &TypeEnv,
) -> Result<Option<ResolvedConstructor>, String> {
    let mut seen = HashSet::new();
    let candidates = constructors.iter()
        .filter(|ctor| params_accept_arg_count(&ctor.params, arg_types.len()))
        .filter(|ctor| seen.insert(constructor_signature_key(ctor)))
        .collect::<Vec<_>>();
    if candidates.is_empty() { return Ok(None); }
    let Some((selected, receipt)) = invocation::constructors_with_diamond(
        &candidates, arg_types, args, expected, current_type, symbols, external_facts, scope,
    )? else { return Err(format!("no diamond constructor matches argument types {arg_types:?}")); };
    let owners = receipt.owner_substitutions.iter().cloned().collect::<HashMap<_, _>>();
    let type_args = symbols.type_params_for(&selected.declaring_type).unwrap_or(&[])
        .iter().map(|name| owners.get(name).cloned())
        .collect::<Option<Vec<_>>>().ok_or("incomplete diamond constructor owner solution")?;
    Ok(Some(ResolvedConstructor {
        declaring_type: selected.declaring_type.clone(),
        rust_name: selected.rust_name.clone(),
        constructed_type: JavaType::Named { name: selected.declaring_type.clone(), args: type_args },
        params: receipt.instantiated_params.clone(),
        arg_coercions: receipt.argument_coercions.clone(),
        invocation: Some(Box::new(receipt)),
    }))
}

fn resolve_same_class_constructor(
    arg_types: &[JavaType],
    constructors: &[ConstructorSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    constructed_type: Option<&JavaType>,
    scope: &TypeEnv,
) -> Result<Option<ResolvedConstructor>, String> {
    let mut seen_candidate_signatures = HashSet::new();
    let candidates = constructors
        .iter()
        .filter(|constructor| params_accept_arg_count(&constructor.params, arg_types.len()))
        .filter(|constructor| {
            seen_candidate_signatures.insert(constructor_signature_key(constructor))
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Ok(None);
    }

    let Some((selected, invocation_receipt)) = invocation::constructors(
        &candidates, arg_types, symbols, external_facts, constructed_type, scope,
    )? else { return Err(format!("no constructor matches argument types {arg_types:?}")); };
    let arg_coercions = invocation_receipt.argument_coercions.clone();
    let selected_params=invocation_receipt.instantiated_params.clone();
    Ok(Some(ResolvedConstructor {
        invocation: Some(Box::new(invocation_receipt)),
        declaring_type: selected.declaring_type.clone(),
        rust_name: selected.rust_name.clone(),
        constructed_type: constructed_type
            .cloned()
            .unwrap_or_else(|| JavaType::Named {
                name: selected.declaring_type.clone(),
                args: Vec::new(),
            }),
        params: selected_params,
        arg_coercions,
    }))
}

fn resolve_anonymous_class_constructor(
    target_name: &str,
    arg_types: &[JavaType],
    constructors: &[ConstructorSymbol],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    constructed_type: Option<&JavaType>,
    scope: &TypeEnv,
) -> Result<Option<ResolvedConstructor>, String> {
    match symbols.source_type_kind(target_name) {
        Some(TypeKind::Interface) if arg_types.is_empty() => Ok(Some(ResolvedConstructor {
            invocation: None,
            declaring_type: symbols.source_type_name(target_name).to_string(),
            rust_name: "anonymous".to_string(),
            constructed_type: JavaType::Named {
                name: symbols.source_type_name(target_name).to_string(),
                args: Vec::new(),
            },
            params: Vec::new(),
            arg_coercions: Vec::new(),
        })),
        Some(TypeKind::Class | TypeKind::Record | TypeKind::Enum) => {
            resolve_same_class_constructor(
                arg_types,
                constructors,
                symbols,
                external_facts,
                constructed_type,
                scope,
            )
        }
        None => Ok(None),
        Some(TypeKind::Interface) => Ok(None),
    }
}

fn constructor_signature_key(constructor: &ConstructorSymbol) -> String {
    let params = constructor
        .params
        .iter()
        .map(|param| format!("{:?}:{}", param.ty, param.is_varargs))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}::{}({})",
        constructor.declaring_type, constructor.rust_name, params
    )
}

fn constructor_type_substitutions(
    constructor: &ConstructorSymbol,
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    constructed_type: Option<&JavaType>,
) -> HashMap<String, JavaType> {
    let owner_params = symbols
        .type_params_for(&constructor.declaring_type)
        .unwrap_or(&[]);
    let type_params = owner_params
        .iter()
        .chain(&constructor.type_params)
        .cloned()
        .collect::<Vec<_>>();
    let mut substitutions = HashMap::new();
    if let Some(JavaType::Named { args, .. }) = constructed_type {
        // Class arguments (including captured outer arguments) are fixed by
        // the constructed receiver, not inference variables of each overload.
        // A constructor's own binder may shadow a same-named class binder.
        substitutions.extend(owner_type_argument_substitutions(
            owner_params,
            &constructor.type_params,
            args,
            symbols
                .type_param_bounds_for(&constructor.declaring_type)
                .unwrap_or(&[]),
        ));
    }
    for (param, arg_ty) in constructor.params.iter().zip(arg_types) {
        collect_method_type_substitutions(
            &param.ty,
            arg_ty,
            &mut substitutions,
            symbols,
            Some(&type_params),
        );
    }
    substitutions
}

/// Fixed type arguments may contain variables of the caller's scope. They
/// retain those identities; they are not fresh inference variables of this
/// constructor. Validate these constraints before applying conversion costs.
fn constructor_arguments_respect_scope(
    constructor: &ConstructorSymbol,
    arg_types: &[JavaType],
    substitutions: &HashMap<String, JavaType>,
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> bool {
    callable_arguments_respect_scope(
        &constructor.params,
        arg_types,
        substitutions,
        scope,
        symbols,
        external_facts,
    )
}

fn callable_arguments_respect_scope(
    params: &[Param],
    arg_types: &[JavaType],
    substitutions: &HashMap<String, JavaType>,
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> bool {
    let param_types = params
        .iter()
        .map(|param| substitute_method_type_variables(&param.ty, substitutions))
        .collect::<Vec<_>>();
    let varargs = params.last().is_some_and(|param| param.is_varargs);
    arg_types.iter().enumerate().all(|(index, actual)| {
        let target = if varargs && index >= param_types.len().saturating_sub(1) {
            let Some(JavaType::Array(element)) = param_types.last() else {
                return false;
            };
            if arg_types.len() == param_types.len()
                && (matches!(actual, JavaType::Array(_)) || is_null_type(actual))
            {
                param_types.last().unwrap()
            } else {
                element.as_ref()
            }
        } else {
            let Some(target) = param_types.get(index) else {
                return false;
            };
            target
        };
        scoped_type_arguments_are_compatible(
            actual,
            target,
            scope,
            symbols,
            external_facts,
            &mut HashSet::new(),
        )
    })
}

fn scoped_type_arguments_are_compatible(
    actual: &JavaType,
    target: &JavaType,
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    visiting: &mut HashSet<String>,
) -> bool {
    if actual == target || is_null_type(actual) {
        return true;
    }
    match target {
        JavaType::Wildcard(None) => return true,
        JavaType::Wildcard(Some(WildcardBound::Extends(bound))) => {
            let actual = match actual {
                JavaType::Wildcard(Some(WildcardBound::Extends(inner))) => inner.as_ref(),
                actual => actual,
            };
            return scoped_type_arguments_are_compatible(
                actual,
                bound,
                scope,
                symbols,
                external_facts,
                visiting,
            );
        }
        JavaType::Wildcard(Some(WildcardBound::Super(bound))) => {
            let actual = match actual {
                JavaType::Wildcard(Some(WildcardBound::Super(inner))) => inner.as_ref(),
                actual => actual,
            };
            return scoped_type_arguments_are_compatible(
                bound,
                actual,
                scope,
                symbols,
                external_facts,
                visiting,
            );
        }
        _ => {}
    }
    if let JavaType::Named { name, args } = target
        && args.is_empty()
        && let Some(lower) = scope.inference_capture_lower_bound(name)
    {
        return scoped_type_arguments_are_compatible(
            actual,
            lower,
            scope,
            symbols,
            external_facts,
            visiting,
        ) && java_type_assignable(actual, lower, symbols, external_facts);
    }
    if let JavaType::Named { name, args } = actual
        && args.is_empty()
        && let Some(bound) = scope.type_param_bound(name)
    {
        if !visiting.insert(name.clone()) {
            return false;
        }
        let accepts_bound = |bound: &JavaType, visiting: &mut HashSet<String>| {
            scoped_type_arguments_are_compatible(
                bound,
                target,
                scope,
                symbols,
                external_facts,
                visiting,
            ) && java_type_assignable(bound, target, symbols, external_facts)
        };
        let compatible = match bound {
            JavaType::Intersection(bounds) => {
                bounds.iter().any(|bound| accepts_bound(bound, visiting))
            }
            bound => accepts_bound(bound, visiting),
        };
        visiting.remove(name);
        return compatible;
    }
    if let JavaType::Named { name, args } = target
        && args.is_empty()
        && scope.type_param_bound(name).is_some()
    {
        // No concrete class can be assumed to be a particular unknown T.
        // The actual-variable case above proves valid U extends T flows.
        return false;
    }
    match (actual, target) {
        (JavaType::Array(actual), JavaType::Array(target)) => scoped_type_arguments_are_compatible(
            actual,
            target,
            scope,
            symbols,
            external_facts,
            visiting,
        ),
        (
            JavaType::Named {
                args: actual_args, ..
            },
            JavaType::Named { name, args },
        ) => {
            let projected = symbols.source_supertype_args(actual, name);
            let actual_args = projected.as_deref().unwrap_or(actual_args);
            // Scope validation also gates the single-candidate recovery path.
            // A concrete invariant mismatch must not become applicable merely
            // because neither child is a caller type variable. Reuse overload
            // matching's generic/wildcard rules, retaining raw-type recovery.
            generic_arguments_match_score(actual_args, args, symbols, external_facts).is_some()
                && actual_args.iter().zip(args).all(|(actual, target)| {
                    if !matches!(target, JavaType::Wildcard(_))
                        && (inference_capture::contains_capture(actual, scope)
                            || inference_capture::contains_capture(target, scope))
                    {
                        // Generic arguments are invariant. Two independent
                        // captures with the same upper bound are not equal.
                        return actual == target;
                    }
                    scoped_type_arguments_are_compatible(
                        actual,
                        target,
                        scope,
                        symbols,
                        external_facts,
                        visiting,
                    )
                })
        }
        _ => true,
    }
}

fn type_contains_unresolved_overload_evidence(ty: &JavaType) -> bool {
    match ty {
        JavaType::Unknown(name) => name != "null",
        JavaType::Named { args, .. } | JavaType::Intersection(args) => {
            args.iter().any(type_contains_unresolved_overload_evidence)
        }
        JavaType::Array(inner) | JavaType::Nullable(inner) => type_contains_unresolved_overload_evidence(inner),
        JavaType::Wildcard(Some(bound)) => match bound {
            crate::java_ir::WildcardBound::Extends(inner)
            | crate::java_ir::WildcardBound::Super(inner) => {
                type_contains_unresolved_overload_evidence(inner)
            }
        },
        _ => false,
    }
}

fn params_accept_arg_count(params: &[Param], arg_count: usize) -> bool {
    if params.last().is_some_and(|param| param.is_varargs) {
        arg_count >= params.len().saturating_sub(1)
    } else {
        params.len() == arg_count
    }
}

fn fixed_arity_exact_match(
    params: &[Param],
    arg_types: &[JavaType],
    substitutions: &HashMap<String, JavaType>,
) -> bool {
    params.len() == arg_types.len()
        && params.iter().zip(arg_types).all(|(param, arg_ty)| {
            arg_ty == &substitute_method_type_variables(&param.ty, substitutions)
        })
}

fn callable_assignable_score(
    params: &[Param],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    substitutions: Option<&HashMap<String, JavaType>>,
) -> Option<u32> {
    let param_types = params
        .iter()
        .map(|param| {
            substitutions
                .map(|substitutions| substitute_method_type_variables(&param.ty, substitutions))
                .unwrap_or_else(|| param.ty.clone())
        })
        .collect::<Vec<_>>();
    callable_match_score(params, &param_types, arg_types, symbols, external_facts)
}

fn callable_match_score(
    params: &[Param],
    param_types: &[JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if !params.last().is_some_and(|param| param.is_varargs) {
        return overload_match_score(
            &param_types.iter().collect::<Vec<_>>(),
            arg_types,
            symbols,
            external_facts,
        );
    }

    if arg_types.len() < params.len().saturating_sub(1) {
        return None;
    }

    if params.len() == arg_types.len() {
        let fixed_score = overload_match_score(
            &param_types.iter().collect::<Vec<_>>(),
            arg_types,
            symbols,
            external_facts,
        );
        if fixed_score.is_some() {
            return fixed_score;
        }
    }

    let fixed_count = params.len().saturating_sub(1);
    let fixed_score = overload_match_score(
        &param_types[..fixed_count].iter().collect::<Vec<_>>(),
        &arg_types[..fixed_count],
        symbols,
        external_facts,
    )?;
    let JavaType::Array(vararg_element) = &param_types[fixed_count] else {
        return None;
    };
    let expanded_score = arg_types[fixed_count..]
        .iter()
        .map(|arg_ty| java_type_match_score(arg_ty, vararg_element, symbols, external_facts))
        .sum::<Option<u32>>()?;

    Some(fixed_score + expanded_score + 5)
}

pub fn overload_applicability_report(
    params: &[Param],
    arg_types: &[JavaType],
    source_symbols: &SourceSymbols,
) -> OverloadApplicabilityReport {
    let external_facts = FactSet::default();
    let param_types = params
        .iter()
        .map(|param| param.ty.clone())
        .collect::<Vec<_>>();
    callable_applicability_report(
        params,
        &param_types,
        arg_types,
        &source_symbols.symbols,
        &external_facts,
    )
}

fn callable_applicability_report(
    params: &[Param],
    param_types: &[JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> OverloadApplicabilityReport {
    invocation::report(params, param_types, arg_types, symbols, external_facts)
}

fn java_coercion_evidence_for_params(
    params: &[Param],
    param_types: &[JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Vec<JavaCoercionEvidence> {
    callable_applicability_report(params, param_types, arg_types, symbols, external_facts)
        .arguments
        .into_iter()
        .map(|argument| JavaCoercionEvidence {
            arg_index: argument.arg_index,
            actual: argument.actual,
            target: argument.target,
            kind: java_coercion_kind_from_overload_conversion(argument.conversion),
        })
        .collect()
}

fn java_coercion_kind_from_overload_conversion(
    conversion: OverloadArgumentConversion,
) -> JavaCoercionKind {
    match conversion {
        OverloadArgumentConversion::Exact => JavaCoercionKind::Identity,
        OverloadArgumentConversion::PrimitiveWidening => JavaCoercionKind::PrimitiveWidening,
        OverloadArgumentConversion::Boxing => JavaCoercionKind::Boxing,
        OverloadArgumentConversion::Unboxing => JavaCoercionKind::Unboxing,
        OverloadArgumentConversion::BoxingWidening => JavaCoercionKind::BoxingWidening,
        OverloadArgumentConversion::ReferenceWidening => JavaCoercionKind::ReferenceWidening,
        OverloadArgumentConversion::GenericInference => JavaCoercionKind::GenericInference,
        OverloadArgumentConversion::NullToReference => JavaCoercionKind::NullToReference,
        OverloadArgumentConversion::LambdaToFunctionalInterface => {
            JavaCoercionKind::LambdaAdaptation
        }
        OverloadArgumentConversion::MethodReferenceToFunctionalInterface => {
            JavaCoercionKind::MethodReferenceAdaptation
        }
        OverloadArgumentConversion::UnknownFallback => JavaCoercionKind::UnknownFallback,
    }
}

fn overload_match_score(
    params: &[&JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if params.len() != arg_types.len() {
        return None;
    }
    params
        .iter()
        .zip(arg_types)
        .map(|(param, arg_ty)| java_type_match_score(arg_ty, param, symbols, external_facts))
        .sum()
}

// A source declaration's canonical, binary and emitted aliases share the
// ProgramSymbols owner key. External alias expansion is never source identity.
fn same_resolved_nominal_owner(actual: &str, target: &str, symbols: &ProgramSymbols) -> bool {
    let actual_source = symbols.source_type_kind(actual).is_some();
    let target_source = symbols.source_type_kind(target).is_some();
    if actual_source || target_source {
        return actual_source && target_source
            && symbols.source_type_name(actual) == symbols.source_type_name(target);
    }
    crate::facts::external_type_name_matches(actual, target)
}

// Explicit adapter overrides may describe a source owner. ProgramSymbols
// provides its alias identity when available. A capability-only endpoint has
// no declaration alias receipt, so preserve exact spelling instead of using
// the broad external alias index to equate two different source owners.
fn explicit_adapter_endpoint_matches(
    actual: &str, declared: &str, symbols: &ProgramSymbols, facts: &FactSet,
) -> bool {
    if symbols.source_type_kind(actual).is_some() || symbols.source_type_kind(declared).is_some() {
        return same_resolved_nominal_owner(actual, declared, symbols);
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if effective.has_parsed_source_type_capability_for_name(actual)
        || effective.has_parsed_source_type_capability_for_name(declared) {
        return actual == declared;
    }
    crate::facts::external_type_name_matches(actual, declared)
}

fn allows_native_owner(name: &str, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    symbols.source_type_kind(name).is_none()
        && crate::effective_facts::EffectiveFacts::new(facts)
            .allows_platform_hierarchy_fallback(name)
}

fn native_boxed_primitive_type(name: &str, symbols: &ProgramSymbols, facts: &FactSet) -> Option<PrimitiveType> {
    allows_native_owner(name, symbols, facts)
        .then(|| crate::stdlib::boxed_primitive_type(name.strip_prefix("java.lang.").unwrap_or(name)))
        .flatten()
}

fn native_subtype_matches(actual: &str, target: &str, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    allows_native_owner(actual, symbols, facts) && allows_native_owner(target, symbols, facts)
        && crate::stdlib::is_known_java_subtype(actual, target)
}

fn native_object_target(name: &str, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    matches!(name, "Object" | "java.lang.Object") && allows_native_owner(name, symbols, facts)
}

fn java_type_applicability(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Result<(OverloadArgumentConversion, u32), OverloadRejectionReason> {
    let actual_java = actual.clone();
    let target_java = target.clone();
    if actual == target || crate::native_jdk_string::same_default_backend_owner(actual, target, &crate::effective_facts::EffectiveFacts::new(external_facts)) {
        return Ok((OverloadArgumentConversion::Exact, 0));
    }
    if array_reference_widens_to(actual, target, symbols, external_facts) {
        return Ok((OverloadArgumentConversion::ReferenceWidening, 60));
    }
    match (actual, target) {
        (
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
            JavaType::Named { name: target, .. },
        ) if actual_args.is_empty() && symbols.source_type_kind(actual_name).is_none() && is_method_type_variable(actual_name, None) => {
            let score = if crate::stdlib::is_known_structural_reference_target(target) {
                45
            } else {
                55
            };
            Ok((OverloadArgumentConversion::GenericInference, score))
        }
        (_, JavaType::Named { name, args })
            if args.is_empty() && symbols.source_type_kind(name).is_none() && is_method_type_variable(name, None) =>
        {
            Ok((
                OverloadArgumentConversion::GenericInference,
                if matches!(actual, JavaType::Primitive(_)) {
                    65
                } else {
                    40
                },
            ))
        }
        (JavaType::Primitive(actual), JavaType::Primitive(target)) => {
            primitive_widening_distance(*actual, *target)
                .map(|distance| {
                    (
                        OverloadArgumentConversion::PrimitiveWidening,
                        1 + u32::from(distance),
                    )
                })
                .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java))
        }
        (JavaType::Primitive(actual), JavaType::Named { name: target, .. }) => {
            if native_object_target(target, symbols, external_facts) {
                Ok((OverloadArgumentConversion::BoxingWidening, 70))
            } else if matches!(target.as_str(), "Number" | "java.lang.Number") && allows_native_owner(target, symbols, external_facts) {
                primitive_can_box_to_number(*actual)
                    .then_some((OverloadArgumentConversion::BoxingWidening, 65))
                    .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java))
            } else {
                native_boxed_primitive_type(target, symbols, external_facts)
                    .filter(|target| *actual == *target)
                    .map(|_| (OverloadArgumentConversion::Boxing, 2))
                    .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java))
            }
        }
        (JavaType::Named { name: actual, .. }, JavaType::Primitive(target)) => {
            native_boxed_primitive_type(actual, symbols, external_facts)
                .and_then(|actual| {
                    primitive_widening_distance(actual, *target).map(|distance| {
                        (
                            OverloadArgumentConversion::Unboxing,
                            2 + u32::from(distance),
                        )
                    })
                })
                .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java))
        }
        (JavaType::Named { .. }, JavaType::Named { name, .. }) if native_object_target(name, symbols, external_facts) => {
            Ok((OverloadArgumentConversion::ReferenceWidening, 60))
        }
        (JavaType::String, JavaType::Named { name, .. }) if native_object_target(name, symbols, external_facts) => {
            Ok((OverloadArgumentConversion::ReferenceWidening, 60))
        }
        (JavaType::String, JavaType::Named { name, .. }) => {
            native_subtype_matches("java.lang.String", name, symbols, external_facts)
                .then_some((OverloadArgumentConversion::ReferenceWidening, 10))
                .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java))
        }
        (JavaType::Array(actual_inner), JavaType::Array(target_inner)) => {
            if !array_component_conversion_allowed(actual_inner, target_inner) {
                return Err(argument_type_mismatch(&actual_java, &target_java));
            }
            java_type_applicability(actual_inner, target_inner, symbols, external_facts)
                .map(|(conversion, score)| (conversion, score + 1))
                .map_err(|_| argument_type_mismatch(&actual_java, &target_java))
        }
        (
            JavaType::Named {
                name: actual,
                args: actual_args,
            },
            JavaType::Named {
                name: target,
                args: target_args,
            },
        ) => named_reference_match_score(
            actual,
            actual_args,
            target,
            target_args,
            symbols,
            external_facts,
        )
        .map(|score| (OverloadArgumentConversion::ReferenceWidening, score))
        .ok_or_else(|| argument_type_mismatch(&actual_java, &target_java)),
        (JavaType::Unknown(name), _) if name == "null" => {
            if matches!(target, JavaType::Primitive(_)) {
                Err(OverloadRejectionReason::NullToPrimitive {
                    arg_index: 0,
                    target: target_java.clone(),
                })
            } else {
                Ok((OverloadArgumentConversion::NullToReference, 30))
            }
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. }) if name == "lambda" => {
            symbols
                .is_functional_interface_type(target)
                .then_some((OverloadArgumentConversion::LambdaToFunctionalInterface, 20))
                .ok_or_else(
                    || OverloadRejectionReason::LambdaTargetNotFunctionalInterface {
                        arg_index: 0,
                        target: target_java.clone(),
                    },
                )
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. })
            if name == "method_reference" =>
        {
            symbols
                .is_functional_interface_type(target)
                .then_some((
                    OverloadArgumentConversion::MethodReferenceToFunctionalInterface,
                    20,
                ))
                .ok_or_else(|| {
                    OverloadRejectionReason::MethodReferenceTargetNotFunctionalInterface {
                        arg_index: 0,
                        target: target_java.clone(),
                    }
                })
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. })
            if unknown_collection_factory_matches_target(name, target) =>
        {
            Ok((OverloadArgumentConversion::UnknownFallback, 25))
        }
        (JavaType::Unknown(_), JavaType::Void) => {
            Err(argument_type_mismatch(&actual_java, &target_java))
        }
        (JavaType::Unknown(_), JavaType::Primitive(_)) => {
            Ok((OverloadArgumentConversion::UnknownFallback, 95))
        }
        (JavaType::Unknown(_), _) => Ok((OverloadArgumentConversion::UnknownFallback, 80)),
        _ => Err(argument_type_mismatch(&actual_java, &target_java)),
    }
}

fn argument_type_mismatch(actual: &JavaType, target: &JavaType) -> OverloadRejectionReason {
    OverloadRejectionReason::ArgumentTypeMismatch {
        arg_index: 0,
        actual: actual.clone(),
        target: target.clone(),
    }
}

fn fixed_arity_applicability_report(
    param_types: &[JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> OverloadApplicabilityReport {
    fixed_arity_prefix_applicability_report(
        param_types,
        arg_types,
        symbols,
        external_facts,
        OverloadApplicabilityMode::FixedArity,
    )
}

fn fixed_arity_prefix_applicability_report(
    param_types: &[JavaType],
    arg_types: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
    mode: OverloadApplicabilityMode,
) -> OverloadApplicabilityReport {
    if param_types.len() != arg_types.len() {
        return OverloadApplicabilityReport {
            phase: None,
            mode: None,
            score: None,
            arguments: Vec::new(),
            rejections: vec![OverloadRejectionReason::ArityMismatch {
                expected: param_types.len(),
                actual: arg_types.len(),
                varargs: mode == OverloadApplicabilityMode::VariableArity,
            }],
        };
    }
    let mut report = OverloadApplicabilityReport {
        phase: None,
        mode: Some(mode),
        score: None,
        arguments: Vec::new(),
        rejections: Vec::new(),
    };
    for (arg_index, (target, actual)) in param_types.iter().zip(arg_types).enumerate() {
        push_argument_applicability(
            &mut report,
            arg_index,
            actual,
            target,
            symbols,
            external_facts,
        );
    }
    if report.rejections.is_empty() {
        report.score = Some(report.arguments.iter().map(|arg| arg.score).sum());
    }
    report
}

fn push_argument_applicability(
    report: &mut OverloadApplicabilityReport,
    arg_index: usize,
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) {
    match java_type_applicability(actual, target, symbols, external_facts) {
        Ok((conversion, score)) => report.arguments.push(OverloadArgumentApplicability {
            arg_index,
            actual: actual.clone(),
            target: target.clone(),
            conversion,
            score,
        }),
        Err(reason) => report.rejections.push(reason.with_arg_index(arg_index)),
    }
}

impl OverloadRejectionReason {
    fn with_arg_index(self, arg_index: usize) -> Self {
        match self {
            OverloadRejectionReason::ArgumentTypeMismatch { actual, target, .. } => {
                OverloadRejectionReason::ArgumentTypeMismatch {
                    arg_index,
                    actual,
                    target,
                }
            }
            OverloadRejectionReason::NullToPrimitive { target, .. } => {
                OverloadRejectionReason::NullToPrimitive { arg_index, target }
            }
            OverloadRejectionReason::LambdaTargetNotFunctionalInterface { target, .. } => {
                OverloadRejectionReason::LambdaTargetNotFunctionalInterface { arg_index, target }
            }
            OverloadRejectionReason::MethodReferenceTargetNotFunctionalInterface {
                target, ..
            } => OverloadRejectionReason::MethodReferenceTargetNotFunctionalInterface {
                arg_index,
                target,
            },
            other => other,
        }
    }
}

// Array covariance is a reference conversion. It neither boxes nor widens
// primitive elements: int[] is an Object, but is not Object[] or long[].
fn array_component_conversion_allowed(actual: &JavaType, target: &JavaType) -> bool {
    actual == target
        || (!matches!(actual, JavaType::Primitive(_)) && !matches!(target, JavaType::Primitive(_)))
}

fn array_reference_widens_to(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> bool {
    matches!(actual, JavaType::Array(_))
        && matches!(target, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "Object" | "java.lang.Object" | "Cloneable" | "java.lang.Cloneable" | "Serializable" | "java.io.Serializable")
            && allows_native_owner(name, symbols, external_facts))
}

fn java_type_match_score(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if actual == target || crate::native_jdk_string::same_default_backend_owner(actual, target, &crate::effective_facts::EffectiveFacts::new(external_facts)) {
        return Some(0);
    }
    if array_reference_widens_to(actual, target, symbols, external_facts) {
        return Some(60);
    }
    // Fixed JDK Comparable<Self> supertypes have no type arguments on the
    // concrete class itself. Project the self argument before checking the
    // interface's invariant/wildcard arguments; nominal acceptance alone
    // would incorrectly accept String as Comparable<Integer>.
    if let JavaType::Named { name, args } = target
        && matches!(name.as_str(), "Comparable" | "java.lang.Comparable")
        && symbols.source_type_kind(name).is_none()
        && match actual {
            JavaType::String => true,
            JavaType::Named { name, args } => {
                args.is_empty()
                    && symbols.source_type_kind(name).is_none()
                    && crate::stdlib::is_known_self_comparable_type(name)
            }
            _ => false,
        }
    {
        return generic_arguments_match_score(
            std::slice::from_ref(actual),
            args,
            symbols,
            external_facts,
        )
        .map(|score| 10 + score);
    }
    match (actual, target) {
        (
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
            JavaType::Named { name: target, .. },
        ) if actual_args.is_empty() && symbols.source_type_kind(actual_name).is_none() && is_method_type_variable(actual_name, None) => {
            if crate::stdlib::is_known_structural_reference_target(target) {
                Some(45)
            } else {
                Some(55)
            }
        }
        (_, JavaType::Named { name, args })
            if args.is_empty() && symbols.source_type_kind(name).is_none() && is_method_type_variable(name, None) =>
        {
            Some(if matches!(actual, JavaType::Primitive(_)) {
                65
            } else {
                40
            })
        }
        (JavaType::Primitive(actual), JavaType::Primitive(target)) => {
            primitive_widening_distance(*actual, *target).map(|distance| 1 + u32::from(distance))
        }
        (JavaType::Primitive(actual), JavaType::Named { name: target, .. }) => {
            if native_object_target(target, symbols, external_facts) {
                Some(70)
            } else if matches!(target.as_str(), "Number" | "java.lang.Number") && allows_native_owner(target, symbols, external_facts) {
                primitive_can_box_to_number(*actual).then_some(65)
            } else {
                native_boxed_primitive_type(target, symbols, external_facts)
                    .filter(|target| *actual == *target)
                    .map(|_| 2)
            }
        }
        (JavaType::Named { name: actual, .. }, JavaType::Primitive(target)) => {
            native_boxed_primitive_type(actual, symbols, external_facts).and_then(|actual| {
                primitive_widening_distance(actual, *target).map(|distance| 2 + u32::from(distance))
            })
        }
        (JavaType::Named { .. }, JavaType::Named { name, .. }) if native_object_target(name, symbols, external_facts) => Some(60),
        (JavaType::String, JavaType::Named { name, .. }) if native_object_target(name, symbols, external_facts) => Some(60),
        (JavaType::String, JavaType::Named { name, .. }) => {
            native_subtype_matches("java.lang.String", name, symbols, external_facts).then_some(10)
        }
        (JavaType::Array(actual_inner), JavaType::Array(target_inner)) => {
            if !array_component_conversion_allowed(actual_inner, target_inner) {
                return None;
            }
            java_type_match_score(actual_inner, target_inner, symbols, external_facts)
                .map(|score| score + 1)
        }
        (
            JavaType::Named {
                name: actual,
                args: actual_args,
            },
            JavaType::Named {
                name: target,
                args: target_args,
            },
        ) => named_reference_match_score(
            actual,
            actual_args,
            target,
            target_args,
            symbols,
            external_facts,
        ),
        (JavaType::Unknown(name), _) if name == "null" => {
            (!matches!(target, JavaType::Primitive(_))).then_some(30)
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. }) if name == "lambda" => {
            symbols.is_functional_interface_type(target).then_some(20)
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. })
            if name == "method_reference" =>
        {
            symbols.is_functional_interface_type(target).then_some(20)
        }
        (JavaType::Unknown(name), JavaType::Named { name: target, .. })
            if unknown_collection_factory_matches_target(name, target) =>
        {
            Some(25)
        }
        (JavaType::Unknown(_), JavaType::Void) => None,
        (JavaType::Unknown(_), JavaType::Primitive(_)) => Some(95),
        (JavaType::Unknown(_), _) => Some(80),
        _ => None,
    }
}

fn unknown_collection_factory_matches_target(name: &str, target: &str) -> bool {
    matches!(
        (name, target),
        ("emptyList", "List" | "Collection" | "Iterable")
            | ("emptySet", "Set" | "Collection" | "Iterable")
            | ("emptyMap", "Map")
    )
}

fn java_type_assignable(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> bool {
    java_type_match_score(actual, target, symbols, external_facts).is_some()
}

fn named_reference_match_score(
    actual: &str,
    actual_args: &[JavaType],
    target: &str,
    target_args: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if actual == target || (symbols.source_type_kind(actual).is_some()
        && same_resolved_nominal_owner(actual, target, symbols)) {
        return generic_arguments_match_score(actual_args, target_args, symbols, external_facts);
    }

    if same_resolved_nominal_owner(actual, target, symbols) {
        return generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
            .map(|score| score + 1);
    }

    if matches!(target, "Enum" | "java.lang.Enum") && allows_native_owner(target, symbols, external_facts) && symbols.is_source_enum_type(actual) {
        return generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
            .or_else(|| target_args.iter().all(is_unbounded_wildcard).then_some(12));
    }

    if allows_native_owner(actual, symbols, external_facts)
        && allows_native_owner(target, symbols, external_facts)
        && crate::stdlib::is_known_single_arg_generic_supertype(actual, target) {
        return generic_supertype_match_score(actual_args, target_args, symbols, external_facts)
            .map(|score| 10 + score);
    }

    if external_facts.external_conversion_adapter_for(actual, target)
        .is_some_and(|adapter| {
            if adapter.provenance == crate::facts::FactProvenance::UserOverride {
                explicit_adapter_endpoint_matches(actual, &adapter.from_type, symbols, external_facts)
                    && explicit_adapter_endpoint_matches(target, &adapter.to_type, symbols, external_facts)
            } else {
                // Builtin adapter declarations live in their external
                // namespace. Source declarations cannot capture an actual
                // endpoint, nor reinterpret a builtin's short metadata name.
                allows_native_owner(actual, symbols, external_facts)
                    && allows_native_owner(target, symbols, external_facts)
                    && crate::facts::external_type_name_matches(actual, &adapter.from_type)
                    && crate::facts::external_type_name_matches(target, &adapter.to_type)
            }
        })
        || (allows_native_owner(actual, symbols, external_facts)
            && allows_native_owner(target, symbols, external_facts)
            && crate::external_packs::external_conversion_adapter_for(actual, target).is_some())
    {
        return generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
            .map(|score| 20 + score);
    }

    if let Some(distance) = symbols.source_subtype_distance(actual, target, external_facts) {
        // Compare the arguments of the implemented supertype, not the
        // subclass's binders. For example Factory<E> can implement
        // Producer<Concrete<E>>, and Concrete<E> can in turn implement
        // Product<Observation<E>>. The same substitution machinery already
        // serves scoped applicability checks and inherited member lookup.
        // Keep the existing unchecked raw-type recovery for raw generic owners.
        let raw_owner = actual_args.is_empty()
            && symbols
                .type_params_for(actual)
                .is_some_and(|params| !params.is_empty());
        let projected = (!raw_owner)
            .then(|| {
                symbols.source_supertype_args(
                    &JavaType::Named {
                        name: actual.into(),
                        args: actual_args.to_vec(),
                    },
                    target,
                )
            })
            .flatten();
        return Some(
            10 + distance
                + generic_arguments_match_score(
                    projected.as_deref().unwrap_or(actual_args),
                    target_args,
                    symbols,
                    external_facts,
                )?,
        );
    }

    native_subtype_matches(actual, target, symbols, external_facts).then(|| {
        generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
            .unwrap_or(10)
    })
}

fn generic_supertype_match_score(
    actual_args: &[JavaType],
    target_args: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if target_args.is_empty() {
        return Some(0);
    }
    if actual_args.is_empty() {
        return Some(50);
    }
    generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
}

fn generic_arguments_match_score(
    actual_args: &[JavaType],
    target_args: &[JavaType],
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    match (actual_args, target_args) {
        (_, []) => Some(0),
        ([], targets) if targets.iter().all(is_unbounded_wildcard) => Some(5),
        ([], _) => Some(50),
        (actuals, targets) if actuals.len() == targets.len() => actuals
            .iter()
            .zip(targets)
            .map(|(actual, target)| {
                generic_argument_match_score(actual, target, symbols, external_facts)
            })
            .sum(),
        _ => None,
    }
}

fn generic_argument_match_score(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    external_facts: &FactSet,
) -> Option<u32> {
    if actual == target || crate::native_jdk_string::same_default_backend_owner(
        actual, target, &crate::effective_facts::EffectiveFacts::new(external_facts)) {
        return Some(0);
    }
    match (actual, target) {
        (JavaType::Primitive(actual), JavaType::Named { name: target, .. }) => {
            if native_object_target(target, symbols, external_facts) {
                Some(70)
            } else if matches!(target.as_str(), "Number" | "java.lang.Number") && allows_native_owner(target, symbols, external_facts) {
                primitive_can_box_to_number(*actual).then_some(65)
            } else {
                native_boxed_primitive_type(target, symbols, external_facts)
                    .filter(|target| *actual == *target)
                    .map(|_| 2)
            }
        }
        (JavaType::Named { name: actual, .. }, JavaType::Primitive(target)) => {
            native_boxed_primitive_type(actual, symbols, external_facts).and_then(|actual| {
                primitive_widening_distance(actual, *target).map(|distance| 2 + u32::from(distance))
            })
        }
        (JavaType::Array(actual_inner), JavaType::Array(target_inner)) => {
            if !array_component_conversion_allowed(actual_inner, target_inner) {
                return None;
            }
            generic_argument_match_score(actual_inner, target_inner, symbols, external_facts)
                .map(|score| score + 1)
        }
        (
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
            JavaType::Named {
                name: target_name,
                args: target_args,
            },
        ) if actual_name == target_name => {
            generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
                .map(|score| score + 1)
        }
        (
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
            JavaType::Named {
                name: target_name,
                args: target_args,
            },
        ) if same_resolved_nominal_owner(actual_name, target_name, symbols) => {
            generic_arguments_match_score(actual_args, target_args, symbols, external_facts)
                .map(|score| score + 2)
        }
        (_, JavaType::Named { name, args })
            if args.is_empty() && symbols.source_type_kind(name).is_none() && is_method_type_variable(name, None) =>
        {
            Some(if matches!(actual, JavaType::Primitive(_)) {
                45
            } else {
                20
            })
        }
        (_, JavaType::Wildcard(None)) => Some(5),
        (_, JavaType::Wildcard(Some(WildcardBound::Extends(bound)))) => {
            java_type_match_score(actual, bound, symbols, external_facts).map(|score| 5 + score)
        }
        (_, JavaType::Wildcard(Some(WildcardBound::Super(bound)))) => {
            java_type_match_score(bound, actual, symbols, external_facts).map(|score| 5 + score)
        }
        _ => None,
    }
}

fn is_unbounded_wildcard(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Wildcard(None))
}

fn is_method_type_variable(name: &str, declared_method_type_params: Option<&[String]>) -> bool {
    if let Some(declared) = declared_method_type_params {
        return declared.iter().any(|param| param == name);
    }
    let mut chars = name.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_uppercase())
        && chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
}

/// How far `actual` must widen to reach `target`, for ranking overloads.
///
/// The rank-subtraction form this replaces put `char` beside `short` on one
/// chain, so `char`→`short` and `short`→`char` both scored **distance 0** —
/// an exact match — and `f(short)` tied with `f(char)` for a `char` argument.
/// Neither conversion exists in Java without a cast.
fn primitive_widening_distance(
    actual: crate::java_ir::PrimitiveType,
    target: crate::java_ir::PrimitiveType,
) -> Option<u8> {
    crate::types::primitive_widening_steps(actual, target)
}

fn primitive_can_box_to_number(primitive: crate::java_ir::PrimitiveType) -> bool {
    use crate::java_ir::PrimitiveType::*;
    matches!(primitive, Byte | Short | Int | Long | Float | Double)
}

fn collect_resolved_facts(
    program: &Program,
    symbols: &SourceSymbols,
    external_facts: &FactSet,
) -> FactSet {
    let mut facts = collect_capture_facts(program, symbols, external_facts);
    collect_type_capability_facts(program, &mut facts);
    collect_generic_parameter_variance_facts(program, &mut facts);
    facts
}

fn contains_type_parameter(ty: &JavaType, parameter: &str) -> bool {
    match ty {
        JavaType::Named { name, args } => {
            (name == parameter && args.is_empty())
                || args
                    .iter()
                    .any(|arg| contains_type_parameter(arg, parameter))
        }
        JavaType::Array(element) | JavaType::Nullable(element) => contains_type_parameter(element, parameter),
        JavaType::Intersection(bounds) => bounds
            .iter()
            .any(|bound| contains_type_parameter(bound, parameter)),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
            contains_type_parameter(bound, parameter)
        }
        JavaType::Void | JavaType::Primitive(_) | JavaType::String | JavaType::Wildcard(None) => {
            false
        }
        JavaType::Unknown(name) => name == parameter,
    }
}

fn collect_generic_parameter_variance_facts(program: &Program, facts: &mut FactSet) {
    fn visit(ty: &TypeDecl, facts: &mut FactSet) {
        for (parameter_index, parameter) in ty.type_params.iter().enumerate() {
            let mut consumed = false;
            let mut produced = false;
            for member in &ty.members {
                match member {
                    Member::Field(field) if contains_type_parameter(&field.ty, parameter) => {
                        consumed = true;
                        produced = true;
                    }
                    Member::Method(method) if !method.type_params.contains(parameter) => {
                        produced |= contains_type_parameter(&method.return_type, parameter);
                        consumed |= method
                            .params
                            .iter()
                            .any(|param| contains_type_parameter(&param.ty, parameter));
                    }
                    Member::Constructor(constructor)
                        if !constructor.type_params.contains(parameter) =>
                    {
                        consumed |= constructor
                            .params
                            .iter()
                            .any(|param| contains_type_parameter(&param.ty, parameter));
                    }
                    _ => {}
                }
            }
            facts.generic_parameter_variance_facts.push(
                crate::facts::GenericParameterVarianceFact {
                    type_name: ty.name.clone(),
                    parameter_index,
                    consumed,
                    produced,
                    provenance: crate::facts::FactProvenance::ParsedSource,
                },
            );
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, facts);
            }
        }
    }

    for ty in &program.types {
        visit(ty, facts);
    }
}

fn collect_capture_facts(
    program: &Program,
    symbols: &SourceSymbols,
    external_facts: &FactSet,
) -> FactSet {
    let mut analyzer = CaptureAnalyzer {
        symbols: Some(symbols),
        external_facts: Some(external_facts),
        ..CaptureAnalyzer::default()
    };
    for ty in &program.types {
        analyzer.analyze_top_level_type(ty);
    }
    let mut captures = CaptureFacts {
        owners: analyzer.owners,
        ..CaptureFacts::default()
    };
    crate::outer_field_capture::analyze(program, &mut captures);
    FactSet {
        captures,
        ..FactSet::default()
    }
}

fn collect_type_capability_facts(program: &Program, facts: &mut FactSet) {
    for ty in &program.types {
        collect_type_capability_facts_for_type(ty, facts, &[]);
    }
}

fn collect_field_declaration_facts(program: &Program, facts: &mut FactSet) {
    for ty in &program.types {
        collect_field_declaration_facts_for_type(ty, facts, program.package.as_deref(), None);
    }
}

fn collect_field_declaration_facts_for_type(
    ty: &TypeDecl,
    facts: &mut FactSet,
    package: Option<&str>,
    outer_name: Option<&str>,
) {
    let type_name = package_qualified_source_type_name(ty, package, outer_name);
    let enum_variants = crate::object_model::java_enum_variant_names(ty)
        .into_iter()
        .collect::<HashSet<_>>();
    for member in &ty.members {
        match member {
            Member::Field(field) => {
                let is_static_final = field.modifiers.contains(&Modifier::Static)
                    && field.modifiers.contains(&Modifier::Final);
                let is_enum_variant = ty.kind == TypeKind::Enum
                    && enum_variants.contains(
                        &crate::object_model::rust_enum_variant_name_from_parsed_constant(
                            &field.name,
                        ),
                    );
                facts.external_field_facts.push(ExternalFieldFact {
                    field: FieldKey::named(type_name.clone(), field.name.clone()),
                    field_type: Some(field.ty.clone()),
                    field_kind: if is_enum_variant {
                        ExternalFieldKind::EnumVariant
                    } else if is_static_final {
                        ExternalFieldKind::StaticFinal
                    } else {
                        ExternalFieldKind::Unknown
                    },
                    provenance: FactProvenance::ParsedSource,
                });
            }
            Member::Type(nested) => {
                collect_field_declaration_facts_for_type(nested, facts, package, Some(&type_name))
            }
            _ => {}
        }
    }
}

/// The declared values of every `static final` field that is a Java constant
/// expression.
///
/// Without this the value is simply dropped and the facade emits a
/// `compile_error!` for a constant whose initialiser the translation just
/// parsed — group 3 of
/// [0031](../claude_audits/done/0031-stubbed-constant-census.md). Anything that does
/// not fold is left alone, so the diagnostic still stands wherever the value
/// really is unknown.
///
/// Run over the whole program rather than per type, because a constant may be
/// defined in terms of one owned by another class
/// (`VariantContext.NO_LOG10_PERROR = CommonInfo.NO_LOG10_PERROR`). That is a
/// dependency graph, so it is iterated to a fixpoint instead of assuming
/// declaration order resolves it.
fn collect_static_final_constant_value_facts(program: &Program, facts: &mut FactSet) {
    let declarations = static_final_constant_declarations(program);
    facts.extend_from(constant_value_facts_from_declarations(&declarations));
}

/// Every `static final` field of `program`, paired with its package-qualified
/// owner.
///
/// Exposed so a caller holding several parsed files can pool them: type names
/// are qualified with each file's *own* package, which a merged program no
/// longer knows.
pub(crate) fn static_final_constant_declarations(program: &Program) -> Vec<ConstantDeclaration> {
    let mut declarations = Vec::new();
    for ty in &program.types {
        collect_static_final_constant_declarations(
            ty,
            program.package.as_deref(),
            None,
            &mut declarations,
        );
    }
    declarations
}

/// One `static final` declaration, with what a fold needs to resolve it.
///
/// The package is carried separately rather than recovered from `owner`,
/// because a nested type's owner is `pkg.Outer.Inner` and splitting it would
/// give `pkg.Outer` as the package. Getting that wrong is how a simple-name
/// reference resolves into the wrong package
/// ([0031](../claude_audits/done/0031-stubbed-constant-census.md)).
#[derive(Debug, Clone)]
pub(crate) struct ConstantDeclaration {
    /// Package-qualified owner, e.g. `pkg1.Constants` or `pkg1.Outer.Inner`.
    owner: JavaOwnerKey,
    /// The declaring file's package, if any.
    package: Option<String>,
    field: crate::java_ir::FieldDecl,
}

/// Folds `declarations` to a fixpoint and reports the values that resolve.
pub(crate) fn constant_value_facts_from_declarations(
    declarations: &[ConstantDeclaration],
) -> FactSet {
    let (facts, _) = fold_constant_declarations(declarations);
    facts
}

/// Folds `declarations` and returns both the value facts and the scope they
/// were folded in.
///
/// The scope is what a *later* fold needs in order to resolve a constant owned
/// by another type — `static int[] a = new int[Other.N];`, which is ordinary
/// Java and which a per-owner scope cannot answer
/// ([0039](../claude_audits/done/0039-static-array-fields-lose-their-value-and-their-writes.md)).
pub(crate) fn fold_constant_declarations(
    declarations: &[ConstantDeclaration],
) -> (FactSet, crate::source_constant_values::ConstantScope) {
    let mut facts = FactSet::default();
    let mut scope = crate::source_constant_values::ConstantScope::new();
    let mut folded: std::collections::BTreeMap<
        usize,
        crate::source_constant_values::ConstantValue,
    > = std::collections::BTreeMap::new();
    // Each round can only resolve references to constants folded in an earlier
    // round, so the number of rounds is bounded by the longest chain. Stopping
    // when a round adds nothing is what makes that bound implicit.
    loop {
        let mut progressed = false;
        for (index, declaration) in declarations.iter().enumerate() {
            if folded.contains_key(&index) {
                continue;
            }
            let Some(initializer) = declaration.field.initializer.as_ref() else {
                continue;
            };
            // A type's own constants are visible to it as bare names, and must
            // not leak to any other owner — so they go into a copy of the scope
            // pointed at this declaration.
            let mut owner_scope = scope.clone();
            let mut own = std::collections::BTreeMap::new();
            for (other_index, other) in declarations.iter().enumerate() {
                if other.owner != declaration.owner {
                    continue;
                }
                let Some(value) = folded.get(&other_index) else {
                    continue;
                };
                for alias in [
                    other.field.name.clone(),
                    crate::parser::to_snake_case(&other.field.name),
                ] {
                    own.insert(alias, value.clone());
                }
            }
            owner_scope.focus_on_owner(declaration.package.as_deref(), own);

            let Some(value) =
                crate::source_constant_values::fold_constant_expr(initializer, &owner_scope)
                    .and_then(|value| value.for_assignment(&declaration.field.ty))
            else {
                continue;
            };
            scope.record(
                declaration.owner.as_str(),
                &declaration.field.name,
                value.clone(),
            );
            folded.insert(index, value);
            progressed = true;
        }
        if !progressed {
            break;
        }
    }

    for (index, declaration) in declarations.iter().enumerate() {
        let Some(value) = folded.get(&index) else {
            continue;
        };
        if let Some(rust_value) = value.rust_value_for(&declaration.field.ty) {
            facts
                .external_field_value_facts
                .push(crate::facts::ExternalFieldValueFact {
                    field: FieldKey::named(
                        declaration.owner.as_str(),
                        declaration.field.name.clone(),
                    ),
                    rust_value,
                    provenance: FactProvenance::ParsedSource,
                });
        }
    }
    (facts, scope)
}

fn collect_static_final_constant_declarations(
    ty: &TypeDecl,
    package: Option<&str>,
    outer_name: Option<&str>,
    into: &mut Vec<ConstantDeclaration>,
) {
    let type_name = package_qualified_source_type_name(ty, package, outer_name);
    for member in &ty.members {
        match member {
            Member::Field(field)
                if field.modifiers.contains(&Modifier::Static)
                    && field.modifiers.contains(&Modifier::Final) =>
            {
                into.push(ConstantDeclaration {
                    owner: JavaOwnerKey::resolved_source(type_name.clone()),
                    package: package.map(str::to_string),
                    field: field.clone(),
                });
            }
            Member::Type(nested) => {
                collect_static_final_constant_declarations(nested, package, Some(&type_name), into)
            }
            _ => {}
        }
    }
}

fn package_qualified_source_type_name(
    ty: &TypeDecl,
    package: Option<&str>,
    outer_name: Option<&str>,
) -> String {
    if ty.compiler_anonymous_origin.is_some() { return ty.name.clone(); }
    if ty.name.contains('.') {
        return ty.name.clone();
    }
    if let Some(outer_name) = outer_name {
        return format!("{outer_name}.{}", ty.name);
    }
    match package {
        Some(package) if !package.is_empty() => format!("{package}.{}", ty.name),
        _ => ty.name.clone(),
    }
}

fn collect_type_capability_facts_for_type(
    ty: &TypeDecl,
    facts: &mut FactSet,
    inferred_final_type_names: &[String],
) {
    let object_safety = (ty.kind == TypeKind::Interface).then(|| interface_object_safety_fact(ty));
    let inferred_closed_nested_variants = inferred_closed_nested_variants_for_type(ty);
    let inferred_final = inferred_final_type_names
        .iter()
        .any(|type_name| type_name == &ty.name);
    facts
        .type_capability_overrides
        .push(TypeCapabilityOverride {
            type_name: ty.name.clone(),
            copy: None,
            clone: None,
            string_like: None,
            sequence_like: None,
            implements: ty
                .implements
                .iter()
                .map(|name| crate::parser::parse_hierarchy_type(name))
                .collect(),
            extends: ty
                .extends
                .as_ref()
                .map(|name| crate::parser::parse_hierarchy_type(name)),
            final_type: Some(ty.modifiers.contains(&Modifier::Final) || inferred_final),
            object_safe_trait: object_safety.as_ref().map(|fact| fact.object_safe),
            provenance: FactProvenance::ParsedSource,
        });
    // A real SOURCE binary replacement blocks the exact native owner.
    // Canonical dots alone do not: source `java$lang$String` has canonical
    // spelling java.lang.String but is a different binary declaration.
    if ty.source_names.as_ref().is_some_and(|names|
        names.original_declaration.is_some() && names.binary=="java.lang.String" && names.binary!=ty.name)
    {
        let mut binary_alias=facts.type_capability_overrides.last().expect("source capability just published").clone();
        binary_alias.type_name="java.lang.String".into();
        facts.type_capability_overrides.push(binary_alias);
    }
    if let Some(object_safety) = object_safety {
        facts.object_safety_facts.push(object_safety);
    }
    if (ty.modifiers.contains(&Modifier::Sealed) && !ty.permits.is_empty())
        || !inferred_closed_nested_variants.is_empty()
    {
        facts.closed_hierarchy_facts.push(ClosedHierarchyFact {
            type_name: ty.name.clone(),
            closed: true,
            provenance: if inferred_closed_nested_variants.is_empty() {
                FactProvenance::ParsedSource
            } else {
                FactProvenance::CorpusAnalysis
            },
        });
    }
    if ty.modifiers.contains(&Modifier::Sealed) && !ty.permits.is_empty() {
        facts.sealed_permits_facts.push(SealedPermitsFact {
            type_name: ty.name.clone(),
            permitted_subtypes: ty.permits.clone(),
            provenance: FactProvenance::ParsedSource,
        });
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_type_capability_facts_for_type(nested, facts, &inferred_closed_nested_variants);
        }
    }
    // Local declarations do not have a canonical SOURCE alias. Publish their
    // actual, lexically qualified wire owner, including fieldless classes.
    // The block walker intentionally does not descend into local bodies;
    // recursively collecting that declaration handles its own nested scopes.
    let mut local = |stmt: &Stmt| {
        if let Stmt::LocalType(local) = stmt
            && local.original_declaration.as_ref().is_some_and(|id|
                id.matches_type_declaration(local) && local.name == id.local_wire_name())
            && !facts.type_capability_overrides.iter().any(|row|
                row.type_name == local.name && row.provenance == FactProvenance::ParsedSource)
        { collect_type_capability_facts_for_type(local, facts, &[]); }
    };
    for member in &ty.members {
        match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                if let Some(body) = &method.body { crate::semantic_analysis::walk_block_stmts(body, &mut local); }
            }
            Member::Constructor(ctor) => {
                if let Some(body) = &ctor.body { crate::semantic_analysis::walk_block_stmts(body, &mut local); }
            }
            _ => {}
        }
    }
    for block in &ty.static_init_blocks { crate::semantic_analysis::walk_block_stmts(&block.block, &mut local); }
    crate::semantic_analysis::walk_type_exprs(ty, &mut |expr| {
        if let Expr::Lambda { body: LambdaBody::Block(block), .. } = expr {
            crate::semantic_analysis::walk_block_stmts(block, &mut local);
        }
    });
}

fn inferred_closed_nested_variants_for_type(ty: &TypeDecl) -> Vec<String> {
    if ty.kind != TypeKind::Class || !ty.modifiers.contains(&Modifier::Abstract) {
        return Vec::new();
    }
    let variants = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Type(nested)
                if nested.kind == TypeKind::Class
                    && !nested.modifiers.contains(&Modifier::Abstract)
                    && nested_extends_type(nested, &ty.name)
                    && constructors_are_not_publicly_extensible(nested) =>
            {
                Some(nested.name.clone())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    if variants.is_empty() {
        return Vec::new();
    }
    let all_direct_nested_subclasses_are_variants = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Type(nested) if nested_extends_type(nested, &ty.name) => Some(nested),
            _ => None,
        })
        .all(|nested| variants.iter().any(|variant| variant == &nested.name));
    all_direct_nested_subclasses_are_variants
        .then_some(variants)
        .unwrap_or_default()
}

fn nested_extends_type(ty: &TypeDecl, super_name: &str) -> bool {
    ty.extends
        .as_ref()
        .map(|extends| crate::parser::parse_hierarchy_type(extends))
        .as_ref()
        .and_then(java_type_simple_name_option)
        == Some(super_name)
}

fn java_type_simple_name_option(java_ty: &JavaType) -> Option<&str> {
    match java_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            Some(name.rsplit('.').next().unwrap_or(name))
        }
        JavaType::String => Some("String"),
        _ => None,
    }
}

fn constructors_are_not_publicly_extensible(ty: &TypeDecl) -> bool {
    let constructors = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(constructor) => Some(constructor),
            _ => None,
        })
        .collect::<Vec<_>>();
    if constructors.is_empty() {
        return !ty.modifiers.contains(&Modifier::Public)
            && !ty.modifiers.contains(&Modifier::Protected);
    }
    constructors.iter().all(|constructor| {
        !constructor.modifiers.contains(&Modifier::Public)
            && !constructor.modifiers.contains(&Modifier::Protected)
    })
}

fn interface_object_safety_fact(ty: &TypeDecl) -> ObjectSafetyFact {
    let mut violations = Vec::new();
    collect_interface_object_safety_violations(ty, &mut violations);
    ObjectSafetyFact {
        type_name: ty.name.clone(),
        object_safe: violations.is_empty(),
        violations,
        provenance: FactProvenance::ParsedSource,
    }
}

fn collect_interface_object_safety_violations(
    ty: &TypeDecl,
    violations: &mut Vec<ObjectSafetyViolation>,
) {
    for member in &ty.members {
        match member {
            // A named Java interface is a reference value, including when it
            // names the enclosing interface. Its Rust carrier is a boxed or
            // shared trait object, never Rust's unsized `Self`. Generic
            // methods have their separate `Self: Sized` signature boundary.
            Member::Method(_) => {}
            Member::Type(_) => {}
            Member::InstanceInitializer(_) | Member::Unsupported { .. } => violations.push(ObjectSafetyViolation::UnsupportedMember),
            Member::Field(_) => {}
            Member::Constructor(_) => violations.push(ObjectSafetyViolation::ConstructorMember),
        }
    }
}

/// Scope capture discovery to one callable, retaining its declaration IDs.
pub(crate) fn captures_in_callable(params: &[Param], body: &Block) -> Vec<Capture> {
    let mut analyzer = CaptureAnalyzer::default();
    let mut context = CaptureContext {
        type_name: String::new(),
        enclosing_receivers: Vec::new(),
        receiver_type: None,
        receiver_fields: HashSet::new(),
        capturing_receiver: false,
        method_name: None,
        return_type: None,
        fields: HashMap::new(),
        outer_field_owners: HashMap::new(),
        scopes: vec![method_param_frame(params, false)],
        mutated_names: mutated_names_in_block(body),
    };
    analyzer.analyze_block(body, &mut context, None);
    analyzer
        .owners
        .into_iter()
        .flat_map(|owner| owner.captures)
        .collect()
}

/// Reuse lexical capture analysis for lowering, including nested closures,
/// and retain only declarations visible at this closure's creation boundary.
pub(crate) fn captures_for_lambda<'a>(
    params: &[crate::java_ir::LambdaParam],
    body: &LambdaBody,
    bindings: impl Iterator<Item = (&'a str, &'a JavaType, crate::binding_id::BindingId)>,
) -> Vec<Capture> {
    let symbols = bindings
        .map(|(name, ty, binding)| {
            (
                name.to_string(),
                ScopeSymbol {
                    binding: Some(binding),
                    ty: ty.clone(),
                    source: CaptureSource::Local,
                },
            )
        })
        .collect::<HashMap<_, _>>();
    if symbols.is_empty() {
        return Vec::new();
    }
    let outer_ids = symbols
        .values()
        .filter_map(|symbol| symbol.binding.clone())
        .collect::<HashSet<_>>();
    let context = CaptureContext {
        type_name: String::new(),
        enclosing_receivers: Vec::new(),
        receiver_type: None,
        receiver_fields: HashSet::new(),
        capturing_receiver: false,
        method_name: None,
        return_type: None,
        fields: HashMap::new(),
        outer_field_owners: HashMap::new(),
        scopes: vec![ScopeFrame {
            symbols,
            capturable: true,
        }],
        mutated_names: HashSet::new(),
    };
    let mut analyzer = CaptureAnalyzer::default();
    analyzer.analyze_lambda(params, body, &context);
    let mut captures = analyzer
        .owners
        .into_iter()
        .flat_map(|owner| owner.captures)
        .filter(|capture| {
            capture
                .binding
                .as_ref()
                .is_some_and(|binding| outer_ids.contains(binding))
        })
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    captures.retain(|capture| seen.insert(capture.binding.clone()));
    captures
}

// Original SOURCE invocation targets are per actual argument. Formal array
// slots cannot identify expanded varargs lambdas, and absent receipts grant no
// new capture-domain authority.
fn selected_call_capture_target(call: &ResolvedCall, index: usize, actual_count: usize) -> Option<&JavaType> {
    let receipt=call.invocation.as_deref()?;
    (call.invocation_is_consistent() && receipt.argument_targets.len()==actual_count)
        .then(||receipt.argument_targets.get(index)).flatten()
}
fn selected_constructor_capture_target(call: &crate::java_ir::ResolvedConstructor, index: usize, actual_count: usize) -> Option<&JavaType> {
    let receipt=call.invocation.as_deref()?;
    (call.invocation_is_consistent() && receipt.argument_targets.len()==actual_count)
        .then(||receipt.argument_targets.get(index)).flatten()
}

#[derive(Debug, Default)]
struct CaptureAnalyzer<'a> {
    next_id: usize,
    owners: Vec<CaptureOwner>,
    symbols: Option<&'a SourceSymbols>,
    external_facts: Option<&'a FactSet>,
    anonymous_receivers: Vec<Option<(JavaType, Vec<MethodDecl>)>>,
}

#[derive(Debug, Clone)]
struct ScopeFrame {
    symbols: HashMap<String, ScopeSymbol>,
    capturable: bool,
}

#[derive(Debug, Clone)]
struct ScopeSymbol {
    binding: Option<crate::binding_id::BindingId>,
    ty: JavaType,
    source: CaptureSource,
}

#[derive(Debug, Clone)]
struct CaptureContext {
    type_name: String,
    enclosing_receivers: Vec<JavaType>,
    receiver_type: Option<JavaType>,
    receiver_fields: HashSet<String>,
    capturing_receiver: bool,
    method_name: Option<String>,
    return_type: Option<JavaType>,
    fields: HashMap<String, JavaType>,
    outer_field_owners: HashMap<String, String>,
    scopes: Vec<ScopeFrame>,
    mutated_names: HashSet<String>,
}

impl CaptureAnalyzer<'_> {
    fn analyze_top_level_type(&mut self, ty: &TypeDecl) {
        self.analyze_type_members(ty, &[]);
    }

    fn analyze_type_members(&mut self, ty: &TypeDecl, enclosing_types: &[&TypeDecl]) {
        let fields = field_types(ty);
        let outer_field_owners = enclosing_instance_field_owners(enclosing_types);

        for member in &ty.members {
            match member {
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: enclosing_types
                                .iter()
                                .map(|ty| capture_receiver_type(ty))
                                .collect(),
                            receiver_type: (!method.modifiers.contains(&Modifier::Static))
                                .then(|| capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: Some(method.name.clone()),
                            return_type: Some(method.return_type.clone()),
                            fields: fields.clone(),
                            outer_field_owners: outer_field_owners.clone(),
                            scopes: vec![method_param_frame(&method.params, false)],
                            mutated_names: mutated_names_in_block(body),
                        };
                        self.analyze_block(body, &mut ctx, None);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(body) = &ctor.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: enclosing_types
                                .iter()
                                .map(|ty| capture_receiver_type(ty))
                                .collect(),
                            receiver_type: Some(capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: None,
                            return_type: None,
                            fields: fields.clone(),
                            outer_field_owners: outer_field_owners.clone(),
                            scopes: vec![method_param_frame(&ctor.params, false)],
                            mutated_names: mutated_names_in_block(body),
                        };
                        self.analyze_block(body, &mut ctx, None);
                    }
                }
                // A `static` nested class has no enclosing instance, so nothing
                // in it can capture one. Analysing it as an inner class made an
                // unqualified reference to an outer *static* lower to
                // `self.__outer.borrow().field`
                // ([0037](../claude_audits/done/0037-nested-class-outer-static-read-is-capture.md)).
                // Member interfaces, enums, and records are implicitly static
                // in Java.  Only a non-static member class has an enclosing
                // instance to capture.
                Member::Type(inner) if inner.has_enclosing_instance_in(ty.kind) => {
                    let mut inner_enclosing_types = enclosing_types.to_vec();
                    inner_enclosing_types.push(ty);
                    self.analyze_inner_type(inner, ty, &inner_enclosing_types)
                }
                Member::Type(inner) => self.analyze_type_members(inner, &[]),
                _ => {}
            }
        }
    }

    fn analyze_inner_type(
        &mut self,
        inner: &TypeDecl,
        outer: &TypeDecl,
        enclosing_types: &[&TypeDecl],
    ) {
        let mut captures = Vec::new();
        self.analyze_type_members_for_owner(inner, enclosing_types, &mut captures);
        // Every non-static member class has an enclosing-instance association,
        // even if its own body does not presently read that instance.  Keeping
        // the handle is required when a nested member class later captures an
        // ancestor of this class.
        if !captures
            .iter()
            .any(|capture| capture.source == CaptureSource::OuterThis)
            && let Some(outer) = enclosing_types.last()
        {
            captures.push(Capture {
                binding: None,
                name: outer.name.clone(),
                source: CaptureSource::OuterThis,
                ty: JavaType::Named {
                    name: outer.name.clone(),
                    args: Vec::new(),
                },
                effectively_final: true,
                mutable_after_capture: false,
            });
        }
        let id = self.next_node_id();
        self.push_owner(CaptureOwner {
            id,
            kind: CaptureOwnerKind::InnerClass,
            name: Some(inner.name.clone()),
            target_type: Some(JavaType::Named {
                name: inner.name.clone(),
                args: Vec::new(),
            }),
            origin: CaptureOrigin::Type {
                type_name: outer.name.clone(),
            },
            captures,
        });
        self.analyze_type_members(inner, enclosing_types);
    }

    fn analyze_type_members_for_owner(
        &mut self,
        ty: &TypeDecl,
        enclosing_types: &[&TypeDecl],
        captures: &mut Vec<Capture>,
    ) {
        let fields = field_types(ty);
        let outer_field_owners = enclosing_instance_field_owners(enclosing_types);

        for member in &ty.members {
            match member {
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: enclosing_types
                                .iter()
                                .map(|ty| capture_receiver_type(ty))
                                .collect(),
                            receiver_type: (!method.modifiers.contains(&Modifier::Static))
                                .then(|| capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: Some(method.name.clone()),
                            return_type: Some(method.return_type.clone()),
                            fields: fields.clone(),
                            outer_field_owners: outer_field_owners.clone(),
                            scopes: vec![method_param_frame(&method.params, false)],
                            mutated_names: mutated_names_in_block(body),
                        };
                        self.collect_block_captures(body, &mut ctx, captures);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(body) = &ctor.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: enclosing_types
                                .iter()
                                .map(|ty| capture_receiver_type(ty))
                                .collect(),
                            receiver_type: Some(capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: None,
                            return_type: None,
                            fields: fields.clone(),
                            outer_field_owners: outer_field_owners.clone(),
                            scopes: vec![method_param_frame(&ctor.params, false)],
                            mutated_names: mutated_names_in_block(body),
                        };
                        self.collect_block_captures(body, &mut ctx, captures);
                    }
                }
                _ => {}
            }
        }
    }

    fn analyze_block(
        &mut self, block: &Block, ctx: &mut CaptureContext,
        captures: Option<&mut Vec<Capture>>,
    ) {
        self.analyze_statements(&block.statements,ctx,captures);
    }

    fn analyze_statements(
        &mut self, statements: &[Stmt], ctx: &mut CaptureContext,
        mut captures: Option<&mut Vec<Capture>>,
    ) {
        for stmt in statements {
            if let Some(captures)=captures.as_deref_mut() {
                self.collect_stmt_captures(stmt,ctx,captures);
            } else {
                self.analyze_stmt(stmt,ctx);
            }
            // A declaration is visible after its initializer, in this scope.
            if let Stmt::VarDecl { ty,name,binding,.. }=stmt {
                add_symbol(ctx,name,ty.clone(),CaptureSource::Local,false,binding.clone());
            }
        }
    }

    fn nested_capture_scope(ctx:&CaptureContext)->CaptureContext {
        let mut nested=ctx.clone();
        nested.scopes.push(ScopeFrame { symbols:HashMap::new(),capturable:false });
        nested
    }

    fn analyze_stmt(&mut self,stmt:&Stmt,ctx:&mut CaptureContext) {
        self.analyze_stmt_with_captures(stmt,ctx,None);
    }

    fn analyze_capture_operand(
        &mut self,expr:&Expr,ctx:&mut CaptureContext,captures:Option<&mut Vec<Capture>>,
        target:Option<&JavaType>,
    ) {
        match (captures,target) {
            (Some(captures),Some(target))=>self.collect_expr_captures_with_target(expr,ctx,captures,target),
            (Some(captures),None)=>self.collect_expr_captures(expr,ctx,captures),
            (None,Some(target))=>self.analyze_expr_with_target(expr,ctx,target),
            (None,None)=>self.analyze_expr(expr,ctx),
        }
    }

    // Both discovery and enclosing-owner capture collection use this same
    // exhaustive statement walk. Structured children must never discard the
    // current accumulator when they introduce a lexical scope.
    fn analyze_stmt_with_captures(
        &mut self,stmt:&Stmt,ctx:&mut CaptureContext,mut captures:Option<&mut Vec<Capture>>,
    ) {
        match stmt {
            Stmt::VarDecl { ty,initializer,.. }=>{
                if let Some(expr)=initializer {
                    self.analyze_capture_operand(expr,ctx,captures,Some(ty));
                }
            }
            Stmt::Assign { target,value }=>{
                self.analyze_capture_operand(target,ctx,captures.as_deref_mut(),None);
                self.analyze_capture_operand(value,ctx,captures,None);
            }
            Stmt::Return(Some(expr))=>{
                let target=ctx.return_type.clone();
                self.analyze_capture_operand(expr,ctx,captures,target.as_ref());
            }
            Stmt::Expr(expr)|Stmt::Throw(expr)=>self.analyze_capture_operand(expr,ctx,captures,None),
            Stmt::If { condition,then_block,else_block }=>{
                self.analyze_capture_operand(condition,ctx,captures.as_deref_mut(),None);
                self.analyze_block(then_block,&mut Self::nested_capture_scope(ctx),captures.as_deref_mut());
                if let Some(body)=else_block {
                    self.analyze_block(body,&mut Self::nested_capture_scope(ctx),captures);
                }
            }
            Stmt::While { condition,body,.. }|Stmt::DoWhile { condition,body,.. }=>{
                self.analyze_capture_operand(condition,ctx,captures.as_deref_mut(),None);
                self.analyze_block(body,&mut Self::nested_capture_scope(ctx),captures);
            }
            Stmt::For { init,condition,update,body,.. }=>{
                let mut scope=Self::nested_capture_scope(ctx);
                self.analyze_statements(init,&mut scope,captures.as_deref_mut());
                if let Some(expr)=condition {
                    self.analyze_capture_operand(expr,&mut scope,captures.as_deref_mut(),None);
                }
                for expr in update {
                    self.analyze_capture_operand(expr,&mut scope,captures.as_deref_mut(),None);
                }
                self.analyze_block(body,&mut Self::nested_capture_scope(&scope),captures);
            }
            Stmt::EnhancedFor { var_type,var_name,iterable,body,binding,.. }=>{
                // The loop variable is not visible in its iterable expression.
                self.analyze_capture_operand(iterable,ctx,captures.as_deref_mut(),None);
                let mut scope=Self::nested_capture_scope(ctx);
                add_symbol(&mut scope,var_name,var_type.clone(),CaptureSource::Local,false,binding.clone());
                self.analyze_block(body,&mut scope,captures);
            }
            Stmt::Switch { selector,cases }=>{
                self.analyze_capture_operand(selector,ctx,captures.as_deref_mut(),None);
                let mut scope=Self::nested_capture_scope(ctx);
                for case in cases {
                    // Java case labels are constants/enum names, not runtime
                    // reads of same-spelled surrounding values. Retain nested
                    // syntax discovery without manufacturing lexical captures.
                    for label in &case.labels {
                        if let SwitchLabel::Expr(expr)=label { self.analyze_expr(expr,&mut scope); }
                    }
                    // Colon cases share the switch block's declaration scope.
                    self.analyze_statements(&case.statements,&mut scope,captures.as_deref_mut());
                }
            }
            Stmt::Try { resources,body,catches,finally_block }=>{
                let mut scope=Self::nested_capture_scope(ctx);
                self.analyze_statements(resources,&mut scope,captures.as_deref_mut());
                self.analyze_block(body,&mut Self::nested_capture_scope(&scope),captures.as_deref_mut());
                for catch in catches {
                    // Resource declarations are outside catch/finally scope.
                    let mut scope=Self::nested_capture_scope(ctx);
                    let ty=catch.types.first().cloned()
                        .unwrap_or_else(||JavaType::Unknown(catch.source_name.clone()));
                    add_symbol(&mut scope,&catch.name,ty,CaptureSource::Local,false,catch.binding.clone());
                    self.analyze_block(&catch.body,&mut scope,captures.as_deref_mut());
                }
                if let Some(body)=finally_block {
                    self.analyze_block(body,&mut Self::nested_capture_scope(ctx),captures);
                }
            }
            Stmt::LocalType(local)=>self.analyze_local_type(local,ctx),
            Stmt::ConstructorInvocation { args,resolved,.. }=>{
                for (index,arg) in args.iter().enumerate() {
                    let target=resolved.as_ref().and_then(|call|selected_constructor_capture_target(call,index,args.len()));
                    self.analyze_capture_operand(arg,ctx,captures.as_deref_mut(),target);
                }
            }
            Stmt::Block(body)|Stmt::LabeledBlock { body,.. }=>{
                self.analyze_block(body,&mut Self::nested_capture_scope(ctx),captures);
            }
            Stmt::Return(None)|Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
        }
    }

    fn analyze_local_type(&mut self, local: &TypeDecl, ctx: &CaptureContext) {
        let mut captures = Vec::new();
        self.anonymous_receivers.push(None);
        self.analyze_type_with_outer_scopes(local, ctx, &mut captures);
        self.anonymous_receivers.pop();
        let id = self.next_node_id();
        self.push_owner(CaptureOwner {
            id,
            kind: CaptureOwnerKind::LocalClass,
            name: Some(local.name.clone()),
            target_type: Some(JavaType::Named {
                name: local.name.clone(),
                args: Vec::new(),
            }),
            origin: current_origin(ctx),
            captures,
        });
    }

    fn analyze_type_with_outer_scopes(
        &mut self,
        ty: &TypeDecl,
        outer_ctx: &CaptureContext,
        captures: &mut Vec<Capture>,
    ) {
        let fields = field_types(ty);
        for member in &ty.members {
            match member {
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: outer_ctx
                                .enclosing_receivers
                                .iter()
                                .chain(outer_ctx.receiver_type.iter())
                                .cloned()
                                .collect(),
                            receiver_type: (!method.modifiers.contains(&Modifier::Static))
                                .then(|| capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: Some(method.name.clone()),
                            return_type: Some(method.return_type.clone()),
                            fields: fields.clone(),
                            outer_field_owners: outer_ctx
                                .fields
                                .keys()
                                .map(|name| (name.clone(), outer_ctx.type_name.clone()))
                                .collect(),
                            scopes: capturable_outer_scopes(outer_ctx),
                            mutated_names: outer_ctx.mutated_names.clone(),
                        };
                        ctx.scopes.push(method_param_frame(&method.params, false));
                        self.collect_block_captures(body, &mut ctx, captures);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(body) = &ctor.body {
                        let mut ctx = CaptureContext {
                            type_name: ty.name.clone(),
                            enclosing_receivers: outer_ctx
                                .enclosing_receivers
                                .iter()
                                .chain(outer_ctx.receiver_type.iter())
                                .cloned()
                                .collect(),
                            receiver_type: Some(capture_receiver_type(ty)),
                            receiver_fields: instance_field_types(ty).into_keys().collect(),
                            capturing_receiver: false,
                            method_name: None,
                            return_type: None,
                            fields: fields.clone(),
                            outer_field_owners: outer_ctx
                                .fields
                                .keys()
                                .map(|name| (name.clone(), outer_ctx.type_name.clone()))
                                .collect(),
                            scopes: capturable_outer_scopes(outer_ctx),
                            mutated_names: outer_ctx.mutated_names.clone(),
                        };
                        ctx.scopes.push(method_param_frame(&ctor.params, false));
                        self.collect_block_captures(body, &mut ctx, captures);
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_block_captures(
        &mut self,
        block: &Block,
        ctx: &mut CaptureContext,
        captures: &mut Vec<Capture>,
    ) {
        self.analyze_block(block, ctx, Some(captures));
    }

    fn collect_stmt_captures(
        &mut self,stmt:&Stmt,ctx:&mut CaptureContext,captures:&mut Vec<Capture>,
    ) {
        self.analyze_stmt_with_captures(stmt,ctx,Some(captures));
    }

    fn analyze_expr(&mut self, expr: &Expr, ctx: &mut CaptureContext) {
        match expr {
            Expr::Lambda { params, body, ..} => self.analyze_lambda(params, body, ctx),
            Expr::MethodReference {
                target, receiver, ..
            } => self.analyze_method_reference(target, receiver.as_deref(), ctx),
            Expr::New {
                qualifier,
                args,
                body,
                ty,
                resolved,
                ..
            } => {
                if let Some(qualifier) = qualifier {
                    self.analyze_expr(qualifier, ctx);
                }
                for (index,arg) in args.iter().enumerate() {
                    if let Some(target)=resolved.as_ref().and_then(|call|selected_constructor_capture_target(call,index,args.len())) {
                        self.analyze_expr_with_target(arg,ctx,target);
                    } else { self.analyze_expr(arg, ctx); }
                }
                if let Some(members) = body {
                    self.analyze_anonymous_class(ty, members, ctx);
                }
            }
            Expr::FieldAccess(receiver, _, _) => self.analyze_expr(receiver, ctx),
            Expr::ArrayAccess(array, index) => {
                self.analyze_expr(array, ctx);
                self.analyze_expr(index, ctx);
            }
            Expr::Binary { left, right, .. } => {
                self.analyze_expr(left, ctx);
                self.analyze_expr(right, ctx);
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
                self.analyze_expr(expr, ctx);
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.analyze_expr(condition, ctx);
                self.analyze_expr(then_expr, ctx);
                self.analyze_expr(else_expr, ctx);
            }
            Expr::Call { receiver, args, resolved, .. } => {
                if let Some(receiver) = receiver {
                    self.analyze_expr(receiver, ctx);
                }
                for (index,arg) in args.iter().enumerate() {
                    if let Some(target)=resolved.as_ref().and_then(|call|selected_call_capture_target(call,index,args.len())) {
                        self.analyze_expr_with_target(arg,ctx,target);
                    } else { self.analyze_expr(arg, ctx); }
                }
            }
            _ => {}
        }
    }

    fn analyze_expr_with_target(
        &mut self,
        expr: &Expr,
        ctx: &mut CaptureContext,
        target: &JavaType,
    ) {
        match expr {
            Expr::Lambda { params, body, ..} => {
                self.analyze_lambda_with_target(params, body, ctx, Some(target))
            }
            Expr::MethodReference {
                target: receiver,
                receiver: source,
                ..
            } => {
                self.analyze_method_reference_with_target(receiver, source.as_deref(), ctx, Some(target));
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.analyze_expr(condition, ctx);
                self.analyze_expr_with_target(then_expr, ctx, target);
                self.analyze_expr_with_target(else_expr, ctx, target);
            }
            Expr::Cast { ty, expr, .. } => self.analyze_expr_with_target(expr, ctx, ty),
            _ => self.analyze_expr(expr, ctx),
        }
    }

    fn analyze_method_reference(
        &mut self,
        target: &str,
        receiver: Option<&Expr>,
        ctx: &CaptureContext,
    ) {
        self.analyze_method_reference_with_target(target,receiver,ctx,None);
    }

    fn analyze_method_reference_with_target(
        &mut self, target: &str, receiver: Option<&Expr>, ctx: &CaptureContext,
        selected_target: Option<&JavaType>,
    ) {
        // Receiver evaluation belongs to the creator. Reuse its resolved
        // frontend tree, including calls nested in casts and constructor args.
        let fallback = match target {
            "this" | "self" => Expr::This,
            "super" => Expr::Super,
            _ => Expr::Var(target.to_string(), Default::default()),
        };
        let target = receiver.unwrap_or(&fallback);
        let mut reference_ctx = ctx.clone();
        // A bound reference evaluates its target now and retains that value.
        // Only this::method/super::method retain the lexical receiver itself;
        // field::method retains the field value, unlike a deferred lambda
        // which reads the field on each invocation. The enclosing lambda's
        // separate walk still captures this when it evaluates this target.
        reference_ctx.capturing_receiver = matches!(target, Expr::This | Expr::Super);
        reference_ctx.scopes = capturable_outer_scopes(ctx);
        let mut captures = Vec::new();
        self.collect_expr_captures(&target, &mut reference_ctx, &mut captures);
        let field = match &target {
            Expr::Var(name, _) if captures.is_empty() => Some(name),
            Expr::FieldAccess(receiver, field, _) if matches!(receiver.as_ref(), Expr::This) => {
                Some(field)
            }
            _ => None,
        };
        if let Some(field) = field
            && let Some(ty) = ctx.fields.get(field)
        {
            captures.push(Capture {
                binding: None,
                name: field.clone(),
                source: CaptureSource::ThisField,
                ty: ty.clone(),
                effectively_final: true,
                mutable_after_capture: false,
            });
        }
        if captures.is_empty() {
            return;
        }
        // A bound reference captures the receiver value at creation, not a
        // mutable variable cell. Java allows reassignment of that variable.
        for capture in &mut captures {
            capture.effectively_final = true;
            capture.mutable_after_capture = false;
        }
        let id = self.next_node_id();
        self.push_owner(CaptureOwner {
            id,
            kind: CaptureOwnerKind::MethodReference,
            name: None,
            target_type: selected_target.cloned(),
            origin: current_origin(ctx),
            captures,
        });
    }

    fn analyze_lambda(
        &mut self,
        params: &[crate::java_ir::LambdaParam],
        body: &LambdaBody,
        ctx: &CaptureContext,
    ) {
        self.analyze_lambda_with_target(params, body, ctx, None);
    }

    fn analyze_lambda_with_target(
        &mut self,
        params: &[crate::java_ir::LambdaParam],
        body: &LambdaBody,
        ctx: &CaptureContext,
        target: Option<&JavaType>,
    ) {
        let mut lambda_ctx = ctx.clone();
        lambda_ctx.return_type = target.and_then(|ty| {
            let JavaType::Named { name, args } = ty else {
                return None;
            };
            crate::stdlib::functional_interface_shape(name)?.return_type(args)
        });
        lambda_ctx.capturing_receiver = true;
        lambda_ctx.scopes = capturable_outer_scopes(ctx);
        lambda_ctx.scopes.push(lambda_param_frame(params, false));
        let mut captures = Vec::new();
        match body {
            LambdaBody::Expr(expr) => {
                if let Some(target)=lambda_ctx.return_type.clone() {
                    self.collect_expr_captures_with_target(expr, &mut lambda_ctx, &mut captures, &target);
                } else { self.collect_expr_captures(expr, &mut lambda_ctx, &mut captures); }
            }
            LambdaBody::Block(block) => {
                self.collect_block_captures(block, &mut lambda_ctx, &mut captures);
            }
        }
        let id = self.next_node_id();
        self.push_owner(CaptureOwner {
            id,
            kind: CaptureOwnerKind::Lambda,
            name: None,
            target_type: target.cloned(),
            origin: current_origin(ctx),
            captures,
        });
    }

    fn analyze_anonymous_class(&mut self, ty: &JavaType, members: &[Member], ctx: &CaptureContext) {
        let synthetic = TypeDecl {
            source_names: None,
            compiler_anonymous_origin: None,
            original_declaration: None,
            static_init_blocks: Vec::new(),
            kind: crate::java_ir::TypeKind::Class,
            name: "Anonymous".to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members: members.to_vec(),
            span: Default::default(),
        };
        let mut captures = Vec::new();
        // Selection needs only declarations, not another copy of all method
        // bodies. Nested anonymous classes push their own receiver scope.
        let methods = members
            .iter()
            .filter_map(|member| match member {
                Member::Method(method) => {
                    let mut method = method.clone();
                    method.body = None;
                    Some(method)
                }
                _ => None,
            })
            .collect();
        self.anonymous_receivers.push(Some((ty.clone(), methods)));
        self.analyze_type_with_outer_scopes(&synthetic, ctx, &mut captures);
        self.anonymous_receivers.pop();
        let id = self.next_node_id();
        self.push_owner(CaptureOwner {
            id,
            kind: CaptureOwnerKind::AnonymousClass,
            name: None,
            target_type: Some(ty.clone()),
            origin: current_origin(ctx),
            captures,
        });
    }

    fn collect_expr_captures_with_target(
        &mut self, expr: &Expr, ctx: &mut CaptureContext, captures: &mut Vec<Capture>, target: &JavaType,
    ) {
        match expr {
            Expr::Lambda {params,body,..}=>self.analyze_lambda_with_target(params,body,ctx,Some(target)),
            Expr::MethodReference {target:receiver,receiver:source,..}=>{
                self.analyze_method_reference_with_target(receiver,source.as_deref(),ctx,Some(target));
                // A bound reference also requires its enclosing closure to
                // retain the receiver evaluated at the creation boundary.
                let fallback=match receiver.as_str(){
                    "this"|"self"=>Expr::This,"super"=>Expr::Super,
                    _=>Expr::Var(receiver.clone(),Default::default()),
                };
                self.collect_expr_captures(source.as_deref().unwrap_or(&fallback),ctx,captures);
            }
            Expr::Ternary {condition,then_expr,else_expr,..}=>{
                self.collect_expr_captures(condition,ctx,captures);
                self.collect_expr_captures_with_target(then_expr,ctx,captures,target);
                self.collect_expr_captures_with_target(else_expr,ctx,captures,target);
            }
            Expr::Cast {ty,expr,..}=>self.collect_expr_captures_with_target(expr,ctx,captures,ty),
            _=>self.collect_expr_captures(expr,ctx,captures),
        }
    }

    fn collect_expr_captures(
        &mut self,
        expr: &Expr,
        ctx: &mut CaptureContext,
        captures: &mut Vec<Capture>,
    ) {
        match expr {
            Expr::FieldAccess(receiver, field, _) if field == "this" => {
                if let Expr::Var(requested, _) = receiver.as_ref()
                    && let Some(ty) = ctx.enclosing_receivers.iter().rev().find(|ty| {
                        let name = java_type_simple_name(ty);
                        name == *requested
                            || name.rsplit(['.', '$']).next() == Some(requested.as_str())
                    })
                {
                    captures.push(Capture {
                        binding: None,
                        name: java_type_simple_name(ty),
                        source: CaptureSource::OuterThis,
                        ty: ty.clone(),
                        effectively_final: true,
                        mutable_after_capture: false,
                    });
                }
            }
            Expr::Var(name, _) => capture_var(name, ctx, captures),
            Expr::This | Expr::Super => capture_this(ctx, captures),
            Expr::Lambda { params, body, ..} => self.analyze_lambda(params, body, ctx),
            Expr::MethodReference {
                target, receiver, ..
            } => {
                self.analyze_method_reference(target, receiver.as_deref(), ctx);
                // Creating a bound reference inside another closure also
                // requires that enclosing closure to retain the receiver.
                let fallback = match target.as_str() {
                    "this" | "self" => Expr::This,
                    "super" => Expr::Super,
                    _ => Expr::Var(target.clone(), Default::default()),
                };
                self.collect_expr_captures(receiver.as_deref().unwrap_or(&fallback), ctx, captures);
            }
            Expr::New {
                ty,
                qualifier,
                args,
                body,
                resolved,
                ..
            } => {
                if let Some(qualifier) = qualifier {
                    self.collect_expr_captures(qualifier, ctx, captures);
                }
                for (index,arg) in args.iter().enumerate() {
                    if let Some(target)=resolved.as_ref().and_then(|call|selected_constructor_capture_target(call,index,args.len())) {
                        self.collect_expr_captures_with_target(arg,ctx,captures,target);
                    } else { self.collect_expr_captures(arg, ctx, captures); }
                }
                if let Some(members) = body {
                    self.analyze_anonymous_class(ty, members, ctx);
                }
            }
            Expr::FieldAccess(receiver, _, _) => self.collect_expr_captures(receiver, ctx, captures),
            Expr::ArrayAccess(array, index) => {
                self.collect_expr_captures(array, ctx, captures);
                self.collect_expr_captures(index, ctx, captures);
            }
            Expr::Binary { left, right, .. } => {
                self.collect_expr_captures(left, ctx, captures);
                self.collect_expr_captures(right, ctx, captures);
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
                self.collect_expr_captures(expr, ctx, captures);
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.collect_expr_captures(condition, ctx, captures);
                self.collect_expr_captures(then_expr, ctx, captures);
                self.collect_expr_captures(else_expr, ctx, captures);
            }
            Expr::Call {
                receiver,
                args,
                resolved,
                ..
            } => {
                if receiver.is_none()
                    && resolved
                        .as_ref()
                        .is_some_and(|call| call.kind == CallKind::Instance)
                {
                    let enclosing =
                        self.symbols
                            .zip(self.external_facts)
                            .and_then(|(symbols, facts)| {
                                let (base, methods) = self.anonymous_receivers.last()?.as_ref()?;
                                let mut env = TypeEnv::new();
                                for (name, ty) in &ctx.fields {
                                    env.insert_field(name.clone(), ty.clone());
                                }
                                for scope in &ctx.scopes {
                                    for (name, symbol) in &scope.symbols {
                                        env.insert_local(name.clone(), symbol.ty.clone());
                                    }
                                }
                                symbols.anonymous_enclosing_call_receiver(
                                    expr,
                                    base,
                                    &methods.iter().collect::<Vec<_>>(),
                                    &ctx.enclosing_receivers,
                                    &env,
                                    facts,
                                )
                            });
                    if let Some(ty) = enclosing {
                        captures.push(Capture {
                            binding: None,
                            name: java_type_simple_name(&ty),
                            source: CaptureSource::OuterThis,
                            ty,
                            effectively_final: true,
                            mutable_after_capture: false,
                        });
                    } else {
                        capture_this(ctx, captures);
                    }
                }
                if let Some(receiver) = receiver {
                    self.collect_expr_captures(receiver, ctx, captures);
                }
                for (index,arg) in args.iter().enumerate() {
                    if let Some(target)=resolved.as_ref().and_then(|call|selected_call_capture_target(call,index,args.len())) {
                        self.collect_expr_captures_with_target(arg,ctx,captures,target);
                    } else { self.collect_expr_captures(arg, ctx, captures); }
                }
            }
            _ => {}
        }
    }

    fn next_node_id(&mut self) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        id
    }

    fn push_owner(&mut self, mut owner: CaptureOwner) {
        dedup_captures(&mut owner.captures);
        self.owners.push(owner);
    }
}

fn field_types(ty: &TypeDecl) -> HashMap<String, JavaType> {
    ty.members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some((field.name.clone(), field.ty.clone())),
            _ => None,
        })
        .collect()
}

/// Instance fields only.
///
/// Used for the *enclosing* type when classifying outer-`this` captures: a
/// `static` member is reached through the class, not through an instance, so
/// naming one from a nested class is not a capture at all. Including statics
/// here produced `self.__outer.borrow().counter` for a field that is not even a
/// struct member ([0037](../claude_audits/done/0037-nested-class-outer-static-read-is-capture.md)).
fn instance_field_types(ty: &TypeDecl) -> HashMap<String, JavaType> {
    ty.members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                Some((field.name.clone(), field.ty.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Resolve unqualified fields through the lexical enclosing-instance chain.
/// The nearest declaration wins, exactly as Java's nested-class lookup does.
fn enclosing_instance_field_owners(enclosing_types: &[&TypeDecl]) -> HashMap<String, String> {
    let mut owners = HashMap::new();
    for ty in enclosing_types.iter().rev() {
        for (name, _) in instance_field_types(ty) {
            if let std::collections::hash_map::Entry::Vacant(entry) = owners.entry(name) {
                entry.insert(ty.name.clone());
            }
        }
    }
    owners
}

fn method_param_frame(params: &[Param], capturable: bool) -> ScopeFrame {
    ScopeFrame {
        symbols: params
            .iter()
            .map(|param| {
                (
                    param.name.clone(),
                    ScopeSymbol {
                        binding: param.binding.clone(),
                        ty: param.ty.clone(),
                        source: CaptureSource::Parameter,
                    },
                )
            })
            .collect(),
        capturable,
    }
}

fn lambda_param_frame(params: &[crate::java_ir::LambdaParam], capturable: bool) -> ScopeFrame {
    ScopeFrame {
        symbols: params
            .iter()
            .map(|param| {
                (
                    param.name.clone(),
                    ScopeSymbol {
                        binding: param.binding.clone(),
                        ty: param
                            .ty
                            .clone()
                            .unwrap_or_else(|| JavaType::Unknown(param.name.clone())),
                        source: CaptureSource::Parameter,
                    },
                )
            })
            .collect(),
        capturable,
    }
}

fn capturable_outer_scopes(ctx: &CaptureContext) -> Vec<ScopeFrame> {
    ctx.scopes
        .iter()
        .map(|frame| ScopeFrame {
            symbols: frame.symbols.clone(),
            capturable: true,
        })
        .collect()
}

fn add_symbol(
    ctx: &mut CaptureContext,
    name: &str,
    ty: JavaType,
    source: CaptureSource,
    capturable: bool,
    binding: Option<crate::binding_id::BindingId>,
) {
    if ctx.scopes.is_empty() {
        ctx.scopes.push(ScopeFrame {
            symbols: HashMap::new(),
            capturable,
        });
    }
    let idx = ctx.scopes.len() - 1;
    ctx.scopes[idx].symbols.insert(
        name.to_string(),
        ScopeSymbol {
            ty,
            source,
            binding,
        },
    );
}

fn capture_receiver_type(ty: &TypeDecl) -> JavaType {
    JavaType::Named {
        name: ty.name.clone(),
        args: ty
            .type_params
            .iter()
            .map(|name| JavaType::Named {
                name: name.clone(),
                args: Vec::new(),
            })
            .collect(),
    }
}

fn capture_this(ctx: &CaptureContext, captures: &mut Vec<Capture>) {
    if ctx.capturing_receiver
        && let Some(ty) = &ctx.receiver_type
    {
        captures.push(Capture {
            binding: None,
            name: "this".into(),
            source: CaptureSource::This,
            ty: ty.clone(),
            effectively_final: true,
            mutable_after_capture: false,
        });
    }
}

fn capture_var(name: &str, ctx: &CaptureContext, captures: &mut Vec<Capture>) {
    for frame in ctx.scopes.iter().rev() {
        if let Some(symbol) = frame.symbols.get(name) {
            if frame.capturable {
                captures.push(Capture {
                    binding: symbol.binding.clone(),
                    name: name.to_string(),
                    source: symbol.source,
                    ty: symbol.ty.clone(),
                    effectively_final: !ctx.mutated_names.contains(name),
                    mutable_after_capture: ctx.mutated_names.contains(name),
                });
            }
            return;
        }
    }

    if ctx.fields.contains_key(name) {
        if ctx.receiver_fields.contains(name) {
            capture_this(ctx, captures);
        }
        return;
    }

    if let Some(outer_name) = ctx.outer_field_owners.get(name) {
        captures.push(Capture {
            binding: None,
            name: outer_name.clone(),
            source: CaptureSource::OuterThis,
            ty: JavaType::Named {
                name: outer_name.clone(),
                args: Vec::new(),
            },
            effectively_final: true,
            mutable_after_capture: false,
        });
    }
}

fn current_origin(ctx: &CaptureContext) -> CaptureOrigin {
    if let Some(method_name) = &ctx.method_name {
        CaptureOrigin::Method {
            type_name: ctx.type_name.clone(),
            method_name: method_name.clone(),
        }
    } else {
        CaptureOrigin::Constructor {
            type_name: ctx.type_name.clone(),
        }
    }
}

fn dedup_captures(captures: &mut Vec<Capture>) {
    let mut seen = HashSet::new();
    captures.retain(|capture| seen.insert((capture.name.clone(), capture.source)));
}

fn mutated_names_in_block(block: &Block) -> HashSet<String> {
    let mut out = HashSet::new();
    for stmt in &block.statements {
        collect_mutated_names_stmt(stmt, &mut out);
    }
    out
}

fn collect_mutated_names_stmt(stmt: &Stmt, out: &mut HashSet<String>) {
    match stmt {
        Stmt::Assign { target, value } => {
            collect_assignment_target_name(target, out);
            collect_mutated_names_expr(value, out);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            collect_mutated_names_expr(expr, out);
        }
        Stmt::VarDecl {
            initializer: Some(expr),
            ..
        } => {
            collect_mutated_names_expr(expr, out);
        }
        Stmt::VarDecl { .. } => {}
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            collect_mutated_names_expr(condition, out);
            for stmt in &then_block.statements {
                collect_mutated_names_stmt(stmt, out);
            }
            if let Some(block) = else_block {
                for stmt in &block.statements {
                    collect_mutated_names_stmt(stmt, out);
                }
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            collect_mutated_names_expr(condition, out);
            for stmt in &body.statements {
                collect_mutated_names_stmt(stmt, out);
            }
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                collect_mutated_names_stmt(stmt, out);
            }
            if let Some(expr) = condition {
                collect_mutated_names_expr(expr, out);
            }
            for expr in update {
                collect_mutated_names_expr(expr, out);
            }
            for stmt in &body.statements {
                collect_mutated_names_stmt(stmt, out);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            for stmt in &block.statements {
                collect_mutated_names_stmt(stmt, out);
            }
        }
        _ => {}
    }
}

fn collect_mutated_names_expr(expr: &Expr, out: &mut HashSet<String>) {
    match expr {
        Expr::Unary {
            op:
                crate::java_ir::UnaryOp::PreInc
                | crate::java_ir::UnaryOp::PreDec
                | crate::java_ir::UnaryOp::PostInc
                | crate::java_ir::UnaryOp::PostDec,
            expr,
        } => collect_assignment_target_name(expr, out),
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => collect_mutated_names_expr(receiver, out),
        Expr::ArrayAccess(array, index) => {
            collect_mutated_names_expr(array, out);
            collect_mutated_names_expr(index, out);
        }
        Expr::Binary { left, right, .. } => {
            collect_mutated_names_expr(left, out);
            collect_mutated_names_expr(right, out);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_mutated_names_expr(condition, out);
            collect_mutated_names_expr(then_expr, out);
            collect_mutated_names_expr(else_expr, out);
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                collect_mutated_names_expr(receiver, out);
            }
            for arg in args {
                collect_mutated_names_expr(arg, out);
            }
        }
        Expr::New {
            qualifier, args, ..
        } => {
            if let Some(qualifier) = qualifier {
                collect_mutated_names_expr(qualifier, out);
            }
            for arg in args {
                collect_mutated_names_expr(arg, out);
            }
        }
        Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
            collect_mutated_names_expr(expr, out);
        }
        _ => {}
    }
}

fn collect_assignment_target_name(expr: &Expr, out: &mut HashSet<String>) {
    match expr {
        Expr::Var(name, _) => {
            out.insert(name.clone());
        }
        Expr::FieldAccess(receiver, _, _) | Expr::ArrayAccess(receiver, _) => {
            collect_assignment_target_name(receiver, out);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn generic_stream_generate_nominal_inference_preserves_explicit_and_expected_results() {
        use super::*;
        let parsed = crate::parser::parse_java_source("class Base {} class Child extends Base {} class Host {}");
        let symbols = ProgramSymbols::from_program(&parsed.program);
        let facts = FactSet::default();
        let external = ResolverExternalFacts::new(&facts);
        let parse = crate::parser::parse_hierarchy_type;
        let mut env = TypeEnv::new();
        env.insert_local("supplier", parse("java.util.function.Supplier<Child>"));
        let receiver = Expr::Var("Stream".into(), Default::default());
        let args = vec![Expr::Var("supplier".into(), Default::default())];
        let inferred = native_stream_generate_call(&receiver, "generate", &args, &[], None,
            "Host", &symbols, &env, &external).unwrap();
        assert_eq!(inferred.return_type, parse("java.util.stream.Stream<Child>"));
        let expected = parse("java.util.stream.Stream<Base>");
        let widened = native_stream_generate_call(&receiver, "generate", &args, &[], Some(&expected),
            "Host", &symbols, &env, &external).unwrap();
        assert_eq!(widened.return_type, expected);
        assert_eq!(widened.arg_target_types, vec![parse("java.util.function.Supplier<? extends Base>")]);
        let explicit = native_stream_generate_call(&receiver, "generate", &args, &[parse("Child")], Some(&expected),
            "Host", &symbols, &env, &external).unwrap();
        assert_eq!(explicit.return_type, inferred.return_type, "explicit arguments cannot be widened by context");
        let optional = native_stream_generate_call(&receiver, "generate", &args,
            &[parse("java.util.Optional<Child>")], None, "Host", &symbols, &env, &external).unwrap();
        assert_eq!(optional.return_type, parse("java.util.stream.Stream<java.util.Optional<Child>>"));
    }

    #[test]
    fn generic_stream_generate_zero_input_reference_selects_no_argument_overload() {
        use super::*;
        let parsed = crate::parser::parse_java_source("class Host { String next() { return null; } int next(int n) { return n; } }");
        let symbols = ProgramSymbols::from_program(&parsed.program);
        let facts = FactSet::default();
        let external = ResolverExternalFacts::new(&facts);
        let supplier = Expr::MethodReference { origin: Default::default(), target: "this".into(), method: "next".into(), receiver: Some(Box::new(Expr::This)) };
        let call = native_stream_generate_call(&Expr::Var("Stream".into(), Default::default()), "generate", &[supplier],
            &[], None, "Host", &symbols, &TypeEnv::new(), &external).unwrap();
        assert_eq!(call.return_type, crate::parser::parse_hierarchy_type("java.util.stream.Stream<String>"));
        assert!(native_stream_generate_call(&Expr::Var("Stream".into(), Default::default()), "generate", &[],
            &[], None, "Host", &symbols, &TypeEnv::new(), &external).is_none());
    }

    #[test]
    fn generic_stream_generate_and_optional_empty_respect_source_owners() {
        use super::*;
        let parsed = crate::parser::parse_java_source("class Stream {} class Optional<T> {} class Host {}");
        let symbols = ProgramSymbols::from_program(&parsed.program);
        let facts = FactSet::default();
        let external = ResolverExternalFacts::new(&facts);
        let mut env = TypeEnv::new();
        assert!(native_stream_generate_call(&Expr::Var("Stream".into(), Default::default()), "generate",
            &[Expr::Literal(crate::java_ir::Literal::Null)], &[], None,
            "Host", &symbols, &env, &external).is_none());
        assert!(native_optional_empty_call(&Expr::Var("Optional".into(), Default::default()), "empty", &[], &[], None, "Host", &symbols, &env).is_none());
        env.insert_local("java", crate::parser::parse_hierarchy_type("Host"));
        assert!(native_stream_generate_call(&Expr::FieldAccess(Box::new(Expr::FieldAccess(
            Box::new(Expr::FieldAccess(Box::new(Expr::Var("java".into(), Default::default())), "util".into(), Default::default())), "stream".into(), Default::default())), "Stream".into(), Default::default()),
            "generate", &[Expr::Literal(crate::java_ir::Literal::Null)], &[], None,
            "Host", &symbols, &env, &external).is_none());
    }

    #[test]
    fn generic_stream_generate_resolved_metadata_keeps_nested_source_and_qualified_native_owners() {
        use super::*;
        for imports in ["", "import java.util.stream.Stream;"] {
            let parsed = crate::parser::parse_java_source(&format!(r#"
                {imports}
                class NestedStreamOwnerProbe {{
                    static class Stream {{
                        static Object generate(Object source) {{ return source; }}
                    }}
                    static Object source() {{ return Stream.generate(null); }}
                    static java.util.stream.Stream<String> nativeValues() {{
                        return java.util.stream.Stream.<String>generate(null);
                    }}
                }}
            "#));
            let resolved = resolve_program(&parsed.program, parsed.diagnostics);
            assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
            let owner = &resolved.program.types[0];
            let selected = |name: &str| owner.members.iter().find_map(|member| {
                let Member::Method(method) = member else { return None; };
                if method.name != name { return None; }
                let Stmt::Return(Some(Expr::Call { resolved, .. })) =
                    &method.body.as_ref()?.statements[0] else { return None; };
                resolved.as_ref()
            }).unwrap_or_else(|| panic!("selected {name} call"));
            let source = selected("source");
            assert_eq!(source.declaring_type, "NestedStreamOwnerProbe.Stream", "{imports}");
            assert_eq!(source.arg_target_types.len(), 1);
            assert!(matches!(&source.arg_target_types[0], JavaType::Named { name, args }
                if args.is_empty() && matches!(name.as_str(), "Object" | "java.lang.Object")),
                "source formal must not become Supplier: {source:?}");
            let native = selected("nativeValues");
            assert_eq!(native.declaring_type, "java.util.stream.Stream", "{imports}");
            assert_eq!(native.arg_target_types,
                vec![crate::parser::parse_hierarchy_type("java.util.function.Supplier<? extends String>")]);
        }
    }

    #[test]
    fn generic_stream_optional_empty_resolved_metadata_keeps_nested_source_and_qualified_native_owners() {
        use super::*;
        for imports in ["", "import java.util.Optional;"] {
            for generic in [false, true] {
                let parameters = if generic { "<T>" } else { "" };
                let arguments = if generic { "<String>" } else { "" };
                let parsed = crate::parser::parse_java_source(&format!(r#"
                    {imports}
                    class NestedOptionalOwnerProbe {{
                        static class Optional{parameters} {{
                            static Optional{arguments} empty() {{ return new Optional{arguments}(); }}
                        }}
                        static Optional{arguments} source() {{ return Optional.empty(); }}
                        static java.util.Optional<String> nativeValues() {{
                            return java.util.Optional.<String>empty();
                        }}
                    }}
                "#));
                let resolved = resolve_program(&parsed.program, parsed.diagnostics);
                assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
                let owner = &resolved.program.types[0];
                let selected = |name: &str| owner.members.iter().find_map(|member| {
                    let Member::Method(method) = member else { return None; };
                    if method.name != name { return None; }
                    let Stmt::Return(Some(Expr::Call { resolved, .. })) =
                        &method.body.as_ref()?.statements[0] else { return None; };
                    resolved.as_ref()
                }).unwrap_or_else(|| panic!("selected {name} call"));
                let source = selected("source");
                assert_eq!(source.declaring_type, "NestedOptionalOwnerProbe.Optional",
                    "generic={generic}, {imports}");
                assert_eq!(source.return_type, crate::parser::parse_hierarchy_type(&format!(
                    "NestedOptionalOwnerProbe.Optional{arguments}"
                )), "source Optional result must not acquire platform identity");
                assert!(source.arg_target_types.is_empty());
                let native = selected("nativeValues");
                assert_eq!(native.declaring_type, "java.util.Optional", "generic={generic}, {imports}");
                assert_eq!(native.return_type, crate::parser::parse_hierarchy_type("java.util.Optional<String>"));
                assert!(native.arg_target_types.is_empty());
            }
        }
    }

    #[test]
    fn generic_stream_optional_empty_uses_lambda_result_context_in_conditional_arm() {
        use super::*;
        let parsed = crate::parser::parse_java_source("import java.util.function.Supplier; import java.util.Optional; class Host { Supplier<Optional<String>> make() { return () -> true ? null : Optional.empty(); } }");
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let method = resolved.program.types[0].members.iter().find_map(|member| match member {
            Member::Method(method) => Some(method), _ => None,
        }).unwrap();
        let Stmt::Return(Some(Expr::Lambda { body: LambdaBody::Expr(value), .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("lambda return"); };
        let Expr::Ternary { else_expr, .. } = value.as_ref() else { panic!("conditional"); };
        let Expr::Call { resolved: Some(call), .. } = else_expr.as_ref() else { panic!("empty factory"); };
        assert_eq!(call.return_type, crate::parser::parse_hierarchy_type("java.util.Optional<String>"));
    }

    #[test]
    fn fluent_receiver_inference_work_is_linear_and_preserves_result_type() {
        use super::*;
        let parsed = crate::parser::parse_java_source("class Fluent {}");
        let symbols = ProgramSymbols::from_program(&parsed.program);
        let mut env = TypeEnv::new();
        let builder = JavaType::Named {
            name: "StringBuilder".into(),
            args: vec![],
        };
        env.insert_local("builder", builder.clone());
        // This is the receiver topology of StringSubstitutor.toString().
        for depth in [6, 19, 40] {
            let mut expr = Expr::Var("builder".into(), Default::default());
            for _ in 0..depth {
                expr = Expr::Call { origin: Default::default(),
                    receiver: Some(Box::new(expr)),
                    name: "append".into(),
                    type_args: vec![],
                    args: vec![Expr::Literal(crate::java_ir::Literal::String("x".into()))],
                    resolved: None,
                };
            }
            let previous = INFERENCE_CALL_COUNT.with(|count| count.replace(Some(0)));
            let result = infer_resolver_expr_type(&expr, "Fluent", &symbols, &env);
            let calls = INFERENCE_CALL_COUNT.with(|count| count.replace(previous).unwrap());
            assert_eq!(result, builder);
            eprintln!("{depth} fluent calls: {calls} recursive inference calls");
            assert!(
                calls <= 64 * (depth + 1),
                "{depth} fluent calls caused {calls} recursive inference calls"
            );
        }
    }

    #[test]
    fn lexical_field_identity_stops_at_static_enclosing_boundaries() {
        let parsed = crate::parser::parse_java_source(
            "class Lexical { String[] values; static String[] shared; static class Middle { String[] own; class Inner {} } }",
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        let symbols = super::source_symbols_from_program(&resolved.program);
        assert!(
            symbols
                .source_lexical_field_identity("Lexical.Middle.Inner", "values")
                .is_none()
        );
        assert_eq!(
            symbols
                .source_lexical_field_identity("Lexical.Middle.Inner", "own")
                .unwrap()
                .0,
            "Lexical.Middle"
        );
        assert_eq!(
            symbols
                .source_lexical_field_identity("Lexical.Middle.Inner", "shared")
                .unwrap()
                .0,
            "Lexical"
        );
        assert!(
            symbols
                .source_field_identity("Lexical.Middle.Inner", "shared")
                .is_none(),
            "qualified member lookup must not become lexical lookup"
        );
    }
    #[test]
    fn source_sam_value_projections_preserve_symbolic_and_inherited_binders() {
        let parsed = crate::parser::parse_java_source(
            "interface Parent<A,B> { B apply(A value, int from, int to); } interface Child<X,Y> extends Parent<Y,X> {} interface Nested<A,B> { java.util.Map<A,java.util.List<B>> apply(java.util.List<A> value); } interface Fixed { int[] apply(int[] value); }",
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        let symbols = super::source_symbols_from_program(&resolved.program);
        let ty = crate::parser::parse_type("Child<int[],int[]>");
        assert_eq!(
            symbols.source_functional_value_projections(&ty, Some(0)),
            Some(vec![(1, vec![])])
        );
        assert_eq!(
            symbols.source_functional_value_projections(&ty, Some(1)),
            Some(vec![])
        );
        assert_eq!(
            symbols.source_functional_value_projections(&ty, None),
            Some(vec![(0, vec![])])
        );
        let nested = crate::parser::parse_type("Nested<int[],int[]>");
        assert_eq!(
            symbols.source_functional_value_projections(&nested, Some(0)),
            Some(vec![(0, vec![0])])
        );
        assert_eq!(
            symbols.source_functional_value_projections(&nested, None),
            Some(vec![(0, vec![0]), (1, vec![1, 0])])
        );
        assert_eq!(
            symbols
                .source_functional_value_projections(&crate::parser::parse_type("Fixed"), Some(0)),
            Some(vec![])
        );
    }

    #[test]
    fn qualified_constructor_reference_keeps_owner_among_same_leaf_classes() {
        let mut left =
            crate::parser::parse_java_source("package left; class Sum { Sum(int value) {} }")
                .program;
        let mut right = crate::parser::parse_java_source(
            "package right; class Sum { Sum() {} Sum(left.Sum value) {} }",
        )
        .program;
        left.types[0].name = "left.Sum".into();
        right.types[0].name = "right.Sum".into();
        let mut program = crate::java_ir::Program::default();
        program.types.extend(left.types);
        program.types.extend(right.types);
        let symbols = super::source_symbols_from_program(&program);
        let selected = symbols
            .constructor_reference_with_input_types(
                "right.Sum",
                &[crate::java_ir::JavaType::Named {
                    name: "left.Sum".into(),
                    args: vec![],
                }],
                "right.Caller",
                &crate::types::TypeEnv::default(),
                &crate::facts::FactSet::default(),
            )
            .expect("qualified source constructor must resolve without a leaf alias");
        assert_eq!(selected.declaring_type, "right.Sum");
        assert!(
            matches!(selected.constructed_type,crate::java_ir::JavaType::Named {name,..} if name=="right.Sum")
        );
        assert_eq!(selected.params.len(), 1);
    }

    #[test]
    fn inherited_interface_contracts_share_native_and_source_surfaces() {
        use super::*;
        let mut program = crate::parser::parse_java_source(
            r#"
            import java.util.function.DoubleSupplier;
            import java.util.function.IntSupplier;
            interface Child extends Parent {}
            interface Parent extends DoubleSupplier, IntSupplier {
                default int getAsInt() { return (int) getAsDouble(); }
            }
        "#,
        )
        .program;
        materialize_inherited_interface_contracts(&mut program);
        for ty in &program.types {
            let method = crate::source_callbacks::declared_single_abstract_method(ty).unwrap();
            assert_eq!(method.name, "getAsDouble");
            assert_eq!(
                method.return_type,
                JavaType::Primitive(PrimitiveType::Double)
            );
            assert!(method.modifiers.contains(&Modifier::InheritedContract));
        }
        let once = program.clone();
        materialize_inherited_interface_contracts(&mut program);
        assert_eq!(program, once);
        let symbols = source_symbols_from_program(&program);
        let call = symbols
            .source_functional_interface_call(&crate::parser::parse_type("Child"))
            .unwrap();
        assert_eq!(call.return_type, JavaType::Primitive(PrimitiveType::Double));
        assert!(call.arg_target_types.is_empty());
    }

    #[test]
    fn inherited_interface_contracts_specialize_and_respect_defaults() {
        use super::*;
        let mut program = crate::parser::parse_java_source(
            r#"
            interface Base<T> { T apply(T value); }
            interface Child extends Base<String> {}
            interface Done extends Child {
                default String apply(String value) { return value; }
                private int hidden() { return 1; }
            }
        "#,
        )
        .program;
        materialize_inherited_interface_contracts(&mut program);
        let child = &program.types[1];
        let method = crate::source_callbacks::declared_single_abstract_method(child).unwrap();
        assert_eq!(method.return_type, JavaType::String);
        assert_eq!(method.params[0].ty, JavaType::String);
        assert!(
            crate::source_callbacks::declared_single_abstract_method(&program.types[2]).is_none()
        );
        assert!(
            crate::representation_lowering::specialized_interface_abstract_contracts(
                &program,
                &program.types[2]
            )
            .is_empty()
        );
    }

    #[test]
    fn inherited_interface_contracts_reject_foreign_native_lookalikes() {
        use super::*;
        let mut program = crate::parser::parse_java_source(
            r#"
            import other.DoubleSupplier;
            interface Foreign extends DoubleSupplier {}
            interface QualifiedForeign extends other.IntSupplier {}
            interface Supplier<T> { T own(); }
            interface Source extends Supplier<String> {}
            interface Native extends java.util.function.Supplier<String> {}
        "#,
        )
        .program;
        materialize_inherited_interface_contracts(&mut program);
        assert!(program.types[0].members.is_empty());
        assert!(program.types[1].members.is_empty());
        let method =
            crate::source_callbacks::declared_single_abstract_method(&program.types[3]).unwrap();
        assert_eq!(method.name, "own");
        assert_eq!(method.return_type, JavaType::String);
        let method =
            crate::source_callbacks::declared_single_abstract_method(&program.types[4]).unwrap();
        assert_eq!(method.name, "get");
        assert_eq!(method.return_type, JavaType::String);
    }

    #[test]
    fn inherited_interface_contracts_instantiate_native_generic_and_raw_parents() {
        use super::*;
        let mut program = crate::parser::parse_java_source(
            r#"
            interface Mapping<T> extends java.util.function.Function<T, String> {}
            interface Raw extends java.util.function.Supplier {}
        "#,
        )
        .program;
        materialize_inherited_interface_contracts(&mut program);
        let method =
            crate::source_callbacks::declared_single_abstract_method(&program.types[0]).unwrap();
        assert_eq!(method.name, "apply");
        assert_eq!(method.params[0].ty, crate::parser::parse_type("T"));
        assert_eq!(method.return_type, JavaType::String);
        let method =
            crate::source_callbacks::declared_single_abstract_method(&program.types[1]).unwrap();
        assert_eq!(method.name, "get");
        assert_eq!(
            method.return_type,
            crate::parser::parse_type("java.lang.Object")
        );
    }

    // Real parsed source fixtures exercise the same resolver/public callable
    // selection path as the independent javac-checked constructor probe.
    fn owner_identity_fixture_new(source: &str) -> Option<crate::java_ir::ResolvedConstructor> {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let resolved = super::resolve_program_with_source_program_and_facts(
            &parsed.program, parsed.diagnostics.clone(), &parsed.program, &facts);
        let mut owners = resolved.program.types.iter().filter(|ty| ty.name == "Probe"
            || ty.source_names.as_ref().is_some_and(|n| n.canonical == "p.Probe"));
        let owner = owners.next().expect("fixture Probe owner");
        assert!(owners.next().is_none());
        let mut methods = owner.members.iter().filter_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "make" => Some(method), _ => None,
        });
        let method = methods.next().expect("fixture make method");
        assert!(methods.next().is_none());
        let [crate::java_ir::Stmt::Return(Some(crate::java_ir::Expr::New { resolved, .. }))] =
            method.body.as_ref().expect("fixture method body").statements.as_slice()
            else { panic!("fixture must directly return constructor expression") };
        resolved.clone()
    }

    #[test]
    fn resolver_owner_identity_constructor_matrix_keeps_aliases_and_rejects_shadows() {
        let fixtures = [
            ("collection_exact", include_str!("../tests/fixtures/resolver_owner_identity/collection_exact.java"), true),
            ("list_alias_0", include_str!("../tests/fixtures/resolver_owner_identity/list_alias_0.java"), true),
            ("list_alias_1", include_str!("../tests/fixtures/resolver_owner_identity/list_alias_1.java"), true),
            ("list_alias_2", include_str!("../tests/fixtures/resolver_owner_identity/list_alias_2.java"), true),
            ("list_alias_3", include_str!("../tests/fixtures/resolver_owner_identity/list_alias_3.java"), true),
            ("list_collection_00", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_00.java"), true),
            ("list_collection_01", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_01.java"), true),
            ("list_collection_10", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_10.java"), true),
            ("list_collection_11", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_11.java"), true),
            ("list_collection_mixed_elements", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_mixed_elements.java"), true),
            ("list_collection_qualified_elements", include_str!("../tests/fixtures/resolver_owner_identity/list_collection_qualified_elements.java"), true),
            ("map_alias_0", include_str!("../tests/fixtures/resolver_owner_identity/map_alias_0.java"), true),
            ("map_alias_1", include_str!("../tests/fixtures/resolver_owner_identity/map_alias_1.java"), true),
            ("map_alias_2", include_str!("../tests/fixtures/resolver_owner_identity/map_alias_2.java"), true),
            ("map_alias_3", include_str!("../tests/fixtures/resolver_owner_identity/map_alias_3.java"), true),
            ("map_qualified_exact", include_str!("../tests/fixtures/resolver_owner_identity/map_qualified_exact.java"), true),
            ("negative_arity", include_str!("../tests/fixtures/resolver_owner_identity/negative_arity.java"), false),
            ("negative_invariant_list", include_str!("../tests/fixtures/resolver_owner_identity/negative_invariant_list.java"), false),
            ("negative_invariant_map", include_str!("../tests/fixtures/resolver_owner_identity/negative_invariant_map.java"), false),
            ("negative_shadow_generic", include_str!("../tests/fixtures/resolver_owner_identity/negative_shadow_generic.java"), false),
            ("negative_shadow_scalar", include_str!("../tests/fixtures/resolver_owner_identity/negative_shadow_scalar.java"), false),
            ("qualified_list_alias", include_str!("../tests/fixtures/resolver_owner_identity/qualified_list_alias.java"), true),
            ("scalar_alias_0", include_str!("../tests/fixtures/resolver_owner_identity/scalar_alias_0.java"), true),
            ("scalar_alias_1", include_str!("../tests/fixtures/resolver_owner_identity/scalar_alias_1.java"), true),
            ("scalar_alias_2", include_str!("../tests/fixtures/resolver_owner_identity/scalar_alias_2.java"), true),
            ("scalar_alias_3", include_str!("../tests/fixtures/resolver_owner_identity/scalar_alias_3.java"), true),
            ("shadow_generic_valid", include_str!("../tests/fixtures/resolver_owner_identity/shadow_generic_valid.java"), true),
            ("shadow_native_generic_valid", include_str!("../tests/fixtures/resolver_owner_identity/shadow_native_generic_valid.java"), true),
            ("shadow_scalar_valid", include_str!("../tests/fixtures/resolver_owner_identity/shadow_scalar_valid.java"), true),
            ("string_charsequence_00", include_str!("../tests/fixtures/resolver_owner_identity/string_charsequence_00.java"), true),
            ("string_charsequence_01", include_str!("../tests/fixtures/resolver_owner_identity/string_charsequence_01.java"), true),
            ("string_charsequence_10", include_str!("../tests/fixtures/resolver_owner_identity/string_charsequence_10.java"), true),
            ("string_charsequence_11", include_str!("../tests/fixtures/resolver_owner_identity/string_charsequence_11.java"), true),
            ("source_list_shadow_negative", include_str!("../tests/fixtures/resolver_owner_identity/source_list_shadow_negative.java"), false),
            ("source_integer_shadow_negative", include_str!("../tests/fixtures/resolver_owner_identity/source_integer_shadow_negative.java"), false),
            ("source_string_charsequence_shadow_negative", include_str!("../tests/fixtures/resolver_owner_identity/source_string_charsequence_shadow_negative.java"), false),
            ("real_source_implements_native_positive", include_str!("../tests/fixtures/resolver_owner_identity/real_source_implements_native_positive.java"), true),
            ("distinct_nested_source_owner_negative", include_str!("../tests/fixtures/resolver_owner_identity/distinct_nested_source_owner_negative.java"), false),
            ("same_nested_source_owner_alias_positive", include_str!("../tests/fixtures/resolver_owner_identity/same_nested_source_owner_alias_positive.java"), true),
            ("wildcard_extends_positive", include_str!("../tests/fixtures/resolver_owner_identity/wildcard_extends_positive.java"), true),
            ("wildcard_super_positive", include_str!("../tests/fixtures/resolver_owner_identity/wildcard_super_positive.java"), true),
            ("wildcard_super_negative", include_str!("../tests/fixtures/resolver_owner_identity/wildcard_super_negative.java"), false),
            ("implicit_object_positive", include_str!("../tests/fixtures/resolver_owner_identity/implicit_object_positive.java"), true),
        ];
        for (name, source, applicable) in fixtures {
            assert_eq!(owner_identity_fixture_new(source).is_some(), applicable, "{name}");
        }
        // The wrong List<p.String> overload is cheaper under broad leaf-name
        // alias matching; assert the actual selected signature, not just Some.
        let selected = owner_identity_fixture_new(include_str!("../tests/fixtures/resolver_owner_identity/shadow_native_generic_valid.java")).unwrap();
        assert_eq!(selected.rust_name, "new_collection");
        let crate::java_ir::JavaType::Named { name, args } = &selected.params[0].ty else { panic!("selected collection signature") };
        assert!(matches!(name.as_str(), "Collection" | "java.util.Collection"));
        assert_eq!(args.len(), 1);
        assert!(crate::native_jdk_string::same_default_backend_owner(&args[0], &crate::java_ir::JavaType::String,
            &crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts())));
    }

    #[test]
    fn resolver_owner_identity_invariant_arguments_use_guarded_native_string_owner() {
        use super::*;
        let source = source_symbols_from_program(&crate::parser::parse_java_source("class Empty {}").program);
        let normal = crate::stdlib::rust_stdlib_signature_facts();
        let intrinsic = JavaType::Named {name:"List".into(), args:vec![JavaType::String]};
        let qualified = JavaType::Named {name:"java.util.List".into(), args:vec![JavaType::Named {name:"java.lang.String".into(),args:vec![]}]};
        assert!(java_type_match_score(&intrinsic, &qualified, &source.symbols, &normal).is_some());
        assert!(java_type_applicability(&qualified, &intrinsic, &source.symbols, &normal).is_ok());
        let mut custom = normal.clone();
        custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"java.lang.String".into(),rust_type_name:"CustomString".into(),reference_identity_method:None,
            provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(java_type_match_score(&intrinsic, &qualified, &source.symbols, &custom).is_none());
        assert!(java_type_applicability(&qualified, &intrinsic, &source.symbols, &custom).is_err());
        let sequence = JavaType::Named {name:"List".into(), args:vec![JavaType::Named {name:"java.lang.CharSequence".into(),args:vec![]}]};
        assert!(java_type_match_score(&intrinsic, &sequence, &source.symbols, &normal).is_none(), "invariance is not widening");
        assert!(generic_argument_match_score(&JavaType::String, &crate::parser::parse_type("java.lang.String"), &source.symbols, &normal).is_some());
        assert!(generic_argument_match_score(&JavaType::String, &crate::parser::parse_type("java.lang.String"), &source.symbols, &custom).is_none());
    }

    #[test]
    fn resolver_owner_identity_public_pipeline_selects_native_collection_over_source_string_list() {
        let translation = crate::translate_source(include_str!("../tests/fixtures/resolver_owner_identity/shadow_native_generic_valid.java"));
        assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
        let mut implementations = translation.rust.split("impl Probe {")
            .skip(1).filter(|implementation| implementation.contains("pub fn make("));
        let implementation = implementations.next().expect("actual source Probe.make implementation");
        assert!(implementations.next().is_none(), "unique source make owner");
        let method = implementation.split("pub fn make(").nth(1).unwrap();
        assert!(method.contains("Target::new_collection("));
        assert!(!method.contains("Target::new_list("));
    }

    #[test]
    fn resolver_owner_identity_boxing_never_widens_primitive_before_wrapper() {
        use super::*;
        let source = source_symbols_from_program(&crate::parser::parse_java_source("class Empty {}").program);
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        for (primitive, wrapper) in [
            (PrimitiveType::Boolean,"Boolean"),(PrimitiveType::Byte,"Byte"),
            (PrimitiveType::Short,"Short"),(PrimitiveType::Char,"Character"),
            (PrimitiveType::Int,"Integer"),(PrimitiveType::Long,"Long"),
            (PrimitiveType::Float,"Float"),(PrimitiveType::Double,"Double"),
        ] {
            for name in [wrapper.to_string(),format!("java.lang.{wrapper}")] {
                let actual = JavaType::Primitive(primitive);
                let target = JavaType::Named {name,args:vec![]};
                assert_eq!(java_type_applicability(&actual,&target,&source.symbols,&facts).unwrap().0,OverloadArgumentConversion::Boxing);
                assert!(java_type_match_score(&actual,&target,&source.symbols,&facts).is_some());
                assert!(generic_argument_match_score(&actual,&target,&source.symbols,&facts).is_some());
            }
        }
        for (primitive, wrapper) in [
            (PrimitiveType::Byte,"Integer"),(PrimitiveType::Short,"Integer"),
            (PrimitiveType::Char,"Integer"),(PrimitiveType::Int,"Long"),
            (PrimitiveType::Long,"Float"),(PrimitiveType::Float,"Double"),
        ] {
            for name in [wrapper.to_string(),format!("java.lang.{wrapper}")] {
                let actual = JavaType::Primitive(primitive);
                let target = JavaType::Named {name,args:vec![]};
                assert!(java_type_applicability(&actual,&target,&source.symbols,&facts).is_err(),"{actual:?} -> {target:?}");
                assert!(java_type_match_score(&actual,&target,&source.symbols,&facts).is_none());
                assert!(generic_argument_match_score(&actual,&target,&source.symbols,&facts).is_none());
            }
        }
        // Java allows unboxing followed by widening, independently of the
        // forbidden primitive-widen-then-box path above.
        for name in ["Integer","java.lang.Integer"] {
            let actual = JavaType::Named {name:name.into(),args:vec![]};
            let target = JavaType::Primitive(PrimitiveType::Long);
            assert!(java_type_applicability(&actual,&target,&source.symbols,&facts).is_ok());
            assert!(java_type_match_score(&actual,&target,&source.symbols,&facts).is_some());
            assert!(generic_argument_match_score(&actual,&target,&source.symbols,&facts).is_some());
        }
    }

    #[test]
    fn resolver_owner_identity_boxing_constructor_selection_keeps_object_and_number() {
        use crate::java_ir::JavaType;
        let fixtures = [
            ("boxing_int_long_object_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_long_object_short.java"),Some("Object")),
            ("boxing_int_long_object_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_long_object_qualified.java"),Some("Object")),
            ("boxing_byte_integer_object_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_byte_integer_object_short.java"),Some("Object")),
            ("boxing_byte_integer_object_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_byte_integer_object_qualified.java"),Some("Object")),
            ("boxing_int_integer_object_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_integer_object_short.java"),Some("Integer")),
            ("boxing_int_integer_object_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_integer_object_qualified.java"),Some("Integer")),
            ("boxing_double_number_object_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_double_number_object_short.java"),Some("Number")),
            ("boxing_double_number_object_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_double_number_object_qualified.java"),Some("Number")),
            ("boxing_byte_integer_reject_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_byte_integer_reject_short.java"),None),
            ("boxing_byte_integer_reject_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_byte_integer_reject_qualified.java"),None),
            ("boxing_int_constant_byte_object_short",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_constant_byte_object_short.java"),Some("Object")),
            ("boxing_int_constant_byte_object_qualified",include_str!("../tests/fixtures/resolver_owner_identity/boxing_int_constant_byte_object_qualified.java"),Some("Object")),
            ("unbox_integer_long_short",include_str!("../tests/fixtures/resolver_owner_identity/unbox_integer_long_short.java"),Some("long")),
            ("unbox_integer_long_qualified",include_str!("../tests/fixtures/resolver_owner_identity/unbox_integer_long_qualified.java"),Some("long")),
        ];
        for (name,source,expected) in fixtures {
            let selected = owner_identity_fixture_new(source);
            let Some(expected) = expected else {
                assert!(selected.is_none(),"{name}: widening then boxing must be rejected");
                continue;
            };
            let selected = selected.unwrap_or_else(||panic!("{name}: valid constructor"));
            assert_eq!(selected.params.len(),1);
            if expected == "long" {
                assert_eq!(selected.params[0].ty,JavaType::Primitive(crate::java_ir::PrimitiveType::Long),"{name}");
            } else {
                let JavaType::Named {name:target,args} = &selected.params[0].ty else {panic!("{name}: wrapper/reference target")};
                assert!(args.is_empty());
                assert!(target == expected || target == &format!("java.lang.{expected}"),"{name}: selected {target}");
            }
        }
    }

    fn owner_identity_source_capability(name: &str) -> crate::facts::TypeCapabilityOverride {
        crate::facts::TypeCapabilityOverride {
            type_name:name.into(),copy:None,clone:None,string_like:None,sequence_like:None,
            implements:vec![],extends:None,final_type:None,object_safe_trait:None,
            provenance:crate::facts::FactProvenance::ParsedSource,
        }
    }

    #[test]
    fn resolver_owner_identity_boxing_checks_both_source_endpoints() {
        use super::*;
        let source = source_symbols_from_program(&crate::parser::parse_java_source(
            "package p; class Integer {} class Object {} class Number {}"
        ).program);
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let int = JavaType::Primitive(PrimitiveType::Int);
        let named = |name:&str| JavaType::Named {name:name.into(),args:vec![]};
        for (actual, target) in [
            (named("p.Integer"),int.clone()),
            (named("p.Integer"),named("java.lang.Number")),
            (int.clone(),named("p.Integer")),
            (int.clone(),named("p.Number")),
            (int.clone(),named("p.Object")),
        ] {
            assert!(java_type_applicability(&actual,&target,&source.symbols,&facts).is_err(), "{actual:?} -> {target:?}");
            assert!(java_type_match_score(&actual,&target,&source.symbols,&facts).is_none());
            assert!(generic_argument_match_score(&actual,&target,&source.symbols,&facts).is_none());
        }
        // Source leaf declarations do not replace explicitly qualified JDK
        // boxing targets or unboxing owners.
        for (actual,target) in [
            (int.clone(),named("java.lang.Integer")),
            (int.clone(),named("java.lang.Number")),
            (int.clone(),named("java.lang.Object")),
            (named("java.lang.Integer"),int),
        ] {
            assert!(java_type_applicability(&actual,&target,&source.symbols,&facts).is_ok(), "{actual:?} -> {target:?}");
            assert!(java_type_match_score(&actual,&target,&source.symbols,&facts).is_some());
        }
    }

    #[test]
    fn resolver_owner_identity_adapter_uses_source_facts_without_capturing_native_metadata() {
        use super::*;
        let source = source_symbols_from_program(&crate::parser::parse_java_source("class Empty {}").program);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.type_capability_overrides.push(owner_identity_source_capability("String"));
        let named = |name:&str| JavaType::Named {name:name.into(),args:vec![]};
        let source_string = named("String");
        let sequence = named("java.lang.CharSequence");
        assert!(java_type_applicability(&source_string,&sequence,&source.symbols,&facts).is_err());
        assert!(java_type_match_score(&source_string,&sequence,&source.symbols,&facts).is_none());
        // An unrelated source leaf capability is not authority over the fully
        // qualified native String owner, including the builtin adapter's short
        // metadata spelling. Intrinsic String retains its language owner too.
        for actual in [named("java.lang.String"),JavaType::String] {
            assert!(java_type_applicability(&actual,&sequence,&source.symbols,&facts).is_ok());
            assert!(java_type_match_score(&actual,&sequence,&source.symbols,&facts).is_some());
        }
        facts.external_conversion_adapter_facts.push(crate::facts::ExternalConversionAdapterFact {
            from_type:"String".into(),to_type:"java.lang.CharSequence".into(),
            kind:crate::facts::ExternalConversionAdapterKind::Into,
            provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(java_type_applicability(&source_string,&sequence,&source.symbols,&facts).is_ok(), "exact source override stays authoritative");
        assert!(java_type_match_score(&source_string,&sequence,&source.symbols,&facts).is_some());
        facts.type_capability_overrides.push(owner_identity_source_capability("p.String"));
        facts.type_capability_overrides.push(owner_identity_source_capability("q.String"));
        facts.external_conversion_adapter_facts.push(crate::facts::ExternalConversionAdapterFact {
            from_type:"q.String".into(),to_type:"java.lang.CharSequence".into(),
            kind:crate::facts::ExternalConversionAdapterKind::Into,
            provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(!explicit_adapter_endpoint_matches("p.String","q.String",&source.symbols,&facts));
        assert!(java_type_applicability(&named("p.String"),&sequence,&source.symbols,&facts).is_err(), "leaf aliases are not exact source overrides");
        // When the actual source declarations are available, their controlled
        // canonical/short aliases remain valid for an explicit override.
        let source = source_symbols_from_program(&crate::parser::parse_java_source("package p; class String {}").program);
        assert!(explicit_adapter_endpoint_matches("p.String","String",&source.symbols,&facts));
        let mut exact = crate::stdlib::rust_stdlib_signature_facts();
        exact.external_conversion_adapter_facts.push(crate::facts::ExternalConversionAdapterFact {
            from_type:"p.String".into(),to_type:"java.lang.CharSequence".into(),
            kind:crate::facts::ExternalConversionAdapterKind::Into,
            provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(java_type_applicability(&named("p.String"),&sequence,&source.symbols,&exact).is_ok());
    }

    #[test]
    fn resolver_owner_identity_array_reference_targets_obey_native_authority() {
        use super::*;
        let source = source_symbols_from_program(&crate::parser::parse_java_source("class Empty {}").program);
        let normal = crate::stdlib::rust_stdlib_signature_facts();
        let array = JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)));
        for name in ["Object","java.lang.Object","Cloneable","java.lang.Cloneable","Serializable","java.io.Serializable"] {
            let target = JavaType::Named {name:name.into(),args:vec![]};
            assert!(java_type_applicability(&array,&target,&source.symbols,&normal).is_ok(), "default {name}");
            assert!(java_type_match_score(&array,&target,&source.symbols,&normal).is_some());
            let mut denied = normal.clone();
            denied.hierarchy_overrides.push(crate::facts::HierarchyOverride {
                type_name:name.into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,
                provenance:crate::facts::FactProvenance::UserOverride,
            });
            assert!(java_type_applicability(&array,&target,&source.symbols,&denied).is_err(), "veto {name}");
            assert!(java_type_match_score(&array,&target,&source.symbols,&denied).is_none());
            let mut parsed = normal.clone();
            parsed.type_capability_overrides.push(owner_identity_source_capability(name));
            assert!(java_type_applicability(&array,&target,&source.symbols,&parsed).is_err(), "source fact {name}");
            assert!(java_type_match_score(&array,&target,&source.symbols,&parsed).is_none());
        }
    }

    #[test]
    fn primitive_arrays_are_objects_without_element_boxing_or_widening() {
        use super::*;
        let parsed = crate::parser::parse_java_source("class Empty {}");
        let source = source_symbols_from_program(&parsed.program);
        let facts = FactSet::default();
        let int_array = crate::parser::parse_type("int[]");
        for target in ["Object[]", "Integer[]", "Number[]", "long[]", "double[]"] {
            let target = crate::parser::parse_type(target);
            assert!(java_type_applicability(&int_array, &target, &source.symbols, &facts).is_err());
            assert!(java_type_match_score(&int_array, &target, &source.symbols, &facts).is_none());
            assert!(
                generic_argument_match_score(&int_array, &target, &source.symbols, &facts)
                    .is_none()
            );
        }
        for target in ["Object", "Cloneable", "java.io.Serializable", "int[]"] {
            let target = crate::parser::parse_type(target);
            assert!(java_type_applicability(&int_array, &target, &source.symbols, &facts).is_ok());
            assert!(java_type_match_score(&int_array, &target, &source.symbols, &facts).is_some());
        }
        let object_array = crate::parser::parse_type("Object[]");
        let param = Param {
            name: "values".into(),
            source_name: "values".into(),
            ty: object_array.clone(),
            is_varargs: true,
            binding: None,
        };
        assert_eq!(
            overload_applicability_report(&[param.clone()], &[int_array], &source).mode(),
            Some(OverloadApplicabilityMode::VariableArity)
        );
        assert_eq!(
            overload_applicability_report(&[param], &[object_array], &source).mode(),
            Some(OverloadApplicabilityMode::FixedArity)
        );
        // Nested primitive arrays are reference-valued components.
        assert!(
            java_type_applicability(
                &crate::parser::parse_type("int[][]"),
                &crate::parser::parse_type("Object[]"),
                &source.symbols,
                &facts
            )
            .is_ok()
        );
    }

    #[test]
    fn method_reference_unbound_varargs_receiver_is_independent_of_packed_arity() {
        let parsed = crate::parser::parse_java_source(
            "interface Base { int read(int... values); }",
        );
        let symbols = super::source_symbols_from_program(&parsed.program);
        let env = crate::types::TypeEnv::new();
        let base = crate::parser::parse_hierarchy_type("Base");
        let integer = crate::parser::parse_hierarchy_type("Integer");
        for inputs in [vec![base.clone()], vec![base, integer.clone(), integer]] {
            let call = super::resolve_source_method_reference_with_input_types(
                "Base", "read", &inputs, "Base", &symbols, &env,
                &crate::facts::FactSet::default(),
            ).expect("unbound varargs reference must select its method");
            assert!(super::source_method_reference_receiver_is_input(
                "Base", None, &call, &symbols, &env,
            ));
            assert_eq!(call.arg_coercions.len(), inputs.len() - 1);
            assert_eq!(call.arg_target_types.len(), 1);
        }
    }

    #[test]
    fn method_reference_import_owner_does_not_become_a_lexical_suffix() {
        let imported = crate::parser::parse_java_source(
            "package q; public class Base { public static int pick(int x) { return x; } }",
        );
        let host = crate::parser::parse_java_source(
            "class Host { static class q { static class Base { static int pick(int x) { return x+1; } } } }",
        );
        let mut program = imported.program;
        program.package = None;
        program.types.extend(host.program.types);
        let symbols = super::source_symbols_from_program(&program);
        let mut env = crate::types::TypeEnv::new();
        env.insert_static_type_alias("Base", "q.Base");
        let input = crate::java_ir::JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        let selected = super::resolve_source_method_reference_with_input_types(
            "Base", "pick", &[input], "Host", &symbols, &env,
            &crate::facts::FactSet::default(),
        ).expect("imported method must resolve");
        assert_eq!(selected.declaring_type, symbols.source_type_name("q.Base"));
        assert_ne!(selected.declaring_type, "Host.q.Base");
    }

    #[test]
    fn exact_functional_creation_cast_keeps_source_and_native_sam_identity() {
        let parsed = crate::parser::parse_java_source(
            "package p; class Host { interface IntGet { int get(); } }",
        );
        let symbols = super::source_symbols_from_program(&parsed.program);
        let env = crate::types::TypeEnv::new();
        let facts = crate::facts::FactSet::default();
        let parse = crate::parser::parse_hierarchy_type;
        for (cast, target) in [
            ("IntGet", parse("p.Host.IntGet")),
            ("p.Host.IntGet", parse("IntGet")),
            ("IntSupplier", parse("java.util.function.IntSupplier")),
            ("java.util.function.IntSupplier", parse("IntSupplier")),
            ("IntSupplier", crate::types::nullable_java_type(parse("java.util.function.IntSupplier"))),
            ("Consumer<? super Integer>", parse("java.util.function.Consumer<? super Integer>")),
        ] {
            let argument = crate::java_ir::Expr::Cast { origin: Default::default(),
                ty: parse(cast),
                expr: Box::new(crate::java_ir::Expr::MethodReference { origin: Default::default(),
                    target: "Host".into(),
                    method: "value".into(),
                    receiver: None,
                }),
            };
            let selected = super::exact_functional_creation_cast_inner(
                &argument, &target, "Host", &symbols, &env, &facts,
            ).unwrap_or_else(|| panic!("exact creation cast {cast} -> {target:?}"));
            let crate::java_ir::Expr::Cast { expr, .. } = &argument else { unreachable!() };
            assert!(std::ptr::eq(selected, expr.as_ref()));
        }
        let lambda = crate::java_ir::Expr::Cast { origin: Default::default(),
            ty: parse("IntSupplier"),
            expr: Box::new(crate::java_ir::Expr::Lambda { origin: Default::default(),
                params: Vec::new(),
                body: crate::java_ir::LambdaBody::Expr(Box::new(
                    crate::parser::parse_expr("1"),
                )),
            }),
        };
        assert!(super::exact_functional_creation_cast_inner(
            &lambda, &parse("java.util.function.IntSupplier"), "Host", &symbols, &env, &facts,
        ).is_some());
    }

    #[test]
    fn functional_creation_cast_rejects_distinct_descriptors_and_non_creation_casts() {
        let parsed = crate::parser::parse_java_source(
            "class Host { interface IntGet { int get(); } interface Optional<T> { int get(); } static class IntSupplier { int get() { return 1; } } }",
        );
        let symbols = super::source_symbols_from_program(&parsed.program);
        let env = crate::types::TypeEnv::new();
        let facts = crate::facts::FactSet::default();
        let parse = crate::parser::parse_hierarchy_type;
        for (cast, target) in [
            ("Supplier<Number>", "Supplier<Integer>"),
            ("Consumer<Number>", "Consumer<? super Integer>"),
            ("Supplier<Integer>", "Supplier<? extends Number>"),
            ("IntGet", "java.util.function.IntSupplier"),
            ("IntSupplier", "java.util.function.IntSupplier"),
            ("other.IntSupplier", "java.util.function.IntSupplier"),
            ("UnaryOperator<Integer>", "Function<Integer, Integer>"),
            ("java.util.function.IntSupplier", "Optional<java.util.function.IntSupplier>"),
        ] {
            let argument = crate::java_ir::Expr::Cast { origin: Default::default(),
                ty: parse(cast),
                expr: Box::new(crate::parser::parse_expr("Host::value")),
            };
            assert!(super::exact_functional_creation_cast_inner(
                &argument, &parse(target), "Host", &symbols, &env, &facts,
            ).is_none(), "different descriptor {cast} -> {target}");
        }
        let intersection = crate::java_ir::Expr::Cast { origin: Default::default(),
            ty: crate::java_ir::JavaType::Intersection(vec![
                parse("java.util.function.IntSupplier"), parse("java.io.Serializable"),
            ]),
            expr: Box::new(crate::parser::parse_expr("Host::value")),
        };
        assert!(super::exact_functional_creation_cast_inner(
            &intersection, &parse("java.util.function.IntSupplier"), "Host", &symbols, &env, &facts,
        ).is_none());
        let stored = crate::java_ir::Expr::Cast { origin: Default::default(),
            ty: parse("java.util.function.IntSupplier"),
            expr: Box::new(crate::java_ir::Expr::Var("stored".into(), Default::default())),
        };
        assert!(super::exact_functional_creation_cast_inner(
            &stored, &parse("java.util.function.IntSupplier"), "Host", &symbols, &env, &facts,
        ).is_none());
    }

    #[test]
    fn exact_functional_creation_cast_preserves_selected_import_owner() {
        let imported = crate::parser::parse_java_source(
            "package q; public interface Base { int get(); }",
        );
        let host = crate::parser::parse_java_source(
            "class Host { static class q { interface Base { long get(); } } }",
        );
        let mut program = imported.program;
        program.package = None;
        program.types.extend(host.program.types);
        let symbols = super::source_symbols_from_program(&program);
        let mut env = crate::types::TypeEnv::new();
        env.insert_static_type_alias("Base", "q.Base");
        let parse = crate::parser::parse_hierarchy_type;
        let cast = |ty: &str| crate::java_ir::Expr::Cast { origin: Default::default(),
            ty: parse(ty),
            expr: Box::new(crate::parser::parse_expr("Host::value")),
        };
        assert!(super::exact_functional_creation_cast_inner(
            &cast("Base"), &parse("q.Base"), "Host", &symbols, &env,
            &crate::facts::FactSet::default(),
        ).is_some());
        assert!(super::exact_functional_creation_cast_inner(
            &cast("q.Base"), &parse("q.Base"), "Host", &symbols, &env,
            &crate::facts::FactSet::default(),
        ).is_none(), "written q.Base resolves lexically, unlike the selected import owner");
    }

    #[test]
    fn source_symbol_import_aliases_retain_original_canonical_and_binary_owners() {
        let parsed = crate::parser::parse_java_source(
            "package origin.names; class Owner { static int pick(int x) { return x; } static int pick(int x, int y) { return x+y; } static class Nested {} }",
        );
        let mut merged = parsed.program.clone();
        merged.package = None;
        let symbols = super::source_symbols_from_program(&merged);
        assert_eq!(symbols.source_type_name("origin.names.Owner"), "Owner");
        assert_eq!(
            symbols.source_type_name("origin.names.Owner.Nested"),
            "Owner.Nested"
        );
        assert_eq!(
            symbols.source_type_name("origin.names.Owner$Nested"),
            "Owner.Nested"
        );
        let mut env = crate::types::TypeEnv::new();
        env.insert_static_type_alias("Owner", "origin.names.Owner");
        let int = crate::java_ir::JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        for inputs in [vec![int.clone()], vec![int.clone(), int]] {
            let selected = super::resolve_source_method_reference_with_input_types(
                "Owner",
                "pick",
                &inputs,
                "Owner",
                &symbols,
                &env,
                &crate::facts::FactSet::default(),
            )
            .expect("import must select the original source overload");
            assert_eq!(selected.arg_target_types.len(), inputs.len());
            assert!(selected.rust_name.starts_with("pick_int"));
        }
    }

    #[test]
    fn number_platform_defaults_are_idempotent_source_methods_and_resolved_edges() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/numbers/InheritedNumberConversionsProbe.java"
        ));
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let root = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "SmallNumber")
            .unwrap();
        for name in ["byteValue", "shortValue"] {
            let method = root
                .members
                .iter()
                .find_map(|member| match member {
                    crate::java_ir::Member::Method(method)
                        if method.name == name && method.params.is_empty() =>
                    {
                        Some(method)
                    }
                    _ => None,
                })
                .unwrap();
            let crate::java_ir::Stmt::Return(Some(crate::java_ir::Expr::Cast { expr, .. })) =
                &method.body.as_ref().unwrap().statements[0]
            else {
                panic!("missing narrowing body");
            };
            let crate::java_ir::Expr::Call {
                resolved: Some(call),
                ..
            } = expr.as_ref()
            else {
                panic!("unresolved delegation");
            };
            assert_eq!(call.declaring_type, "SmallNumber");
            assert_eq!(call.rust_name, "int_value");
        }
        let again =
            super::resolve_program(&resolved.program, crate::diagnostics::DiagnosticBag::new());
        let root_again = again
            .program
            .types
            .iter()
            .find(|ty| ty.name == "SmallNumber")
            .unwrap();
        assert_eq!(root.members.len(), root_again.members.len());
        let abstract_root = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "AbstractNumber")
            .unwrap();
        assert_eq!(abstract_root.members.iter().filter(|member| matches!(member,
            crate::java_ir::Member::Method(method) if method.modifiers.contains(&crate::java_ir::Modifier::Abstract) && method.body.is_none()
        )).count(), 4);
    }

    #[test]
    fn number_platform_defaults_do_not_replace_source_or_imported_lookalikes() {
        for source in [
            "class Number { int intValue() { return 0; } } class Child extends Number {}",
            "class Outer { static class Number {} static class Child extends Number {} }",
            "import vendor.Number; class Child extends Number {}",
        ] {
            let parsed = crate::parser::parse_java_source(source);
            let mut program = parsed.program;
            super::qualify_nested_type_names(&mut program);
            let symbols = super::ProgramSymbols::from_program(&program);
            let before = program.clone();
            super::materialize_platform_number_defaults(&mut program, &symbols);
            assert_eq!(program, before, "{source}");
        }
    }

    #[test]
    fn number_defaults_resolve_in_declaration_only_support_programs() {
        let parsed = crate::parser::parse_java_source(
            "class Numeric extends java.lang.Number { public int intValue(){return 255;} public long longValue(){return 255;} public float floatValue(){return 255;} public double doubleValue(){return 255;} }",
        );
        let symbols = super::source_symbols_from_program(&parsed.program);
        let mut summary = parsed.program;
        for member in &mut summary.types[0].members {
            if let crate::java_ir::Member::Method(method) = member {
                method.body = None;
            }
        }
        super::assign_rust_names_to_context_program(&mut summary);
        let resolved =
            super::resolve_program_with_source_symbols(&summary, parsed.diagnostics, &symbols);
        assert!(!resolved.diagnostics.has_errors());
        let methods = resolved.program.types[0]
            .members
            .iter()
            .filter_map(|member| match member {
                crate::java_ir::Member::Method(method)
                    if matches!(method.name.as_str(), "byteValue" | "shortValue") =>
                {
                    Some(method)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(methods.len(), 2);
        assert!(methods.iter().all(|method| method.body.is_some()));
    }

    #[test]
    fn anonymous_implicit_enclosing_captures_respect_scoped_and_inherited_bindings() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Parent { int read(int value) { return value; } }
class Holder<T> extends Parent {
    interface Action { int get(); }
    public int hashCode() { return 7; }
    Action outer() { return new Action() { public int get() { return read(2); } }; }
    Action helper() { return new Action() {
        int read(double value) { return (int) value; }
        public int get() { return read(2); }
    }; }
    Parent inherited() { return new Parent() { int other() { return read(2); } }; }
    Action object() { return new Action() { public int get() { return hashCode(); } }; }
}
interface NestedAction { int get(); }
class ZOuter extends Parent {
    class AInner extends Parent {
        NestedAction nearest() { return new NestedAction() {
            public int get() { return ZOuter.this.read(1) + read(2); }
        }; }
    }
}
"#,
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut observed = std::collections::BTreeSet::new();
        for owner in resolved
            .facts
            .captures
            .owners
            .iter()
            .filter(|owner| owner.kind == crate::facts::CaptureOwnerKind::AnonymousClass)
        {
            let crate::facts::CaptureOrigin::Method { method_name, .. } = &owner.origin else {
                panic!("{owner:?}");
            };
            observed.insert(method_name.as_str());
            let captures = owner
                .captures
                .iter()
                .filter(|capture| capture.source == crate::facts::CaptureSource::OuterThis)
                .collect::<Vec<_>>();
            if method_name == "outer" {
                assert_eq!(captures.len(), 1, "{owner:?}");
                assert_eq!(
                    captures[0].ty,
                    crate::parser::parse_hierarchy_type("Holder<T>")
                );
            } else if method_name == "nearest" {
                assert_eq!(captures.len(), 2, "{owner:?}");
                let types = captures
                    .iter()
                    .map(|capture| capture.ty.clone())
                    .collect::<Vec<_>>();
                assert!(
                    types.contains(&crate::parser::parse_hierarchy_type("ZOuter")),
                    "{owner:?}"
                );
                assert!(
                    types.contains(&crate::parser::parse_hierarchy_type("ZOuter.AInner")),
                    "{owner:?}"
                );
            } else {
                assert!(captures.is_empty(), "{owner:?}");
            }
        }
        assert_eq!(
            observed,
            std::collections::BTreeSet::from(["outer", "helper", "inherited", "object", "nearest"])
        );
    }

    #[test]
    fn qualified_enclosing_capture_retains_generic_receiver_without_field_evidence() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Holder<T> {
    interface Action { void run(); }
    Action make() { return new Action() {
        public void run() { Holder<T> owner = Holder.this; }
    }; }
}
"#,
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let captures = resolved
            .facts
            .captures
            .owners
            .iter()
            .filter(|owner| owner.kind == crate::facts::CaptureOwnerKind::AnonymousClass)
            .flat_map(|owner| &owner.captures)
            .filter(|capture| capture.source == crate::facts::CaptureSource::OuterThis)
            .collect::<Vec<_>>();
        assert_eq!(captures.len(), 1, "{captures:?}");
        assert_eq!(
            captures[0].ty,
            crate::parser::parse_hierarchy_type("Holder<T>")
        );
        assert!(captures[0].effectively_final);
    }

    #[test]
    fn anonymous_inherited_generic_fields_keep_specialized_types() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base<T> { T inherited; }
class Probe {
    static int tag(int value) { return 1; }
    static int tag(String value) { return 2; }
    static Base<String> make(int inherited) {
        return new Base<String>() {
            int score() { return tag(inherited) + tag(this.inherited); }
        };
    }
}
"#,
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut targets = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
            if let crate::java_ir::Expr::Call { name, resolved, .. } = expr
                && name == "tag"
            {
                targets.push(
                    resolved
                        .as_ref()
                        .expect("overload must resolve")
                        .rust_name
                        .clone(),
                );
            }
        });
        assert_eq!(targets, ["tag_string", "tag_string"]);
    }

    #[test]
    fn anonymous_fields_resolve_in_their_own_lexical_scope() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/numbers/AnonymousFieldScopeProbe.java"
        ));
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut targets = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
            if let crate::java_ir::Expr::Call { name, resolved, .. } = expr
                && name == "tag"
            {
                let target = resolved
                    .as_ref()
                    .expect("overload must resolve, not fall back");
                targets.push(target.rust_name.clone());
            }
        });
        assert_eq!(
            targets,
            [
                "tag_double",
                "tag_double",
                "tag_double",
                "tag_int",
                "tag_int",
                "tag_int",
                "tag_double",
                "tag_int",
                "tag_double",
            ]
        );
    }

    #[test]
    fn explicit_imported_value_fields_bind_before_receiver_inference() {
        let parsed = crate::parser::parse_java_source(
            "import static dep.Constants.LIMIT; import static dep.Constants.VALUE; class Probe { static int value() { return LIMIT; } static int parameter(int LIMIT) { return LIMIT; } static int local() { int LIMIT = 3; return LIMIT; } static String text() { return VALUE.toString(); } } class Shadow { static int LIMIT = 4; static int value() { return LIMIT; } }",
        );
        let pack = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.constants dep.Constants rust-crate-mapping mapped target=dep_runtime\nexternal-pack-field dep.constants dep.Constants LIMIT mapped type=int value=dep_runtime::limit()\nexternal-pack-field dep.constants dep.Constants VALUE mapped type=dep.Widget value=dep_runtime::value()\n",
        );
        assert!(!pack.diagnostics().has_errors());
        let resolved = super::resolve_program_with_source_program_and_facts(
            &parsed.program,
            parsed.diagnostics,
            &parsed.program,
            pack.facts(),
        );
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut checked = 0;
        for ty in &resolved.program.types {
            for member in &ty.members {
                let crate::java_ir::Member::Method(method) = member else {
                    continue;
                };
                let Some(crate::java_ir::Stmt::Return(Some(value))) =
                    method.body.as_ref().and_then(|body| body.statements.last())
                else {
                    continue;
                };
                if ty.name == "Probe" && method.name == "value" {
                    assert!(
                        matches!(value, crate::java_ir::Expr::FieldAccess(owner, field, _) if matches!(owner.as_ref(), crate::java_ir::Expr::Var(name, _) if name == "dep.Constants") && field == "LIMIT")
                    );
                } else if method.name == "text" {
                    assert!(
                        matches!(value, crate::java_ir::Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), crate::java_ir::Expr::FieldAccess(_, field, _) if field == "VALUE"))
                    );
                } else {
                    assert!(
                        matches!(value, crate::java_ir::Expr::Var(name, _) if name == "LIMIT"),
                        "{}::{}: {value:?}",
                        ty.name,
                        method.name
                    );
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 5);
        assert!(resolved.facts.unresolved_target_facts.iter().any(|fact| {
            fact.target_name == "toString"
                && matches!(&fact.receiver_type, Some(crate::java_ir::JavaType::Named { name, .. }) if name == "Widget" || name == "dep.Widget")
        }), "{:?}", resolved.facts.unresolved_target_facts);
    }

    #[test]
    fn explicit_generic_substitution_handles_solved_unknown_binders() {
        use super::substitute_method_type_variables;
        use crate::java_ir::JavaType;
        let substitutions = std::collections::HashMap::from([("T".to_string(), JavaType::String)]);
        for binder in [
            JavaType::Unknown("T".into()),
            JavaType::Named {
                name: "T".into(),
                args: vec![],
            },
        ] {
            let nullable = crate::types::optional_java_type(binder);
            assert_eq!(
                substitute_method_type_variables(&nullable, &substitutions),
                crate::types::optional_java_type(JavaType::String),
            );
        }
        assert_eq!(
            substitute_method_type_variables(&JavaType::Unknown("Other".into()), &substitutions),
            JavaType::Unknown("Other".into()),
        );
    }

    #[test]
    fn lambda_receiver_captures_keep_owner_binders_and_respect_shadowing() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.function.*;
            class Captures<T> {
                T field;
                static int count;
                T read() { return field; }
                Supplier<T> implicit() { return () -> read(); }
                Supplier<T> explicit() { return () -> this.field; }
                Supplier<T> fieldOnly() { return () -> field; }
                Supplier<T> shadow(T field) { return () -> field; }
                static Supplier<Integer> staticOnly() { return () -> count; }
            }
        "#,
        );
        let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
        for (method, expected) in [
            ("implicit", true),
            ("explicit", true),
            ("fieldOnly", true),
            ("shadow", false),
            ("staticOnly", false),
        ] {
            let captures = resolved.facts.captures.owners.iter().filter(|owner| {
                matches!(&owner.origin, crate::facts::CaptureOrigin::Method { method_name, .. } if method_name == method)
            }).flat_map(|owner| &owner.captures).filter(|capture| capture.source == crate::facts::CaptureSource::This).collect::<Vec<_>>();
            assert_eq!(!captures.is_empty(), expected, "{method}: {captures:?}");
            for capture in captures {
                assert_eq!(
                    capture.ty,
                    crate::java_ir::JavaType::Named {
                        name: "Captures".into(),
                        args: vec![crate::java_ir::JavaType::Named {
                            name: "T".into(),
                            args: Vec::new()
                        }],
                    }
                );
            }
        }
    }

    #[test]
    fn jdk_self_comparable_bounds_keep_invariant_arguments() {
        for (bound, succeeds) in [("String", true), ("Integer", false)] {
            let source = format!(
                "class Calls {{ static <T extends Comparable<{bound}>> int compare(T value) {{ return 0; }} static int run() {{ return compare(\"a\"); }} }}"
            );
            let parsed = crate::parser::parse_java_source(&source);
            let resolved = resolve_program(&parsed.program, parsed.diagnostics);
            assert_eq!(
                !resolved.diagnostics.has_errors(),
                succeeds,
                "{bound}: {:?}",
                resolved.diagnostics
            );
        }
    }

    #[test]
    fn selected_signature_substitution_keeps_native_subtype_inference() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.*;
class Calls {
    static <T> T first(List<T> values) { return values.get(0); }
    static <K,V> V value(Map<K,V> values) { return values.get(null); }
    static void run(ArrayList<String> list, HashMap<Integer, String> map) {
        first(list); value(map);
    }

}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let method = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "run" => Some(method),
                _ => None,
            })
            .unwrap();
        let mut calls = 0;
        for stmt in &method.body.as_ref().unwrap().statements {
            if let Stmt::Expr(Expr::Call {
                resolved: Some(call),
                ..
            }) = stmt
            {
                assert_eq!(call.return_type, JavaType::String, "{call:?}");
                calls += 1;
            }
        }
        assert_eq!(calls, 2);
    }

    #[test]
    fn selected_signature_substitution_aligns_nullable_constructors_not_argument_positions() {
        let plain = crate::parser::parse_type("Pair<A, B>");
        let formal = crate::parser::parse_type("Pair<? super V, ? super E>");
        for (formal, actual) in [
            (
                formal.clone(),
                crate::types::optional_java_type(plain.clone()),
            ),
            (crate::types::optional_java_type(formal), plain),
        ] {
            let mut substitutions = std::collections::HashMap::new();
            super::collect_type_substitutions(
                &formal,
                &actual,
                &mut substitutions,
                None,
                Some(&["V".into(), "E".into()]),
            );
            assert_eq!(
                substitutions.get("V"),
                Some(&crate::parser::parse_type("A"))
            );
            assert_eq!(
                substitutions.get("E"),
                Some(&crate::parser::parse_type("B"))
            );
        }
    }

    #[test]
    fn selected_signature_substitution_rejects_unrelated_or_partial_generic_positions() {
        for actual in ["Other<A, B>", "Pair<A>", "right.Pair<A, B>"] {
            let mut substitutions = std::collections::HashMap::new();
            super::collect_type_substitutions(
                &crate::parser::parse_hierarchy_type("left.Pair<V, E>"),
                &crate::parser::parse_hierarchy_type(actual),
                &mut substitutions,
                None,
                Some(&["V".into(), "E".into()]),
            );
            assert!(substitutions.is_empty(), "{actual}: {substitutions:?}");
        }
    }

    #[test]
    fn selected_signature_substitution_keeps_real_optional_and_whole_binder_arguments() {
        for (formal, actual, expected) in [
            (
                "T",
                "java.util.Optional<String>",
                "java.util.Optional<String>",
            ),
            (
                "java.util.Optional<T>",
                "java.util.Optional<String>",
                "String",
            ),
        ] {
            let mut substitutions = std::collections::HashMap::new();
            super::collect_type_substitutions(
                &crate::parser::parse_hierarchy_type(formal),
                &crate::parser::parse_hierarchy_type(actual),
                &mut substitutions,
                None,
                Some(&["T".into()]),
            );
            assert_eq!(
                substitutions.get("T"),
                Some(&crate::parser::parse_hierarchy_type(expected))
            );
        }
    }

    #[test]
    fn native_collection_diamond_keeps_context_for_capability_inference() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.*;
class Factory {
    static <T> Set<T> set() { return new LinkedHashSet<>(); }
    static <T> List<T> list() { return new ArrayList<>(); }
    static <K,V> Map<K,V> map() { return new HashMap<>(); }
    static Set raw() { return new LinkedHashSet(); }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        for member in &resolved.program.types[0].members {
            let Member::Method(method) = member else {
                continue;
            };
            let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
                panic!("expected factory return");
            };
            let actual = infer_expr_type(expr, &TypeEnv::default());
            let JavaType::Named { args, .. } = actual else {
                panic!("{actual:?}")
            };
            let expected = match method.name.as_str() {
                "set" | "list" => vec!["T"],
                "map" => vec!["K", "V"],
                "raw" => vec![],
                other => panic!("unexpected {other}"),
            };
            assert_eq!(
                args,
                expected
                    .into_iter()
                    .map(|name| JavaType::Named {
                        name: name.into(),
                        args: vec![],
                    })
                    .collect::<Vec<_>>(),
                "{}",
                method.name
            );
        }
    }
    use super::*;

    #[test]
    fn imported_nested_factory_result_survives_source_context_inference() {
        let mut factory = crate::parser::parse_java_source(
            r#"package factory;
import java.util.Set;
public class Languages {
    public static class LanguageSet {
        public static LanguageSet from(Set<String> values) { return new LanguageSet(); }
    }
}"#,
        ).program;
        let mut caller = crate::parser::parse_java_source(
            r#"package caller;
import java.util.HashSet;
import java.util.Arrays;
import factory.Languages.LanguageSet;
class Use {
    static int selected(LanguageSet value) { return 1; }
    static int selected(String value) { return 2; }
    static int run() { return selected(LanguageSet.from(new HashSet<>(Arrays.asList("x")))); }
}"#,
        ).program;
        crate::java_naming::record_source_type_names(factory.package.as_deref(), &mut factory.types);
        crate::java_naming::record_source_type_names(caller.package.as_deref(), &mut caller.types);
        let mut context = factory;
        crate::merge_program_context(&mut context, caller.clone());
        let symbols = source_symbols_from_program(&context);
        let resolved = resolve_program_with_source_symbols(&caller, DiagnosticBag::new(), &symbols);
        assert!(!resolved.diagnostics.has_errors(), "{:?}; aliases {:?}", resolved.diagnostics, symbols.symbols.canonical_type_names);
    }

    #[test]
    fn nested_covariant_factory_matches_instantiated_source_supertypes() {
        let parsed = crate::parser::parse_java_source(
            r#"
interface Product<T> {}
class Observation<E> {}
class Concrete<E> implements Product<Observation<E>> {}
interface Producer<P extends Product<?>> {}
class Factory<E> implements Producer<Concrete<E>> {}
class Holder<T> {
    Holder(Producer<? extends Product<T>> source) {}
}
class Use {
    Holder<Observation<String>> good() {
        return new Holder<Observation<String>>(new Factory<String>());
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let symbols = ProgramSymbols::from_program(&resolved.program);
        let named = |name: &str, args: Vec<JavaType>| JavaType::Named {
            name: name.into(),
            args,
        };
        let actual = named("Factory", vec![JavaType::String]);
        let target = |element| {
            named(
                "Producer",
                vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
                    named("Product", vec![named("Observation", vec![element])]),
                ))))],
            )
        };
        assert!(java_type_assignable(
            &actual,
            &target(JavaType::String),
            &symbols,
            &FactSet::default()
        ));
        assert!(!java_type_assignable(
            &actual,
            &target(named("Integer", vec![])),
            &symbols,
            &FactSet::default()
        ));
    }

    #[test]
    fn nested_parent_edges_keep_lexical_identity_and_generic_arguments() {
        let parsed = crate::parser::parse_java_source(
            r#"
class First {
    interface Child<X> extends Parent<X> {}
    interface Parent<T> { T value(); }
}
class Second {
    interface Parent<T> { int other(); }
    interface Child<X> extends Parent<X> {}
}
"#,
        );
        let mut program = parsed.program;
        qualify_nested_type_names(&mut program);
        let symbols = ProgramSymbols::from_program(&program);
        let methods = symbols.methods_for_hierarchy("First.Child");
        let inherited = methods
            .iter()
            .find(|method| method.java_name == "value")
            .unwrap();
        assert_eq!(inherited.declaring_type, "First.Parent");
        assert_eq!(
            inherited.return_type,
            JavaType::Named {
                name: "X".into(),
                args: vec![]
            }
        );
        assert!(!methods.iter().any(|method| method.java_name == "other"));
        assert!(
            symbols
                .methods_for_hierarchy("Second.Child")
                .iter()
                .any(|method| method.java_name == "other")
        );
        assert_eq!(
            symbols.source_supertype_args(
                &JavaType::Named {
                    name: "First.Child".into(),
                    args: vec![JavaType::String]
                },
                "First.Parent",
            ),
            Some(vec![JavaType::String])
        );
    }

    #[test]
    fn explicit_nested_type_import_retains_its_source_owner_identity() {
        let parsed = crate::parser::parse_java_source(
            r#"
import be.acme.CommandLineArguments.Arguments;
class Use {
    Arguments field;
    void consume(Arguments value) {}
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let use_ty = &resolved.program.types[0];
        let field_ty = use_ty.members.iter().find_map(|member| match member {
            Member::Field(field) => Some(&field.ty),
            _ => None,
        });
        let param_ty = use_ty.members.iter().find_map(|member| match member {
            Member::Method(method) => method.params.first().map(|param| &param.ty),
            _ => None,
        });
        let expected = JavaType::Named {
            name: "CommandLineArguments.Arguments".to_string(),
            args: Vec::new(),
        };
        assert_eq!(field_ty, Some(&expected));
        assert_eq!(param_ty, Some(&expected));
    }

    #[test]
    fn inherited_nested_type_uses_its_declaring_owner_identity() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {
    static enum Mode { FAST, SAFE }
}
class Child extends Base {
    void consume(Mode mode) {}
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let child = &resolved.program.types[1];
        let param_ty = child.members.iter().find_map(|member| match member {
            Member::Method(method) => method.params.first().map(|param| &param.ty),
            _ => None,
        });
        assert_eq!(
            param_ty,
            Some(&JavaType::Named {
                name: "Base.Mode".to_string(),
                args: Vec::new(),
            })
        );
    }

    #[test]
    fn imported_jdk_map_entry_implementation_is_qualified() {
        let parsed = crate::parser::parse_java_source(
            "import java.util.Map; class Holder { static class Entry implements Map.Entry<String, Integer> { public String getKey() { return null; } public Integer getValue() { return null; } public Integer setValue(Integer value) { return value; } } }",
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let entry = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(nested) => Some(nested),
                _ => None,
            })
            .expect("nested Entry");
        assert!(entry.implements[0].starts_with("java.util.Map.Entry<"));
    }

    #[test]
    fn source_map_shadows_imported_jdk_map_entry_implementation() {
        let parsed = crate::parser::parse_java_source(
            "import java.util.Map; class Holder { static class Map { interface Entry {} } static class Use implements Map.Entry {} }",
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let implementation = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(nested) if nested.name.ends_with(".Use") => Some(nested),
                _ => None,
            })
            .expect("nested implementation");
        assert_eq!(implementation.implements, vec!["Holder.Map.Entry"]);
    }

    #[test]
    fn sibling_qualified_nested_types_stay_concrete_in_local_declarations() {
        let parsed = crate::parser::parse_java_source(
            r#"
                class Use {
                    void use(VidMapping mapping) {
                        VidMapping.Builder builder = mapping.toBuilder();
                        FieldInfo.Builder field = builder.getFieldsBuilder();
                    }
                }
                class VidMapping {
                    Builder toBuilder() { return new Builder(); }
                    static class Builder {
                        FieldInfo.Builder getFieldsBuilder() { return new FieldInfo.Builder(); }
                    }
                }
                class FieldInfo { static class Builder {} }
            "#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let use_type = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Use")
            .expect("Use type");
        let method = use_type
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "use" => Some(method),
                _ => None,
            })
            .expect("use method");
        let body = method.body.as_ref().expect("use body");
        let declared = body
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::VarDecl { ty, .. } => Some(ty),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            declared,
            vec![
                &JavaType::Named {
                    name: "VidMapping.Builder".to_string(),
                    args: Vec::new(),
                },
                &JavaType::Named {
                    name: "FieldInfo.Builder".to_string(),
                    args: Vec::new(),
                },
            ]
        );
        let resolved_calls = body
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::VarDecl {
                    initializer: Some(Expr::Call { resolved, .. }),
                    ..
                } => resolved.as_ref(),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            resolved_calls
                .iter()
                .map(|call| call.return_type.clone())
                .collect::<Vec<_>>(),
            vec![
                JavaType::Named {
                    name: "VidMapping.Builder".to_string(),
                    args: Vec::new(),
                },
                JavaType::Named {
                    name: "FieldInfo.Builder".to_string(),
                    args: Vec::new(),
                },
            ]
        );

        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let local = signatures
            .required_method_signature(use_type, method)
            .locals()
            .iter()
            .find(|local| local.name() == "builder")
            .expect("builder local signature");
        assert_eq!(
            local.shape().java_ty(),
            JavaType::Named {
                name: "VidMapping.Builder".to_string(),
                args: Vec::new(),
            }
        );
        assert_eq!(
            local.shape().dispatch,
            crate::slot_shape::DispatchShape::Concrete,
            "dispatch requirements: {:?}\nrepresentation: {:?}",
            semantic
                .facts
                .dispatch_requirements_for("VidMapping.Builder"),
            representations.type_representation("VidMapping.Builder")
        );
    }

    #[test]
    fn source_class_named_path_wins_over_platform_facade_in_static_call_result() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Caller {
    void run(String raw) {
        Path path = raw == null ? null : IO.getPath(raw);
    }
}
class IO {
    static Path getPath(String raw) { return new Path(); }
}
class Path {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let caller = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Caller")
            .expect("Caller type");
        let method = caller
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "run" => Some(method),
                _ => None,
            })
            .expect("run method");
        let body = method.body.as_ref().expect("run body");
        let Stmt::VarDecl {
            ty,
            initializer: Some(Expr::Ternary { else_expr, .. }),
            ..
        } = &body.statements[0]
        else {
            panic!("expected nullable Path declaration");
        };
        assert_eq!(
            ty,
            &JavaType::Named {
                name: "Path".to_string(),
                args: Vec::new(),
            }
        );
        let Expr::Call {
            resolved: Some(call),
            ..
        } = else_expr.as_ref()
        else {
            panic!("expected resolved IO.getPath call");
        };
        assert_eq!(
            call.return_type,
            JavaType::Named {
                name: "Path".to_string(),
                args: Vec::new(),
            }
        );
    }

    #[test]
    fn mutated_name_scan_sees_qualified_new_receiver() {
        let expr = Expr::New { origin: Default::default(),
            infer_type_arguments: false,
            ty: JavaType::Unknown("Inner".to_string()),
            qualifier: Some(Box::new(Expr::Unary {
                op: crate::java_ir::UnaryOp::PostInc,
                expr: Box::new(Expr::Var("value".to_string(), Default::default())),
            })),
            args: Vec::new(),
            body: None,
            resolved: None,
        };
        let mut mutated = HashSet::new();

        collect_mutated_names_expr(&expr, &mut mutated);

        assert_eq!(mutated, HashSet::from(["value".to_string()]));
    }

    #[test]
    fn bound_references_capture_values_without_becoming_lambda_owners() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.ToIntFunction;
class KeySource { int key(int value) { return value; } }
class References {
    static int key(int value) { return value; }
    static void capture(KeySource source, KeySource other) {
        ToIntFunction<Integer> bound = source::key;
        source = new KeySource();
        ToIntFunction<Integer> unbound = References::key;
        ToIntFunction<Integer> lambda = value -> other.key(value);
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let references = resolved
            .facts
            .captures
            .owners
            .iter()
            .filter(|owner| owner.kind == CaptureOwnerKind::MethodReference)
            .collect::<Vec<_>>();
        assert_eq!(references.len(), 1);
        assert_eq!(references[0].captures.len(), 1);
        let capture = &references[0].captures[0];
        assert_eq!(capture.name, "source");
        assert!(capture.effectively_final);
        assert!(!capture.mutable_after_capture);
        assert_eq!(
            resolved
                .facts
                .captures
                .owners
                .iter()
                .filter(|owner| owner.kind == CaptureOwnerKind::Lambda)
                .count(),
            1
        );
    }

    #[test]
    fn bound_field_reference_values_are_not_lexical_receiver_captures() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.*;
class Counter { int read() { return 1; } }
class References {
    Counter field;
    IntSupplier bound() { return field::read; }
    IntSupplier explicit() { return this.field::read; }
    IntSupplier shadow(Counter field) { return field::read; }
    IntSupplier self() { return this::read; }
    int read() { return 2; }
    Supplier<IntSupplier> nested() { return () -> field::read; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        for owner in &resolved.facts.captures.owners {
            let CaptureOrigin::Method { method_name, .. } = &owner.origin else {
                continue;
            };
            let expected = match (method_name.as_str(), owner.kind) {
                ("bound" | "explicit" | "nested", CaptureOwnerKind::MethodReference) => {
                    CaptureSource::ThisField
                }
                ("shadow", CaptureOwnerKind::MethodReference) => CaptureSource::Parameter,
                ("self", CaptureOwnerKind::MethodReference)
                | ("nested", CaptureOwnerKind::Lambda) => CaptureSource::This,
                _ => continue,
            };
            assert_eq!(owner.captures.len(), 1, "{owner:?}");
            assert_eq!(owner.captures[0].source, expected, "{owner:?}");
        }
        assert_eq!(resolved.facts.captures.owners.len(), 6);
    }

    #[test]
    fn enclosing_lambda_retains_a_nested_bound_reference_receiver() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.Supplier;
import java.util.function.ToIntFunction;
class KeySource { int key(int value) { return value; } }
class References {
    static Supplier<ToIntFunction<Integer>> nested(KeySource source) {
        return () -> source::key;
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        for kind in [CaptureOwnerKind::Lambda, CaptureOwnerKind::MethodReference] {
            let owners = resolved
                .facts
                .captures
                .owners
                .iter()
                .filter(|owner| owner.kind == kind)
                .collect::<Vec<_>>();
            assert_eq!(owners.len(), 1);
            assert_eq!(owners[0].captures.len(), 1);
            assert_eq!(owners[0].captures[0].name, "source");
        }
    }

    #[test]
    fn nested_inner_capture_uses_the_lexical_owner_of_an_ancestor_field() {
        let parsed = crate::parser::parse_java_source(
            r#"
                class Outer {
                    int value;
                    class Middle {
                        class Deep { int read() { return value; } }
                    }
                }
            "#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);

        assert_eq!(
            resolved
                .facts
                .captures
                .outer_this_type_for_type("Outer.Middle"),
            Some("Outer")
        );
        assert_eq!(
            resolved
                .facts
                .captures
                .outer_this_type_for_type("Outer.Middle.Deep"),
            Some("Outer")
        );
    }

    #[test]
    fn nested_record_is_implicitly_static_and_does_not_capture_outer_this() {
        let parsed = crate::parser::parse_java_source(
            r#"
                class Outer {
                    record Pair(int value) {}
                }
            "#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);

        assert!(
            resolved
                .facts
                .captures
                .outer_this_type_for_type("Outer.Pair")
                .is_none()
        );
    }

    #[test]
    fn interface_member_class_has_no_enclosing_instance_or_outer_type_parameters() {
        let parsed = crate::parser::parse_java_source(
            "interface Factory<T> { class Value<U> { U item; Value(U item) { this.item = item; } } }",
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            resolved
                .facts
                .captures
                .outer_this_type_for_type("Factory.Value")
                .is_none()
        );
        let nested = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| {
                if let Member::Type(ty) = member {
                    Some(ty)
                } else {
                    None
                }
            })
            .expect("member class");
        assert_eq!(nested.type_params, vec!["U"]);
    }

    #[test]
    fn generic_composition_context_types_hidden_arrays_and_nested_callbacks() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.Function;
class Composition {
    static Function<String, Function<int[], String>> delayed(Function<String, int[]> parse) {
        return parse.andThen(values -> other -> String.valueOf(values[0] + other[0]));
    }
    static Function<String, String> before(Function<int[], String> format) {
        return format.compose(text -> new int[] { text.length() });
    }
    static void explicit(Function<int[], String> format) {
        format.<String>compose(text -> new int[] { text.length() });
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let array = JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)));
        let methods = resolved.program.types[0]
            .members
            .iter()
            .filter_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .collect::<Vec<_>>();
        let callback = |method: &MethodDecl| {
            let Stmt::Return(Some(Expr::Call { args, .. })) =
                &method.body.as_ref().unwrap().statements[0]
            else {
                panic!("composition return")
            };
            args[0].clone()
        };
        let Expr::Lambda { params, body, ..} = callback(
            methods
                .iter()
                .find(|method| method.name == "delayed")
                .unwrap(),
        ) else {
            panic!("outer lambda")
        };
        assert_eq!(params[0].ty, Some(array.clone()));
        assert!(params[0].binding.is_some());
        let LambdaBody::Expr(inner) = body else {
            panic!("expression body")
        };
        let Expr::Lambda { params, .. } = *inner else {
            panic!("returned lambda")
        };
        assert_eq!(params[0].ty, Some(array));
        assert!(params[0].binding.is_some());
        let Expr::Lambda { params, .. } = callback(
            methods
                .iter()
                .find(|method| method.name == "before")
                .unwrap(),
        ) else {
            panic!("before lambda")
        };
        assert_eq!(params[0].ty, Some(JavaType::String));
        let explicit = methods
            .iter()
            .find(|method| method.name == "explicit")
            .unwrap();
        let Stmt::Expr(call @ Expr::Call { args, .. }) =
            &explicit.body.as_ref().unwrap().statements[0]
        else {
            panic!("explicit composition")
        };
        let Expr::Lambda { params, .. } = &args[0] else {
            panic!("explicit lambda")
        };
        assert_eq!(params[0].ty, Some(JavaType::String));
        let mut env = TypeEnv::default();
        env.insert_local("format", explicit.params[0].ty.clone());
        let symbols = ProgramSymbols::from_program(&resolved.program);
        let facts = FactSet::default();
        assert_eq!(
            infer_resolver_expr_type_with_facts(
                call,
                "Composition",
                &symbols,
                &env,
                &ResolverExternalFacts::new(&facts)
            ),
            JavaType::Named {
                name: "Function".into(),
                args: vec![JavaType::String, JavaType::String]
            },
        );
    }

    #[test]
    fn generic_composition_context_preserves_source_owned_function_contracts() {
        let parsed = crate::parser::parse_java_source(
            r#"
interface Function<T, R> {
    default Function<T, R> andThen(Function<T, R> next) { return next; }
    R apply(T value);
}
class OwnComposition {
    static Function<String, int[]> use(Function<String, int[]> own) {
        return own.andThen(text -> new int[] { text.length() });
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let method = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "OwnComposition")
            .unwrap()
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::Call {
            args,
            resolved: Some(call),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("source composition call")
        };
        assert_eq!(call.declaring_type, "Function");
        let Expr::Lambda { params, .. } = &args[0] else {
            panic!("source lambda")
        };
        assert_eq!(params[0].ty, Some(JavaType::String));
    }

    #[test]
    fn native_reference_invocations_reuse_typed_calls_without_stealing_source_owners() {
        let parsed = crate::parser::parse_java_source("class Host {}");
        let symbols = source_symbols_from_program(&parsed.program);
        let facts = FactSet::default();
        let index = facts.external_lookup_index();
        let mut env = TypeEnv::default();
        let unbound = native_method_reference_lambda(
            "String",
            "length",
            &[JavaType::String],
            &symbols,
            &env,
            &facts,
            &index,
        )
        .unwrap();
        let Expr::Lambda {
            params,
            body: LambdaBody::Expr(body),
         ..} = unbound
        else {
            panic!("typed lambda");
        };
        assert_eq!(params.len(), 1);
        assert!(
            matches!(*body, Expr::Call { receiver: Some(ref receiver), ref args, .. }
            if matches!(receiver.as_ref(), Expr::Var(name, _) if name == &params[0].name) && args.is_empty())
        );
        assert!(
            native_method_reference_lambda(
                "String",
                "length",
                &[JavaType::Primitive(PrimitiveType::Int)],
                &symbols,
                &env,
                &facts,
                &index
            )
            .is_none()
        );
        env.insert_local("text", JavaType::String);
        assert!(
            native_method_reference_lambda("text", "length", &[], &symbols, &env, &facts, &index)
                .is_some()
        );
        assert!(
            native_method_reference_lambda(
                "Integer",
                "parseInt",
                &[JavaType::String],
                &symbols,
                &env,
                &facts,
                &index
            )
            .is_some()
        );
        let source =
            crate::parser::parse_java_source("class String { int length() { return 17; } }");
        let source = source_symbols_from_program(&source.program);
        assert!(
            native_method_reference_lambda(
                "String",
                "length",
                &[JavaType::String],
                &source,
                &env,
                &facts,
                &index
            )
            .is_none()
        );
    }
}

#[cfg(test)]
mod bounded_signature_tests {
    #[test]
    fn ancestor_binders_are_erased_in_the_projected_receiver_scope() {
        for source in [
            "class Base<A> { boolean same(A a, A b) { return false; } } class Derived<T> extends Base<T> { boolean same(T a, T b) { return a == b; } }",
            "class Base<T> { boolean same(T a, T b) { return false; } } class Derived<T extends Number> extends Base<T> { boolean same(T a, T b) { return a == b; } }",
        ] {
            let parsed = crate::parser::parse_java_source(source);
            let resolved = super::resolve_program(&parsed.program, parsed.diagnostics);
            let derived = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == "Derived")
                .unwrap();
            let method = derived
                .members
                .iter()
                .find_map(|member| match member {
                    crate::java_ir::Member::Method(method) if method.name == "same" => Some(method),
                    _ => None,
                })
                .unwrap();
            assert_eq!(method.rust_name.as_deref(), Some("same"), "{source}");
        }
    }

    #[test]
    fn method_bounds_shadow_owner_binders_and_distinguish_overloads() {
        let parsed = crate::parser::parse_java_source(
            "class Scope<T extends DoubleConsumer> { static <T extends IntConsumer> T add(T value, int[] xs) { return value; } static <U extends LongConsumer> U add(U value, int[] xs) { return value; } }",
        );
        let methods = super::collect_method_symbols(&parsed.program.types[0]);
        let keys = methods
            .iter()
            .map(super::method_signature_key)
            .collect::<Vec<_>>();
        assert!(keys[0].contains("IntConsumer"), "{keys:?}");
        assert!(!keys[0].contains("DoubleConsumer"), "{keys:?}");
        assert_ne!(keys[0], keys[1]);
    }
}

#[cfg(test)]
mod nullable_stage0_frontend_tests {
    use super::*;

    #[test]
    fn nullable_stage0_substitution_preserves_storage_shell_and_scoped_binder() {
        let binder = JavaType::Named { name: "__ScopedT".into(), args: vec![] };
        let tree = crate::types::nullable_java_type(JavaType::Named {
            name: "java.util.List".into(),
            args: vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
                crate::types::nullable_java_type(binder),
            ))))],
        });
        assert!(contains_type_parameter(&tree, "__ScopedT"));
        let substitutions = HashMap::from([("__ScopedT".into(), crate::types::nullable_java_type(JavaType::String))]);
        let solved = substitute_method_type_variables(&tree, &substitutions);
        let expected = crate::types::nullable_java_type(JavaType::Named {
            name: "java.util.List".into(),
            args: vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
                crate::types::nullable_java_type(JavaType::String),
            ))))],
        });
        assert_eq!(solved, expected);
        assert!(!contains_type_parameter(&solved, "__ScopedT"));
        assert_eq!(crate::java_type_substitution::java_type_text(&solved),
            "Nullable<java.util.List<? extends Nullable<java.lang.String>>>");
    }
}

#[cfg(test)]
mod nullable_phase1_optional_factory_tests {
    use super::*;
    #[test]
    fn nullable_phase1_selected_optional_factories_keep_own_owner_and_target_argument() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.Optional;
            import java.util.OptionalInt;
            class Probe {
                static class Base {} static class Child extends Base {}
                static Optional<Base> wide(Child child) { return Optional.<Base>of(child); }
                static Optional<String> absent() { return Optional.empty(); }
                static Optional<String> nullable(String value) { return Optional.ofNullable(value); }
                static Optional raw() { return Optional.empty(); }
                static OptionalInt primitive() { return OptionalInt.of(4); }
            }
        "#);
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let owner = resolved.program.types.iter().find(|ty| ty.name == "Probe").unwrap();
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            let Some(body) = &method.body else { continue; };
            let Stmt::Return(Some(Expr::Call { resolved: Some(call), .. })) = &body.statements[0] else { panic!("selected {}", method.name); };
            let JavaType::Named { name, args } = &call.return_type else { panic!("factory return"); };
            assert_eq!(name, if method.name == "primitive" { "java.util.OptionalInt" } else { "java.util.Optional" });
            if method.name == "primitive" { assert!(args.is_empty()); }
            else if method.name == "raw" { assert_eq!(args, &[crate::parser::parse_hierarchy_type("java.lang.Object")]); }
            else { assert_eq!(&call.return_type, &method.return_type, "{}", method.name); }
        }
    }
}

#[cfg(test)]
mod qualified_descriptor_authority_tests {
    use super::*;
    #[test]
    fn nested_class_literals_keep_canonical_static_blocks_equal_to_clinit_copies() {
        let parsed = crate::parser::parse_java_source(
            "class StaticLiteralMirror { static class Inner {} static Class<?> field = Inner.class; static { field = Inner.class; } }",
        );
        assert!(!parsed.diagnostics.has_errors());
        let mut program = parsed.program;
        // Exercise the actual resolver order: materialize genuine copies,
        // then qualify both the canonical producers and their method copies.
        crate::class_initialization::materialize(&mut program);
        qualify_nested_type_names(&mut program);
        let owner = &program.types[0];
        let initializer = crate::class_initialization::initializer(owner).unwrap();
        let statements = &initializer.body.as_ref().unwrap().statements;
        assert!(crate::class_initialization::initializer_statement_field(owner, 0).is_some());
        let Stmt::Block(copy) = &statements[1] else { panic!("static block copy"); };
        assert_eq!(copy, &owner.static_init_blocks[0].block);
        let mut sites = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&program, &mut |expr| {
            if let Expr::ClassLiteral(ty, origin) = expr {
                assert_eq!(ty, &JavaType::Named {
                    name: "StaticLiteralMirror.Inner".into(), args: Vec::new(),
                });
                let site = origin.original_site().expect("genuine original literal site");
                sites.push(site.clone());
            }
        });
        assert_eq!(sites.len(), 4, "two original literals and their genuine copies");
        for site in &sites {
            assert_eq!(sites.iter().filter(|other| *other == site).count(), 2);
        }
        assert_ne!(sites[0], sites[3], "field and block retain distinct original sites");
    }
    #[test]
    fn qualified_descriptor_native_owner_survives_lexical_source_collision() {
        let parsed=crate::parser::parse_java_source("class ParseException extends Exception {} interface Converter<T,E extends Throwable>{ T apply(String s) throws E; } class Host { static Converter<java.util.Date,java.text.ParseException> DATE; }");
        let r=resolve_program(&parsed.program,parsed.diagnostics);assert!(!r.diagnostics.has_errors());
        let host=r.program.types.iter().find(|t|t.name=="Host").unwrap();
        let Member::Field(f)=&host.members[0] else {panic!()};let JavaType::Named{args,..}=&f.ty else {panic!()};
        assert_eq!(args[1],JavaType::Named{name:"java.text.ParseException".into(),args:vec![]});
        assert!(!source_symbols_from_program(&r.program).has_source_type("java.text.ParseException"));
    }
    #[test]
    fn qualified_descriptor_source_index_keeps_imported_nested_and_binary_aliases() {
        let source=crate::parser::parse_java_source("package model; class Outer { static class Value {} }").program;
        let use_unit=crate::parser::parse_java_source("package app; import model.Outer.Value; class Use { Value value; }");
        let mut context=source.clone();context.types.extend(use_unit.program.types.clone());
        let symbols=source_symbols_from_program(&context);
        let canonical=symbols.source_type_name("model.Outer.Value");
        assert_ne!(canonical,"model.Outer.Value");
        assert_eq!(symbols.source_type_name("model.Outer$Value"),canonical);
        let r=resolve_program_with_source_symbols(&use_unit.program,use_unit.diagnostics,&symbols);assert!(!r.diagnostics.has_errors());
        let Member::Field(f)=&r.program.types[0].members[0] else {panic!()};
        let JavaType::Named{name,..}=&f.ty else {panic!()};
        assert_eq!(symbols.source_type_name(name),canonical);
    }
}

#[cfg(test)]
mod qualified_descriptor_inherited_member_tests {
    use super::*;
    fn resolved(source:&str)->ResolvedProgram {let p=crate::parser::parse_java_source(source);resolve_program(&p.program,p.diagnostics)}
    #[test]
    fn qualified_descriptor_inherited_static_constructor_and_field_use_actual_declaration() {
        let r=resolved("package p; class Base {public static class Context {}} class Sub extends Base {} class Use {static p.Sub.Context retained; Object make(){return new p.Sub.Context();}}");
        assert!(!r.diagnostics.has_errors());let owner=r.program.types.iter().find(|t|t.name=="Use").unwrap();
        let Member::Field(f)=&owner.members[0] else {panic!()};assert_eq!(f.ty,JavaType::Named{name:"Base.Context".into(),args:vec![]});
        let Member::Method(m)=&owner.members[1] else {panic!()};let Stmt::Return(Some(Expr::New{resolved:Some(call),..}))=&m.body.as_ref().unwrap().statements[0] else {panic!("{:?}",m.body)};assert_eq!(call.declaring_type,"Base.Context");
    }
    #[test]
    fn qualified_descriptor_imported_inherited_member_uses_context_source_identity() {
        let context=crate::parser::parse_java_source("package p; class Base{public static class Context{}} class Sub extends Base{}").program;
        let unit=crate::parser::parse_java_source("package client; import p.Sub; class Use{static Sub.Context retained; Object make(){return new Sub.Context();}}");
        let r=resolve_program_with_source_program(&unit.program,unit.diagnostics,&context);assert!(!r.diagnostics.has_errors());
        let Member::Field(f)=&r.program.types[0].members[0] else {panic!()};assert_eq!(f.ty,JavaType::Named{name:"Base.Context".into(),args:vec![]});
        let Member::Method(m)=&r.program.types[0].members[1] else {panic!()};let Stmt::Return(Some(Expr::New{resolved:Some(call),..}))=&m.body.as_ref().unwrap().statements[0] else {panic!("{:?}",m.body)};assert_eq!(call.declaring_type,"Base.Context");
    }
    #[test]
    fn qualified_descriptor_nonstatic_inherited_member_is_nominal_only_no_outer_args_invented() {
        let r=resolved("package p; class Base<T>{public class Inner<U>{}} class Sub extends Base<String>{} class Use {p.Sub.Inner<Integer> value;}");
        assert!(!r.diagnostics.has_errors());let use_=r.program.types.iter().find(|t|t.name=="Use").unwrap();let Member::Field(f)=&use_.members[0] else {panic!()};
        assert_eq!(f.ty,JavaType::Named{name:"p.Sub.Inner".into(),args:vec![JavaType::Named{name:"Integer".into(),args:vec![]}]});
        let aliases=source_type_identity_aliases(&r.program);
        assert_eq!(aliases.aliases.get("p.Sub.Inner"),Some(&Some("Base.Inner".into())));
        assert!(!aliases.inherited.contains_key("p.Sub.Inner"));
        // Keep the Sub qualifier's Base<String> evidence; nominal ownership only. Resolving/representing captured Base<String>
        // for an Inner constructor remains separate; no T argument is fabricated here.
    }
    #[test]
    fn qualified_descriptor_inherited_member_direct_shadow_and_ambiguity_are_explicit() {
        let r=resolved("package p; interface Left{class Context{}} interface Right{class Context{}} class Ambiguous implements Left,Right{} class Base{public static class Context{}} class Shadow extends Base{public static class Context{}}");
        let ids=source_type_identity_aliases(&r.program);assert_eq!(ids.aliases.get("p.Ambiguous.Context"),Some(&None));
        assert_eq!(ids.aliases.get("p.Shadow.Context"),Some(&Some("Shadow.Context".into())));
        assert!(!ids.inherited.contains_key("p.Shadow.Context"));
    }
}

#[cfg(test)]
mod qualified_descriptor_lexical_parent_tests {
    use super::*;
    #[test]
    fn qualified_descriptor_member_alias_uses_lexical_parent_before_same_package_peer() {
        let p=crate::parser::parse_java_source("package p; class Base{public static class Context{}} class Host{public static class Base{public static class Context{}} public static class Sub extends Base{}} class Use{static p.Host.Sub.Context retained; Object make(){return new p.Host.Sub.Context();}}");
        let r=resolve_program(&p.program,p.diagnostics);assert!(!r.diagnostics.has_errors());let u=r.program.types.iter().find(|t|t.name=="Use").unwrap();let Member::Field(f)=&u.members[0] else{panic!()};assert_eq!(f.ty,JavaType::Named{name:"Host.Base.Context".into(),args:vec![]});
        let Member::Method(m)=&u.members[1] else{panic!()};let Stmt::Return(Some(Expr::New{resolved:Some(call),..}))=&m.body.as_ref().unwrap().statements[0] else{panic!("{:?}",m.body)};assert_eq!(call.declaring_type,"Host.Base.Context");
        let sem=crate::semantic_analysis::analyze_program(&r.program,&r.facts,&FactSet::default());let storage=crate::storage_strategy::plan_storage_strategies_from_facts(&r.program,&sem.usage,&r.facts);assert!(storage.facts("Host.Base.Context").unwrap().static_reachable());assert!(!storage.facts("Base.Context").unwrap().static_reachable());
    }
}

#[cfg(test)]
mod qualified_descriptor_v2_review_tests {
    use super::*;
    fn find<'a>(types:&'a[TypeDecl],suffix:&str)->&'a TypeDecl {
        for t in types {if t.name.ends_with(suffix){return t;}for m in &t.members{if let Member::Type(n)=m{if let Some(found)=maybe(std::slice::from_ref(n),suffix){return found;}}}}
        panic!("missing {suffix}")
    }
    fn maybe<'a>(types:&'a[TypeDecl],suffix:&str)->Option<&'a TypeDecl>{for t in types{if t.name.ends_with(suffix){return Some(t);}for m in &t.members{if let Member::Type(n)=m{if let Some(t)=maybe(std::slice::from_ref(n),suffix){return Some(t);}}}}None}
    fn check(source:&str,child:&str,parent:&str,context:&str) {
        let p=crate::parser::parse_java_source(source);let r=resolve_program(&p.program,p.diagnostics);assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
        let child=find(&r.program.types,child);assert_eq!(child.extends.as_deref(),Some(parent));
        let root=&r.program.types[0];
        let f=root.members.iter().find_map(|m|match m{Member::Field(f) if matches!(f.name.as_str(),"field"|"retained")=>Some(f),_=>None}).unwrap();assert_eq!(f.ty,JavaType::Named{name:context.into(),args:vec![]});
        let method=root.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="make"=>Some(m),_=>None}).unwrap();assert_eq!(method.return_type,f.ty);
        let Stmt::Return(Some(Expr::New{resolved:Some(call),..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("{:?}",method.body)};assert_eq!(call.declaring_type,context);
        let sem=crate::semantic_analysis::analyze_program(&r.program,&r.facts,&FactSet::default());let storage=crate::storage_strategy::plan_storage_strategies_from_facts(&r.program,&sem.usage,&r.facts);assert!(storage.facts(context).is_some());
    }
    #[test]
    fn qualified_descriptor_parent_resolves_through_inherited_member_inventory() {
        check(include_str!("../tests/fixtures/InheritedParentQualifierProbe.java"),".Sub","InheritedParentQualifierProbe.Base.Parent","InheritedParentQualifierProbe.Base.Parent.Context");
    }
    #[test]
    fn qualified_descriptor_class_header_excludes_own_member_frame() {
        check(include_str!("../tests/fixtures/HeaderOwnMemberProbe.java"),".Child","HeaderOwnMemberProbe.Parent","HeaderOwnMemberProbe.Parent.Context");
    }
    #[test]
    fn qualified_descriptor_lowercase_source_qualifier_uses_identity_not_case() {
        check(include_str!("../tests/fixtures/LowercaseParentProbe.java"),".sub","LowercaseParentProbe.base.parent","LowercaseParentProbe.base.parent.Context");
    }
    #[test]
    fn qualified_descriptor_body_keeps_own_member_scope_distinct_from_header() {
        let p=crate::parser::parse_java_source("class Root{static class Parent{static class Context{}} static class Child extends Parent{static class Parent{static class Context{}} Object own(){return new Parent.Context();}}}");let r=resolve_program(&p.program,p.diagnostics);assert!(!r.diagnostics.has_errors());let child=find(&r.program.types,".Child");assert_eq!(child.extends.as_deref(),Some("Root.Parent"));let m=child.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="own"=>Some(m),_=>None}).unwrap();let Stmt::Return(Some(Expr::New{resolved:Some(c),..}))=&m.body.as_ref().unwrap().statements[0]else{panic!("{:?}",m.body)};assert_eq!(c.declaring_type,"Root.Child.Parent.Context");
    }
    #[test]
    fn qualified_descriptor_generic_enclosing_dependence_accumulates_without_materialization() {
        let p=crate::parser::parse_java_source(include_str!("../tests/fixtures/NestedGenericEnclosingProbe.java"));let aliases=source_type_identity_aliases(&p.program);
        assert!(aliases.aliases.get("NestedGenericEnclosingProbe.MiddleSub.Leaf").is_some_and(Option::is_some));
        assert!(!aliases.inherited.contains_key("NestedGenericEnclosingProbe.MiddleSub.Leaf"));
        // Alias ownership is proven. This is deliberately NOT a claim that
        // explicit outer.super() or generic inner construction is implemented.
    }
}

#[cfg(test)]
mod value_field_staticness_contracts {
    use super::*;
    fn index(source:&str,owner:&str)->SourceValueFieldStaticness {
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        source_symbols_from_program(&parsed.program).source_value_field_staticness(owner)
    }
    #[test] fn exact_lexical_value_fields_exclude_type_selectors_before_hiding() {
        let parsed = crate::parser::parse_java_source("class Parent { static int cause; } class Owner extends Parent { static class Cause {} static class OnlyType {} }");
        assert!(!parsed.diagnostics.has_errors());
        let symbols = source_symbols_from_program(&parsed.program);
        assert!(symbols.source_exact_lexical_field_identity("Owner", "only_type").is_none());
        let (owner, name, ty) = symbols.source_exact_lexical_field_identity("Owner", "cause").unwrap();
        assert_eq!((owner.as_str(), name.as_str()), ("Parent", "cause"));
        assert_eq!(ty, JavaType::Primitive(PrimitiveType::Int));
    }
    #[test]fn value_field_staticness_excludes_type_selectors_before_field_hiding(){
        for members in ["static class Slot {} int slot; static class Global {} static int global;","int slot; static class Slot {} static int global; static class Global {}"] {
            let value=index(&format!("class Owner{{{members}}}"),"Owner");
            assert!(!value.is_static("slot"));assert!(value.is_static("global"));
            assert!(!value.is_static("absent"));
        }
    }
    #[test]fn value_field_staticness_exact_instance_wins_static_alias(){
        let value=index("class Owner { static int OptionComparator; int optionComparator; }","Owner");
        assert!(value.is_static("OptionComparator"));
        assert!(!value.is_static("option_comparator"));assert!(!value.is_static("optionComparator"));
        assert_eq!(value.aliases.get("option_comparator"),Some(&None));
    }
    #[test]fn value_field_staticness_inherited_values_survive_child_type_selectors(){
        let value=index("class Parent<T>{int changing;static int shared;static int hidden;} class Owner extends Parent<String>{static class Changing{}static class Shared{}int hidden;}","Owner");
        assert!(!value.is_static("changing"));assert!(value.is_static("shared"));assert!(!value.is_static("hidden"));
    }
    #[test]fn value_field_staticness_ambiguous_normalization_cannot_resurrect_static(){
        let value=index("class Owner{static int fromValue;int from_value;}","Owner");
        assert_eq!(value.exact.get("from_value"),Some(&None));
        assert!(!value.is_static("from_value"));assert!(!value.is_static("fromValue"));
        let value=SourceValueFieldStaticness::from_exact(HashMap::from([("Value".into(),Some(true)),("value".into(),None)]));
        assert!(value.is_static("Value"));assert!(!value.is_static("value"));assert!(!value.is_static("VALUE"));
    }
    #[test]fn value_field_staticness_handles_escaped_static_alias_without_losing_exact_instance(){
        let value=index("class Owner{static int type;}","Owner");assert!(value.is_static("type"));assert!(value.is_static("r#type"));
        let value=index("class Owner{static int TYPE;int type;}","Owner");assert!(value.is_static("TYPE"));assert!(!value.is_static("type"));assert!(!value.is_static("r#type"));
    }
}

#[cfg(test)]
mod source_member_receiver_authority_contracts {
    use super::*;

    #[test]
    fn nested_enum_member_receiver_retains_owner_through_null_call_graph() {
        let parsed=crate::parser::parse_java_source(r#"
class AssignmentGraph {
    interface Op { int apply(int value); }
    static Op nullable(Op next) { return next; }
    enum Slot { ONE; Op nullable(Op next) { return next; } }
    static void calls() { nullable(null); Slot.ONE.nullable(null); }
}
"#);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let resolved=resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        assert!(!resolved.facts.unresolved_target_facts.iter().any(|fact|fact.target_name=="nullable"),
            "the actual enum value must select its source callable before propagation");
        let program=&resolved.program;let root=&program.types[0];
        let nested=root.members.iter().find_map(|member|match member {
            Member::Type(ty) if ty.kind==TypeKind::Enum=>Some(ty),_=>None,
        }).unwrap();
        let caller=root.members.iter().find_map(|member|match member {
            Member::Method(method) if method.name=="calls"=>Some(method),_=>None,
        }).unwrap();
        let semantic=crate::semantic_analysis::analyze_program(program,&resolved.facts,&FactSet::default());
        let usage=semantic.usage.source_method_usage(root,caller).unwrap();
        let sites=usage.call_sites().iter().filter(|site|site.name()=="nullable").collect::<Vec<_>>();
        assert_eq!(sites.len(),2);
        let owners=sites.iter().map(|site| {
            assert_eq!(site.null_arg_indices(),&[0]);
            site.resolved().expect("source null-call selected").declaring_type.clone()
        }).collect::<std::collections::HashSet<_>>();
        assert_eq!(owners,std::collections::HashSet::from([root.name.clone(),nested.name.clone()]));
        let mut facts=semantic.facts;
        facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(program,&semantic.usage,&resolved.facts);
        let mut reps=crate::representation::plan_representations(program,&facts);
        reps.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures=crate::signature::solve_signatures_with_facts(program,&reps,&semantic.usage,&facts);
        for owner in [root,nested] {
            let method=owner.members.iter().find_map(|member|match member {
                Member::Method(method) if method.name=="nullable"=>Some(method),_=>None,
            }).unwrap();
            let signature=signatures.required_method_signature(owner,method);
            assert!(matches!(signature.params()[0].shape().java_ty,JavaType::Nullable(_)),
                "literal null must reach exact selected {} parameter: {:?}",owner.name,signature);
            assert!(matches!(signature.return_shape().unwrap().java_ty,JavaType::Nullable(_)),
                "returned parameter keeps its actual null shell for {}",owner.name);
        }
    }

    #[test]
    fn source_qualified_member_type_requires_current_owner_and_unshadowed_root() {
        let parsed=crate::parser::parse_java_source("class MemberScope { enum Slot { ONE; } }");
        let source=source_symbols_from_program(&parsed.program);let symbols=&source.symbols;
        let receiver=Expr::Var("Slot".into(), Default::default());let owner="MemberScope";let mut env=TypeEnv::new();
        let expected=JavaType::Named{name:"MemberScope.Slot".into(),args:vec![]};
        assert_eq!(current_source_type_qualified_member_type(&receiver,"ONE",owner,symbols,&env),Some(expected.clone()));
        // Qualified/imported aliases use only selectors already carrying a
        // current source declaration; unrelated dotted names never gain it.
        assert_eq!(current_source_type_qualified_member_type(&Expr::Var("MemberScope.Slot".into(), Default::default()),"ONE",owner,symbols,&env),Some(expected.clone()));
        env.insert_static_type_alias("Alias","MemberScope.Slot");
        assert_eq!(current_source_type_qualified_member_type(&Expr::Var("Alias".into(), Default::default()),"ONE",owner,symbols,&env),Some(expected));
        assert!(current_source_type_qualified_member_type(&Expr::Var("foreign.Slot".into(), Default::default()),"ONE",owner,symbols,&env).is_none());
        let mut value=env.clone();value.insert_local("Slot",JavaType::Named{name:"Other".into(),args:vec![]});
        assert!(current_source_type_qualified_member_type(&receiver,"ONE",owner,symbols,&value).is_none());
        let mut field=env.clone();field.insert_field("Slot",JavaType::Named{name:"Other".into(),args:vec![]});
        assert!(current_source_type_qualified_member_type(&receiver,"ONE",owner,symbols,&field).is_none());
        for bound in [None,Some(JavaType::Named{name:"java.lang.Object".into(),args:vec![]})] {
            let mut binder=env.clone();binder.insert_type_param_declaration("Slot",bound);
            assert!(current_source_type_qualified_member_type(&receiver,"ONE",owner,symbols,&binder).is_none(),
                "both unbounded and bounded lexical type variables veto source type selection");
        }
        let facts=FactSet::default();let external=ResolverExternalFacts::new(&facts);
        assert!(matches!(infer_resolver_member_access_type_with_facts(&Expr::Var("TimeUnit".into(), Default::default()),"SECONDS",owner,symbols,&env,&external),
            Some(JavaType::Named{name,..}) if name.ends_with("TimeUnit")),"existing native field fallback remains available");
    }
}

#[cfg(test)]
mod compound_assignment_result_contracts {
    use super::*;

    fn resolved(source: &str) -> ResolvedProgram {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        resolved
    }

    fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
        owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        }).expect("actual source method")
    }

    #[test]
    fn compound_source_field_result_selects_original_byte_overload_before_promotion() {
        let resolved = resolved(include_str!("../tests/fixtures/CompoundNumericConversionProbe.java"));
        let program = &resolved.program;
        let owner = &program.types[0];
        let caller = method(owner, "main");
        let byte_pick = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "pick"
                && method.params.len() == 1
                && method.params[0].ty == JavaType::Primitive(crate::java_ir::PrimitiveType::Byte) => Some(method),
            _ => None,
        }).unwrap();
        let mut picks = Vec::new();
        crate::semantic_analysis::walk_block_exprs(caller.body.as_ref().unwrap(), &mut |expr| {
            if let Expr::Call { name, args, resolved: Some(call), .. } = expr
                && name == "pick"
            {
                picks.push((call.clone(), args[0].clone()));
            }
        });
        assert_eq!(picks.len(), 1, "the original overload call must be resolved, not silently left unknown");
        let (call, argument) = &picks[0];
        assert_eq!(call.declaring_type, owner.name);
        assert_eq!(Some(call.rust_name.as_str()), byte_pick.rust_name.as_deref());
        assert_eq!(call.arg_target_types, vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Byte)]);
        assert!(matches!(argument, Expr::Binary { op: crate::java_ir::BinaryOp::CompoundAssign(crate::java_ir::CompoundAssignmentOp::Add), .. }));
        let symbols = source_symbols_from_program(program);
        let env = collect_field_env(owner, &symbols.symbols);
        assert_eq!(infer_source_expr_type_with_facts(argument, &owner.name, &symbols, &env, &resolved.facts),
            JavaType::Primitive(crate::java_ir::PrimitiveType::Byte));
        let semantic = crate::semantic_analysis::analyze_program(program, &resolved.facts, &FactSet::default());
        let usage = semantic.usage.source_method_usage(owner, caller).unwrap();
        let sites = usage.call_sites().iter().filter(|site| site.name() == "pick").collect::<Vec<_>>();
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].resolved().unwrap().rust_name, call.rust_name,
            "the selected source overload must reach actual call-site metadata before signature solving");
    }

    #[test]
    fn compound_result_keeps_declared_boxed_string_generic_and_shadowed_field_types() {
        let resolved = resolved(r#"
class CompoundResultTypes {
    static class Base<T> { byte small; java.lang.Integer boxed; java.lang.String text; boolean flag; T generic; }
    static class Cell extends Base<java.lang.String> {}
    static class Other { double small; }
    static Cell owner() { return null; }
    static int choose(byte byteValue) { return 1; }
    static int choose(double doubleValue) { return 2; }
    static int choose(boolean booleanValue) { return 3; }
    static int choose(java.lang.Integer boxedValue) { return 4; }
    static int choose(java.lang.String stringValue) { return 5; }
    static int choose(java.lang.Object objectValue) { return 6; }
    static void uses(Other shadow) {
        choose(owner().small += 1.5);
        choose(owner().boxed += 1);
        choose(owner().text += 1);
        choose(owner().generic += "x");
        choose(owner().flag &= true);
        choose(shadow.small += 1.5);
    }
}
"#);
        let program = &resolved.program;
        let owner = &program.types[0];
        let uses = method(owner, "uses");
        let symbols = source_symbols_from_program(program);
        let mut env = collect_field_env(owner, &symbols.symbols);
        for param in &uses.params { env.insert_local(param.name.clone(), param.ty.clone()); }
        let mut choices = Vec::new();
        crate::semantic_analysis::walk_block_exprs(uses.body.as_ref().unwrap(), &mut |expr| {
            if let Expr::Call { name, args, resolved: Some(call), .. } = expr
                && name == "choose"
            {
                choices.push((call.clone(), args[0].clone()));
            }
        });
        assert_eq!(choices.len(), 6);
        // Literal markers identify the actual unchanged source overload body;
        // source/Rust parameter spellings may be normalized independently.
        let selected_body_markers = [1, 4, 5, 5, 3, 2];
        for ((call, argument), expected_marker) in choices.iter().zip(selected_body_markers) {
            let selected = owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.rust_name.as_deref() == Some(call.rust_name.as_str()) => Some(method),
                _ => None,
            }).unwrap();
            let marker = match selected.body.as_ref().map(|body| body.statements.as_slice()) {
                Some([Stmt::Return(Some(Expr::Literal(crate::java_ir::Literal::Int(marker))))]) => *marker,
                other => panic!("actual source overload must retain its unique literal body: {other:?}"),
            };
            assert_eq!(marker, expected_marker,
                "the selected overload must use the declared compound result, not a primitive promotion or Object fallback");
            let expected = &selected.params[0].ty;
            assert_eq!(infer_source_expr_type_with_facts(argument, &owner.name, &symbols, &env, &resolved.facts), *expected);
            assert_eq!(call.arg_target_types, vec![expected.clone()]);
        }
        assert_eq!(choices[0].0.arg_target_types, vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Byte)]);
        assert_eq!(choices[4].0.arg_target_types, vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Boolean)]);
        assert_eq!(choices[5].0.arg_target_types, vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Double)],
            "the actual lexical receiver's double field must not inherit the unrelated source byte field");
        let foreign = Expr::Binary {
            op: crate::java_ir::BinaryOp::CompoundAssign(crate::java_ir::CompoundAssignmentOp::Add),
            left: Box::new(Expr::FieldAccess(Box::new(Expr::Var("foreign".into(), Default::default())), "small".into(), Default::default())),
            right: Box::new(Expr::Literal(crate::java_ir::Literal::Double(1.5))),
        };
        env.insert_local("foreign", JavaType::Named { name: "unrelated.Cell".into(), args: vec![] });
        assert!(matches!(infer_source_expr_type_with_facts(&foreign, &owner.name, &symbols, &env, &resolved.facts), JavaType::Unknown(_)),
            "a foreign location stays unknown; the promoted RHS must not provide a fabricated double result type");
    }
}

#[cfg(test)]
mod lexical_type_expression_owner_contracts {
    use super::*;
    const SOURCE: &str = r#"import java.util.Arrays;
        class Host {
            static class Shadow { static class Arrays { static int calls; } }
            static int ShadowValue;
        }
        class FieldHolder { Object Arrays; }
        class CaseHolder { Object arrays; static class T {} Object T; }
        class ValueParent { Object T; }
        class TypeChild extends ValueParent { static class T {} }
        interface Api { default void body() {} }
        class Impl implements Api { Object Arrays; }
        class Parent { static class Tool {} }
        class Child extends Parent {}
    "#;
    fn select(text: &str, owner: &str, env: &TypeEnv) -> Option<String> {
        let parsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        source_symbols_from_program(&parsed.program).selected_type_expression_owner(
            &crate::parser::parse_expr(text), owner, env, &parsed.program.imports)
    }
    #[test]
    fn imported_owner_and_only_lexically_visible_members_are_selected() {
        let env = TypeEnv::new();
        assert_eq!(select("Arrays", "Host", &env).as_deref(), Some("java.util.Arrays"));
        assert_eq!(select("Arrays", "Host.Shadow", &env).as_deref(), Some("Host.Shadow.Arrays"));
        assert_eq!(select("Shadow.Arrays", "Host", &env).as_deref(), Some("Host.Shadow.Arrays"));
        assert_eq!(select("foreign.Arrays", "Host", &env).as_deref(), Some("foreign.Arrays"));
        assert_eq!(select("Tool", "Child", &env).as_deref(), Some("Parent.Tool"));
    }
    #[test]
    fn value_and_type_binders_veto_type_paths_before_imports() {
        let mut local=TypeEnv::new(); local.insert_local("Shadow", JavaType::String);
        assert_eq!(select("Shadow.Arrays", "Host", &local), None);
        let mut field=TypeEnv::new(); field.insert_field("Arrays", JavaType::String);
        assert_eq!(select("Arrays", "FieldHolder", &field), None);
        // Materialized default bodies may carry fields of the concrete target
        // in ShapeEnv. Those do not change the declaring body's Java scope.
        let parsed=crate::parser::parse_java_source(SOURCE);
        let source=source_symbols_from_program(&parsed.program);
        assert_eq!(source.selected_type_expression_owner_in_declaring_scope(
            &crate::parser::parse_expr("Arrays"), "Api", "Impl", &field,
            &parsed.program.imports).as_deref(), Some("java.util.Arrays"));
        assert_eq!(select("Arrays", "Api", &field), None,
            "unowned extra fields are not globally ignored");
        let mut binder=TypeEnv::new(); binder.insert_type_param_declaration("Arrays", None);
        assert_eq!(select("Arrays", "Host", &binder), None);
        assert_eq!(select("Host.ShadowValue.Arrays", "Host", &TypeEnv::new()), None);
        assert_eq!(select("Shadow.Missing.Arrays", "Host", &TypeEnv::new()), None);
        let mut case_env=TypeEnv::new(); case_env.insert_field("arrays",JavaType::String);
        assert_eq!(select("Arrays","CaseHolder",&case_env).as_deref(),Some("java.util.Arrays"));
        assert_eq!(select("T","CaseHolder",&TypeEnv::new()),None,
            "real value T is not hidden by the nested TYPE pseudo-field T");
        assert_eq!(select("CaseHolder.T","Host",&TypeEnv::new()),None);
        assert_eq!(select("T","TypeChild",&TypeEnv::new()),None,
            "inherited real value T wins ambiguous-name expression classification");

    }
    #[test]
    fn inventory_convenience_alias_cannot_grant_lexical_source_ownership() {
        let mut env=TypeEnv::new();
        env.insert_static_type_alias("Arrays", "Host.Shadow.Arrays");
        assert_eq!(select("Arrays", "Host", &env).as_deref(), Some("java.util.Arrays"));
        env.insert_static_type_alias("Alien", "Host.Shadow.Arrays");
        assert_eq!(select("Alien", "Host", &env), None);
        for imports in ["", "import java.util.*;"] {
            let parsed=crate::parser::parse_java_source(&format!("{imports} class Host {{ static class Shadow {{ static class Arrays {{}} }} }} class Other {{}}"));
            let source=source_symbols_from_program(&parsed.program);
            assert!(source.selected_type_expression_owner(&crate::parser::parse_expr("Arrays"),
                "Other", &env, &parsed.program.imports).is_none());
            assert_eq!(source.selected_type_expression_owner(&crate::parser::parse_expr("Shadow.Arrays"),
                "Host", &TypeEnv::new(), &parsed.program.imports).as_deref(), Some("Host.Shadow.Arrays"));
        }
        let mut flattened=crate::parser::parse_java_source("package q; class Outer { static class Arrays {} } class Other {}").program;
        let child=flattened.types[0].members.iter().find_map(|member| match member {
            Member::Type(child)=>Some(child.clone()), _=>None,
        }).unwrap();
        flattened.types[0].members.retain(|member| !matches!(member,Member::Type(_)));
        flattened.types.push(child);
        let flattened_source=source_symbols_from_program(&flattened);
        assert!(flattened_source.selected_type_expression_owner(&crate::parser::parse_expr("Arrays"),
            "q.Other", &TypeEnv::new(), &[]).is_none(), "lifted container position is not top-level scope");
        let peers=crate::parser::parse_java_source("package p; class Arrays {} class Peer {} ");
        let source=source_symbols_from_program(&peers.program);
        assert_eq!(source.selected_type_expression_owner(&crate::parser::parse_expr("Arrays"),
            "p.Peer", &TypeEnv::new(), &peers.program.imports).as_deref(), Some(source.source_type_name("p.Arrays")));
        env.insert_static_type_alias("Utility", "foreign.Utility");
        assert_eq!(select("Utility", "Host", &env).as_deref(), Some("foreign.Utility"));
    }
}

#[cfg(test)]
mod inherited_native_constant_owner_contracts {
    use super::*;

    fn resolved(source: &str, facts: &FactSet) -> ResolvedProgram {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let result = resolve_program_with_source_program_and_facts(
            &parsed.program, parsed.diagnostics, &parsed.program, facts,
        );
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        result
    }
    fn method<'a>(program: &'a Program, owner: &str, name: &str) -> &'a MethodDecl {
        fn find<'a>(types: &'a [TypeDecl], owner: &str) -> Option<&'a TypeDecl> {
            for ty in types {
                if ty.name == owner { return Some(ty); }
                for member in &ty.members {
                    if let Member::Type(child) = member
                        && let Some(found) = find(std::slice::from_ref(child), owner)
                    { return Some(found); }
                }
            }
            None
        }
        let owner = find(&program.types, owner).expect("actual resolved source owner");
        owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method), _ => None,
        }).expect("actual source method")
    }
    fn returns(method: &MethodDecl) -> &Expr {
        match method.body.as_ref().unwrap().statements.last().unwrap() {
            Stmt::Return(Some(value)) => value,
            other => panic!("expected actual return: {other:?}"),
        }
    }
    fn native_reads(method: &MethodDecl) -> Vec<String> {
        let mut reads = vec![];
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            if let Expr::FieldAccess(receiver, name, _) = expr
                && matches!(receiver.as_ref(), Expr::Var(owner, _) if owner == "java.util.Spliterator")
            { reads.push(name.clone()); }
        });
        reads
    }
    #[test]
    fn inherited_interface_flags_bind_exact_owner_through_nested_and_diamond_scopes() {
        let source = r#"
import java.util.Spliterator;
class Host {
    interface Left extends Spliterator<String> {}
    interface Right extends Spliterator<String> {}
    abstract static class Cursor implements Left, Right {
        static class SIZED {} // TYPE namespace does not hide a VALUE field.
        int flags() { return SIZED | SUBSIZED | NONNULL | IMMUTABLE; }
    }
    static class Unrelated { static int SIZED = 123; }
}
"#;
        let result = resolved(source, &FactSet::default());
        assert_eq!(native_reads(method(&result.program, "Host.Cursor", "flags")),
            ["SIZED", "SUBSIZED", "NONNULL", "IMMUTABLE"]);
        let flags = returns(method(&result.program, "Host.Cursor", "flags"));
        assert!(matches!(flags, Expr::Binary { .. }), "retain original operations, not numeric substitution");
    }
    #[test]
    fn inherited_constant_binding_preserves_live_locals_source_fields_and_block_exit() {
        let source = r#"
abstract class LocalScope implements java.util.Spliterator<String> {
    int parameter(int SIZED) { return SIZED; }
    int blocks() {
        int result = SIZED;
        { int SIZED = 7; result += SIZED; }
        return result + SIZED;
    }
    int caseSensitive(int sized) { return SIZED + sized; }
}
abstract class OwnField implements java.util.Spliterator<String> {
    int SIZED;
    int read() { return SIZED; }
}
interface Spliterator { int SIZED = 17; }
abstract class Lookalike implements Spliterator { int read() { return SIZED; } }
"#;
        let result = resolved(source, &FactSet::default());
        assert!(matches!(returns(method(&result.program, "LocalScope", "parameter")), Expr::Var(name, _) if name == "SIZED"));
        assert_eq!(native_reads(method(&result.program, "LocalScope", "blocks")), ["SIZED", "SIZED"]);
        assert_eq!(native_reads(method(&result.program, "LocalScope", "caseSensitive")), ["SIZED"]);
        assert!(native_reads(method(&result.program, "OwnField", "read")).is_empty());
        assert!(native_reads(method(&result.program, "Lookalike", "read")).is_empty());
    }
    #[test]
    fn inherited_native_field_selection_declines_mixed_unknown_and_overridden_namespaces() {
        let source = r#"
interface Other { int SIZED = 19; }
abstract class Mixed implements java.util.Spliterator<String>, Other { int read() { return SIZED; } }
abstract class Unknown extends foreign.Parent implements java.util.Spliterator<String> { int read() { return SIZED; } }
abstract class Plain implements java.util.Spliterator<String> { int read() { return SIZED; } }
"#;
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let symbols = source_symbols_from_program(&parsed.program);
        let env = TypeEnv::new();
        let mut facts = FactSet::default();
        for owner in ["Mixed", "Unknown"] {
            assert_eq!(unqualified_inherited_native_constant_owner("SIZED", owner, &symbols.symbols, &env, &facts), None);
        }
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Plain", &symbols.symbols, &env, &facts).as_deref(), Some("java.util.Spliterator"));
        facts.external_field_facts.push(ExternalFieldFact {
            field: FieldKey::named("java.util.Spliterator", "SIZED"),
            field_type: Some(JavaType::Primitive(PrimitiveType::Int)),
            field_kind: ExternalFieldKind::StaticFinal,
            provenance: FactProvenance::UserOverride,
        });
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Plain", &symbols.symbols, &env, &facts), None);
        facts.external_field_facts.clear(); facts.disable_builtin_external_packs = true;
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Plain", &symbols.symbols, &env, &facts), None);
        // Exact native declaration keys only; this convenience leaf does not
        // certify that an unknown original import means java.util.Spliterator.
        assert!(crate::stdlib::native_interface_constant_field_names("Spliterator").is_none());
    }
    #[test]
    fn raw_original_parent_slots_reject_stale_headers_and_imports() {
        let source = "import java.util.Spliterator; abstract class Cursor implements Spliterator<String> { int read(){return SIZED;} }";
        let peer = "import foreign.Spliterator; class Peer {}";
        let parsed = crate::parser::parse_java_source(source);
        let facts = FactSet::default();
        let env = TypeEnv::new();
        let normal = source_symbols_from_program(&parsed.program);
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Cursor", &normal.symbols, &env, &facts).as_deref(), Some("java.util.Spliterator"));
        // Same original ID, but a changed generic parent is not the same
        // original header slot. The imported leaf cannot recover authority.
        let mut stale = parsed.program.clone();
        stale.types[0].implements[0] = "Spliterator<Integer>".into();
        let stale_symbols = source_symbols_from_program(&stale);
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Cursor", &stale_symbols.symbols, &env, &facts), None);
        let mut stale_scope = parsed.program.clone();
        stale_scope.imports = crate::parser::parse_java_source(peer).program.imports;
        let stale_symbols = source_symbols_from_program(&stale_scope);
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Cursor", &stale_symbols.symbols, &env, &facts), None);
    }
    #[test]
    fn prepared_original_parent_slots_keep_each_unit_import_scope() {
        use crate::original_string_type_binding::PreparedNamespaceMerge;
        let source="import java.util.Spliterator; abstract class Cursor implements Spliterator<String> { int read(){return SIZED;} }";
        let peer="import foreign.Spliterator; class Peer {}";
        let parsed=crate::parser::parse_java_source(source);
        let facts=FactSet::default();let env=TypeEnv::new();
        // A saved full multi-unit namespace keeps each original HEADER unit;
        // the merged foreign import must never retarget Cursor's parent.
        let mut units = [parsed.program, crate::parser::parse_java_source(peer).program];
        let receipt = {
            let (first, rest) = units.split_at_mut(1);
            let mut raw = [(&mut first[0], source), (&mut rest[0], peer)];
            crate::original_string_type_binding::bind_raw_units_with_receipt(&mut raw).unwrap()
        };
        for (unit, text) in units.iter_mut().zip([source, peer]) {
            crate::prepare_program_after_parse(unit, text);
        }
        {
            let (first, rest) = units.split_at_mut(1);
            let mut refs = [&mut first[0], &mut rest[0]];
            crate::qualify_duplicate_program_type_names(&mut refs);
            let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut refs);
            for unit in &mut refs { binders.normalize(unit); }
            normalize_native_optional_units(&mut refs);
        }
        let mut namespace = Program::default();
        for unit in &units { crate::merge_program_context(&mut namespace, unit.clone()); }
        let saved = receipt.seal_prepared(&namespace, &[&units[0], &units[1]], PreparedNamespaceMerge::Empty).unwrap();
        let prepared = source_symbols_from_prepared_original_types(&namespace, saved).unwrap();
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Cursor", &prepared.symbols, &env, &facts).as_deref(), Some("java.util.Spliterator"));
        let legacy = source_symbols_from_program(&namespace);
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED", "Cursor", &legacy.symbols, &env, &facts), None, "an unproved merged import union grants no native parent expansion");
    }
    #[test]
    fn original_native_parent_cache_rejects_duplicated_foreign_and_changed_enclosing_origins() {
        let source="import java.util.Spliterator; class Host { abstract static class Cursor implements Spliterator<String> { int read(){return SIZED;} } static class Peer {} }";
        let parsed=crate::parser::parse_java_source(source);
        let env=TypeEnv::new();let facts=FactSet::default();
        let ordinary=source_symbols_from_program(&parsed.program);
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED","Host.Cursor",&ordinary.symbols,&env,&facts).as_deref(),Some("java.util.Spliterator"));
        let cursor=match &parsed.program.types[0].members[0] {Member::Type(ty)=>ty.clone(),_=>panic!("source Cursor")};
        let peer=match &parsed.program.types[0].members[1] {Member::Type(ty)=>ty.clone(),_=>panic!("source Peer")};
        let mut duplicate=parsed.program.clone();let mut copied=cursor.clone();copied.name="Extra".into();duplicate.types[0].members.push(Member::Type(copied));
        let symbols=source_symbols_from_program(&duplicate);
        assert!(symbols.symbols.original_native_parent_names.is_empty(),"one original ID cannot mint a second owner");
        let mut foreign=parsed.program.clone();
        if let Member::Type(ty)=&mut foreign.types[0].members[0] {ty.source_names.as_mut().unwrap().original_declaration=peer.source_names.as_ref().unwrap().original_declaration.clone();}
        assert!(source_symbols_from_program(&foreign).symbols.original_native_parent_names.is_empty());
        let mut binder=parsed.program.clone();binder.types[0].type_params.push("Spliterator".into());binder.types[0].type_param_bounds.push(None);
        assert!(source_symbols_from_program(&binder).symbols.original_native_parent_names.is_empty(),"changed enclosing type binder changes native parent scope");
        let mut kind=parsed.program.clone();kind.types[0].kind=TypeKind::Interface;
        assert!(source_symbols_from_program(&kind).symbols.original_native_parent_names.is_empty());
        let mut nested=parsed.program.clone();nested.types[0].members.push(Member::Type(crate::parser::parse_java_source("class Spliterator<T> {}").program.types.remove(0)));
        assert!(source_symbols_from_program(&nested).symbols.original_native_parent_names.is_empty(),"a new enclosing member type cannot borrow the original import binding");
    }
    #[test]
    fn original_parent_cache_keeps_same_leaf_nested_owners_distinct() {
        let source="import java.util.Spliterator; class A { abstract static class Cursor implements Spliterator<String> { int read(){return SIZED;} } } class B { interface Spliterator<T> { int SIZED=123; } abstract static class Cursor implements Spliterator<String> { int read(){return SIZED;} } }";
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let symbols=source_symbols_from_program(&parsed.program);let env=TypeEnv::new();let facts=FactSet::default();
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED","A.Cursor",&symbols.symbols,&env,&facts).as_deref(),Some("java.util.Spliterator"));
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED","B.Cursor",&symbols.symbols,&env,&facts),None,"same leaf with a source-bound parent must retain its own field namespace");
    }
    #[test]
    fn original_parent_inventory_survives_controlled_binder_normalization() {
        let source="import java.util.Spliterator; class Token {} abstract class Cursor<Token> implements Spliterator<Token> { int read(){return SIZED;} }";
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let symbols=source_symbols_from_program(&parsed.program);let env=TypeEnv::new();let facts=FactSet::default();
        assert_ne!(symbols.symbols.type_params_for("Cursor").unwrap()[0],"Token","exercise actual hygienic binder normalization");
        assert_eq!(unqualified_inherited_native_constant_owner("SIZED","Cursor",&symbols.symbols,&env,&facts).as_deref(),Some("java.util.Spliterator"));
    }
}


#[cfg(test)]
mod prepared_nested_wire_owner_contracts {
    use super::*;

    fn resolved(source: &str) -> (SourceSymbols, Program) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)],
        ).expect("exact original census");
        crate::prepare_program_after_parse(&mut parsed.program, source);
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared = census.seal_prepared(
            &parsed.program, &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        ).expect("original namespace publication");
        let symbols = source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
        let output = resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program, parsed.diagnostics, &symbols, &FactSet::default(),
        );
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        (symbols, output.program)
    }

    const SOURCE: &str = "package lease; class Left {static class Inner {} static class Generic<T> {T value;}} class Right {static class Inner {}}";

    #[test]
    fn exact_prepared_nested_wire_owner_follows_its_matched_parent() {
        let (symbols, program) = resolved(SOURCE);
        let lease = symbols.current_prepared_source_aliases_diagnostic(&program)
            .unwrap_or_else(|reason| panic!("{reason:?}"));
        let aliases = lease.aliases_for(&program).unwrap();
        for (alias, owner) in [
            ("lease.Left.Inner", "Left.Inner"),
            ("lease.Left$Inner", "Left.Inner"),
            ("lease.Left.Generic", "Left.Generic"),
            ("lease.Right.Inner", "Right.Inner"),
        ] {
            assert_eq!(aliases.get(alias).and_then(|owner| owner.as_deref()), Some(owner));
        }
        assert!(!aliases.contains_key("Inner"), "a shared leaf does not certify either owner");
    }

    #[test]
    fn exact_prepared_nested_wire_owner_rejects_reparenting_and_reused_origin() {
        let (symbols, program) = resolved(SOURCE);
        let mut moved = program.clone();
        let index = moved.types[0].members.iter().position(|member|
            matches!(member, Member::Type(ty) if ty.name == "Left.Inner")).unwrap();
        let child = moved.types[0].members.remove(index);
        moved.types[1].members.push(child);
        assert!(matches!(symbols.current_prepared_source_aliases_diagnostic(&moved),
            Err(CurrentPreparedSourceAliasRejection::ChangedDeclarationParent { owner }) if owner == "Left.Inner"));

        let mut duplicated = program.clone();
        let child = duplicated.types[0].members.iter().find(|member|
            matches!(member, Member::Type(ty) if ty.name == "Left.Inner")).unwrap().clone();
        duplicated.types[0].members.push(child);
        assert!(matches!(symbols.current_prepared_source_aliases_diagnostic(&duplicated),
            Err(CurrentPreparedSourceAliasRejection::ReusedOriginal { owner }) if owner == "Left.Inner"));
    }

    #[test]
    fn exact_prepared_nested_wire_owner_rejects_foreign_identity_and_missing_peer() {
        let (symbols, program) = resolved(SOURCE);
        let mut foreign = program.clone();
        let Member::Type(child) = foreign.types[0].members.iter_mut().find(|member|
            matches!(member, Member::Type(ty) if ty.name == "Left.Inner")).unwrap() else { unreachable!() };
        child.source_names.as_mut().unwrap().canonical = "foreign.Left.Inner".into();
        assert!(matches!(symbols.current_prepared_source_aliases_diagnostic(&foreign),
            Err(CurrentPreparedSourceAliasRejection::NoOriginalMapping { .. })));

        let mut missing = program.clone();
        missing.types[1].members.retain(|member|
            !matches!(member, Member::Type(ty) if ty.name == "Right.Inner"));
        assert!(matches!(symbols.current_prepared_source_aliases_diagnostic(&missing),
            Err(CurrentPreparedSourceAliasRejection::MissingOriginal { .. })));
    }
}

#[cfg(test)]
#[path="resolve_source_abi_tests.rs"]
mod source_abi_contracts;

#[cfg(test)]
mod semantic_hierarchy_signature_contracts {
    use super::*;

    fn prepared(source: &str) -> (SourceSymbols, Program, DiagnosticBag) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)],
        ).unwrap();
        crate::prepare_program_after_parse(&mut parsed.program, source);
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        let catalog = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
        catalog.normalize(&mut parsed.program);
        normalize_native_optional_units(&mut [&mut parsed.program]);
        let owned = census.seal_prepared(&parsed.program, &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols = source_symbols_from_prepared_original_types(&parsed.program, owned).unwrap();
        let result = resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program, parsed.diagnostics, &symbols, &crate::stdlib::rust_stdlib_signature_facts());
        (symbols, result.program, result.diagnostics)
    }
    fn named(name: &str) -> JavaType { JavaType::Named { name: name.into(), args: vec![] } }
    const SOURCE: &str = "package p; interface Addition<T>{T add(T a);} interface Operators<T> extends Addition<T>{} class DD implements Operators<DD>{public DD add(DD y){return y;} public DD add(double y){return this;}} class Use{DD go(DD x,DD y){return x.add(y).add(y);}}";

    #[test]
    fn semantic_hierarchy_signature_projected_generic_override_is_one_effective_method() {
        let (symbols, _, diagnostics) = prepared(SOURCE);
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let methods = symbols.symbols.methods_for_hierarchy("DD");
        let candidates = methods.iter().filter(|m| m.java_name == "add"
            && matches!(&m.params[0].ty, JavaType::Named { .. })).collect::<Vec<_>>();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].declaring_type, "DD");
        assert_eq!(candidates[0].rust_name, "add_d_d", "original ABI name is retained");
    }

    #[test]
    fn semantic_hierarchy_signature_override_winner_is_independent_of_candidate_order() {
        let (source, _, diagnostics) = prepared(SOURCE);
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let symbols = &source.symbols;
        let concrete = symbols.methods_by_type["DD"].iter().find(|m|
            matches!(&m.params[0].ty, JavaType::Named { .. })).unwrap();
        let declaration = &symbols.methods_by_type["Addition"][0];
        let ancestor = substitute_method_symbol(declaration,
            &HashMap::from([(declaration.owner_type_params[0].clone(), named("DD"))]));
        let receiver = named("p.DD");
        for candidates in [vec![concrete, &ancestor], vec![&ancestor, concrete]] {
            let result = deduplicated_effective_method_candidates(candidates, Some(&receiver), symbols, &FactSet::default());
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].declaring_type, "DD");
            assert_eq!(result[0].rust_name, concrete.rust_name);
        }
    }

    #[test]
    fn semantic_hierarchy_signature_erases_binders_before_source_aliases_and_keeps_alpha_equivalence() {
        let (source, _, _) = prepared(SOURCE);
        let symbols = &source.symbols;
        let original = symbols.methods_by_type["DD"][0].clone();
        let mut binder = original.clone();
        binder.params[0].ty = named("DD");
        binder.method_type_params = vec!["DD".into()];
        binder.method_type_param_bounds = vec![Some(named("java.lang.Object"))];
        let key = |m: &MethodSymbol| semantic_hierarchy_method_signature(m, &HashMap::new(), symbols);
        assert_ne!(key(&original), key(&binder));
        let mut alpha = binder.clone();
        alpha.method_type_params = vec!["X".into()]; alpha.params[0].ty = named("X");
        assert_eq!(key(&binder), key(&alpha));
        let mut owner = original.clone();
        owner.params[0].ty = named("DD"); owner.owner_type_params = vec!["DD".into()];
        owner.owner_type_param_bounds = vec![Some(named("java.lang.Object"))];
        assert_eq!(key(&owner), key(&binder));
        // The method binder shadows a receiver bound with the same spelling.
        assert_eq!(key(&binder), semantic_hierarchy_method_signature(&binder,
            &HashMap::from([("DD".into(), named("p.DD"))]), symbols));
    }

    #[test]
    fn semantic_hierarchy_signature_nested_binary_aliases_arrays_and_same_leaf_guards() {
        let (source, _, diagnostics) = prepared("package p;class A{static class Item{}}class B{static class Item{}}class Host{void take(A.Item[] x){}}");
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let symbols = &source.symbols;
        let mut method = symbols.methods_by_type["Host"][0].clone();
        let key = |m: &MethodSymbol| semantic_hierarchy_method_signature(m, &HashMap::new(), symbols);
        method.params[0].ty = JavaType::Array(Box::new(named("p.A.Item")));
        let canonical = key(&method);
        method.params[0].ty = JavaType::Array(Box::new(named("p.A$Item")));
        assert_eq!(canonical, key(&method));
        method.params[0].ty = JavaType::Array(Box::new(named("A.Item")));
        assert_eq!(canonical, key(&method));
        for distinct in ["p.B.Item", "q.A.Item", "Item"] {
            method.params[0].ty = JavaType::Array(Box::new(named(distinct)));
            assert_ne!(canonical, key(&method));
        }
        method.params[0].ty = named("p.A.Item"); assert_ne!(canonical, key(&method));
        method.params[0].ty = JavaType::Array(Box::new(JavaType::Unknown("p.A.Item".into())));
        assert_ne!(canonical, key(&method), "unresolved syntax is not a source identity");
    }

    #[test]
    fn semantic_hierarchy_signature_covariant_interface_diamond_preserves_both_parent_orders() {
        for parents in ["A,B", "B,A"] {
            let source = format!("package p;class Value{{}}class Sub extends Value{{}}interface A{{Value value();}}interface B{{Sub value();}}interface Both extends {parents}{{}}");
            let (symbols, program, diagnostics) = prepared(&source);
            assert!(!diagnostics.has_errors(), "{diagnostics:?}");
            let child = program.types.iter().find(|owner| owner.name == "Both").unwrap();
            for summary in child.members.iter().filter_map(|member| match member {
                Member::Method(method) if method.modifiers.contains(&Modifier::InheritedContract) => Some(method),
                _ => None,
            }) {
                assert!(summary.body.is_none());
                let index = summary.original_type_context.as_ref().expect("summary retains original method context");
                assert_eq!(index.original_source_text(), source);
                let origin = index.named_declaration_at(summary.span, "method_declaration")
                    .expect("summary retains original ancestor method declaration span");
                assert!(program.types.iter().filter(|owner| matches!(owner.name.as_str(), "A" | "B"))
                    .flat_map(|owner| owner.members.iter()).any(|member| match member {
                        Member::Method(method) => method.original_type_context.as_ref().and_then(|context|
                            context.named_declaration_at(method.span, "method_declaration")) == Some(origin),
                        _ => false,
                    }), "summary provenance is an actual A/B method, not a declared Both override");
            }
            let current = &symbols.symbols;
            let summaries = current.methods_by_type["Both"].iter()
                .filter(|method| method.java_name == "value" && method.inherited_contract).collect::<Vec<_>>();
            assert!(!summaries.is_empty(), "prepared child carries inherited abstract summaries");
            for summary in &summaries {
                assert_eq!(current.source_method_body_contracts.get(&(summary.declaring_type.clone(), summary.rust_name.clone())),
                    Some(&Some((true, false))), "summary is uniquely abstract-only, not a default body");
            }
            let a = current.methods_by_type["A"].iter().find(|method| method.java_name == "value").unwrap();
            let b = current.methods_by_type["B"].iter().find(|method| method.java_name == "value").unwrap();
            assert!(invocation::override_return_subtype(b, a, current, &FactSet::default()));
            assert!(!invocation::override_return_subtype(a, b, current, &FactSet::default()));
            for candidates in [vec![summaries[0], a, b], vec![b, a, summaries[0]]] {
                let selected = deduplicated_effective_method_candidates(candidates,
                    Some(&named("Both")), current, &FactSet::default());
                assert_eq!(selected.len(), 1, "actual abstract contracts refine child summary");
                assert_eq!(selected[0].declaring_type, "B");
            }
            let methods = current.methods_for_hierarchy("Both");
            let methods = methods.iter().filter(|m| m.java_name == "value").collect::<Vec<_>>();
            assert_eq!(methods.len(), 1, "prepared child summary must not become a competing override");
            assert_eq!(methods[0].declaring_type, "B");
        }
    }

    #[test]
    fn semantic_hierarchy_signature_conflicting_returns_and_unrelated_overloads_remain_rejected() {
        let (symbols, _, _) = prepared("package p;interface A{int value();}interface B{boolean value();}");
        let a = &symbols.symbols.methods_by_type["A"][0];
        let b = &symbols.symbols.methods_by_type["B"][0];
        assert_eq!(deduplicated_effective_method_candidates(vec![a,b], None,
            &symbols.symbols, &FactSet::default()).len(), 2, "incompatible contracts are not merged");
        let (_, _, diagnostics) = prepared("package p;class Left{}class Right{}class Host{int f(Left x){return 1;}int f(Right x){return 2;}int go(){return f(null);}}");
        assert!(diagnostics.has_errors());
        assert!(format!("{diagnostics:?}").contains("ambiguous invocation"));
    }

    #[test]
    fn semantic_hierarchy_signature_concrete_class_method_wins_unrelated_interface_default() {
        let (source, _, diagnostics) = prepared("package p;class Base{public int f(){return 1;}}interface I{default int f(){return 2;}}class Child extends Base implements I{}");
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let symbols = &source.symbols;
        let base = &symbols.methods_by_type["Base"][0];
        let interface = &symbols.methods_by_type["I"][0];
        for candidates in [vec![base, interface], vec![interface, base]] {
            let selected = deduplicated_effective_method_candidates(candidates,
                Some(&named("Child")), symbols, &FactSet::default());
            assert_eq!(selected.len(), 1); assert_eq!(selected[0].declaring_type, "Base");
        }
        let hierarchy = symbols.methods_for_hierarchy("Child");
        let selected = hierarchy.iter().filter(|m| m.java_name == "f").collect::<Vec<_>>();
        assert_eq!(selected.len(), 1); assert_eq!(selected[0].declaring_type, "Base");
    }

    #[test]
    fn semantic_hierarchy_signature_unrelated_default_bodies_are_not_abstract_contracts() {
        for other in ["default DD add(DD x){return x;}", "DD add(DD x);"] {
            let text = format!("package p;interface A<T>{{default T add(T x){{return x;}}}}interface B{{{other}}}class DD{{}}");
            let (source, _, diagnostics) = prepared(&text);
            assert!(!diagnostics.has_errors(), "{diagnostics:?}");
            let symbols = &source.symbols;
            let generic = &symbols.methods_by_type["A"][0];
            let mut a = substitute_method_symbol(generic,
                &HashMap::from([(generic.owner_type_params[0].clone(), named("DD"))]));
            let b = &symbols.methods_by_type["B"][0];
            // Preserve the actual projected wire/canonical mismatch.
            a.params[0].ty = named("DD"); a.return_type = named("DD");
            for candidates in [vec![&a, b], vec![b, &a]] {
                assert_eq!(deduplicated_effective_method_candidates(candidates, None,
                    symbols, &FactSet::default()).len(), 2);
            }
        }
    }

    #[test]
    fn semantic_hierarchy_signature_rust_convenience_alias_is_not_a_java_owner() {
        let (source, _, diagnostics) = prepared("package p;class FooBar{}class Host{void f(FooBar x){}}");
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let symbols = &source.symbols;
        assert_eq!(exact_original_signature_owner("FooBar", symbols), Some("FooBar"));
        assert_eq!(exact_original_signature_owner("p.FooBar", symbols), Some("FooBar"));
        assert_eq!(exact_original_signature_owner("foo_bar", symbols), None);
        let mut method = symbols.methods_by_type["Host"][0].clone();
        method.params[0].ty = named("p.FooBar");
        let source_key = semantic_hierarchy_method_signature(&method, &HashMap::new(), symbols);
        method.params[0].ty = named("foo_bar");
        assert_ne!(source_key, semantic_hierarchy_method_signature(&method, &HashMap::new(), symbols));
    }

    #[test]
    fn semantic_hierarchy_signature_reference_return_cannot_be_implemented_by_boxing_or_primitive_widening() {
        let (source, _, _) = prepared("package p;class DD{}interface A<T>{Object f(T x);}class C{public int f(DD x){return 1;}}");
        let symbols = &source.symbols;
        let parent = &symbols.methods_by_type["A"][0];
        let parent = substitute_method_symbol(parent, &HashMap::from([(parent.owner_type_params[0].clone(), named("DD"))]));
        let child = &symbols.methods_by_type["C"][0];
        assert!(!invocation::override_return_subtype(child, &parent, symbols, &FactSet::default()));
        assert_eq!(deduplicated_effective_method_candidates(vec![&parent,child], None, symbols, &FactSet::default()).len(), 2);
        let mut wide = child.clone(); wide.return_type = JavaType::Primitive(PrimitiveType::Long);
        assert!(!invocation::override_return_subtype(child, &wide, symbols, &FactSet::default()));
        let mut unknown = child.clone(); unknown.return_type = JavaType::Unknown("same".into());
        assert!(!invocation::override_return_subtype(&unknown, &unknown, symbols, &FactSet::default()));
        for ty in [JavaType::Array(Box::new(JavaType::Unknown("unresolved".into()))),
            JavaType::Named { name: "java.util.List".into(), args: vec![JavaType::Unknown("unresolved".into())] }] {
            unknown.return_type = ty;
            assert!(!invocation::override_return_subtype(&unknown, &unknown, symbols, &FactSet::default()));
        }
    }

    #[test]
    fn semantic_hierarchy_signature_erasure_bucket_does_not_prove_invariant_generic_override() {
        let (source, _, _) = prepared("package p;class G<U>{}interface A<T>{void f(T x);}class C{public void f(G<String> x){}}");
        let symbols = &source.symbols;
        let parent = &symbols.methods_by_type["A"][0];
        let parent = substitute_method_symbol(parent, &HashMap::from([(parent.owner_type_params[0].clone(), JavaType::Named {
            name:"G".into(), args:vec![named("java.lang.Integer")] })]));
        let child = &symbols.methods_by_type["C"][0];
        assert_eq!(semantic_hierarchy_method_signature(&parent,&HashMap::new(),symbols),
            semantic_hierarchy_method_signature(child,&HashMap::new(),symbols));
        assert!(!source_override_formals_equivalent(&parent,child,symbols,&FactSet::default()));
        for candidates in [vec![&parent,child],vec![child,&parent]] {
            assert_eq!(deduplicated_effective_method_candidates(candidates,None,symbols,&FactSet::default()).len(),2);
        }
    }

    #[test]
    fn current_original_owner_lease_rejects_same_size_duplicate_removed_and_swapped_identities() {
        let (source, _, _) = prepared(SOURCE);
        let original=&source.symbols;
        assert_eq!(exact_original_signature_owner("DD",original),Some("DD"));
        assert_eq!(exact_original_signature_owner("p.DD",original),Some("DD"));
        assert_eq!(original.current_original_type_owner("p.DD"),Some("DD"));
        let dd=original.original_declarations_by_type["DD"].clone();
        let use_id=original.original_declarations_by_type["Use"].clone();
        assert!(dd!=use_id);
        let refuses=|symbols:&ProgramSymbols| {
            assert_eq!(exact_original_signature_owner("DD",symbols),None);
            assert_eq!(exact_original_signature_owner("p.DD",symbols),None);
            assert_eq!(symbols.current_original_type_owner("DD"),None);
            assert_eq!(symbols.current_original_type_owner("p.DD"),None);
        };
        let mut duplicate=(**original).clone();
        duplicate.original_declarations_by_type.insert("Use".into(),dd.clone());
        assert_eq!(duplicate.original_declarations_by_type.len(),original.original_declarations_by_type.len());
        refuses(&duplicate);
        let mut removed=(**original).clone();
        removed.original_declarations_by_type.remove("DD");refuses(&removed);
        let mut swapped=(**original).clone();
        swapped.original_declarations_by_type.insert("DD".into(),use_id);
        swapped.original_declarations_by_type.insert("Use".into(),dd);
        assert_eq!(swapped.original_declarations_by_type.len(),original.original_declarations_by_type.len());
        // Each ID remains unique: association equality is independently required.
        refuses(&swapped);
        assert_eq!(swapped.current_original_type_owner("Use"),None);
        assert_eq!(exact_original_signature_owner("p.Use",&swapped),None);
    }

    #[test]
    fn active_local_original_owner_lease_rejects_foreign_duplicate_without_kind() {
        let (source,program,_) = prepared("package p;class Host{void first(){class Local{}}void second(){class Other{}}}");
        let host=&program.types[0];
        let first=host.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="first"=>Some(m),_=>None}).unwrap();
        let second=host.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="second"=>Some(m),_=>None}).unwrap();
        let local=first.body.as_ref().unwrap().statements.iter().find_map(|s|match s{Stmt::LocalType(t)=>Some(t),_=>None}).unwrap();
        let callable=(first.span.start(),first.span.end());
        let binding=source.symbols.active_local_type_binding(local,&host.name,callable).expect("actual local declaration belongs to first callable");
        assert!(source.symbols.active_local_type_binding(local,&host.name,(second.span.start(),second.span.end())).is_none());
        let mut symbols=(*source.symbols).clone();
        let id=symbols.original_declarations_by_type[&binding.owner].clone();
        assert!(!symbols.kind_by_type.contains_key("foreign"));
        symbols.original_declarations_by_type.insert("foreign".into(),id);
        assert!(symbols.active_local_type_binding(local,&host.name,callable).is_none());
        assert!(symbols.current_unique_original_owner(&binding.owner).is_none());
    }

    #[test]
    fn semantic_hierarchy_signature_reused_original_owner_does_not_grant_alias_equivalence() {
        let (source, _, _) = prepared(SOURCE);
        let mut symbols = (*source.symbols).clone();
        let id = symbols.original_declarations_by_type["DD"].clone();
        symbols.original_declarations_by_type.insert("foreign".into(), id);
        assert_eq!(exact_original_signature_owner("p.DD", &symbols), None);
        assert_eq!(exact_original_signature_owner("DD", &symbols), None);
    }
}

#[cfg(test)]
#[path = "resolve_unary_contracts.rs"]
mod unary_contracts;

#[cfg(test)]
#[path="resolve_parameter_scope_tests.rs"]
mod parameter_source_scope_contracts;


#[cfg(test)]
mod source_prefix_field_model_contracts {
    use super::*;
    use crate::java_ir::ImportDecl;

    fn prepared(source:&str)->Program {
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let mut program=parsed.program;
        fn rename(ty:&mut TypeDecl) {
            let names=ty.source_names.as_ref().unwrap();
            ty.name=crate::java_naming::rust_name_for_java_named_type(&names.canonical);
            for member in &mut ty.members {if let Member::Type(child)=member {rename(child);}}
        }
        for ty in &mut program.types {rename(ty);}
        program
    }

    #[test]
    fn prepared_raw_member_type_prefix_is_selected_only_in_exact_lexical_scope() {
        let program=prepared("class Owner {static class java {static class lang {static class System {static int out;}}} static class Child {}} class Other {static class java {}} ");
        let symbols=source_symbols_from_program(&program);
        let owner=&program.types[0];let other=&program.types[1];
        let aliases=symbols.lexical_source_type_aliases(&owner.name);
        let selected=aliases.iter().find(|(raw,_)|raw=="java").unwrap().1.clone();
        let actual_java=owner.members.iter().find_map(|m|match m {Member::Type(t) if t.source_names.as_ref().unwrap().original_declaration.as_ref().unwrap().original_name()=="java"=>Some(t),_=>None}).unwrap();
        let expected=symbols.symbols.original_signature_owners.get(&actual_java.source_names.as_ref().unwrap().canonical).unwrap();
        assert_eq!(&selected,expected);
        assert_eq!(symbols.symbols.original_declarations_by_type.get(&selected),actual_java.source_names.as_ref().unwrap().original_declaration.as_ref());
        let nested=symbols.symbols.lexical_source_type_name("java.lang.System",&owner.name).unwrap();
        let names=symbols.symbols.original_signature_owners.get("Owner.java.lang.System").unwrap();
        assert_eq!(&nested,names);
        assert_ne!(symbols.lexical_source_type_aliases(&other.name).into_iter().find(|(raw,_)|raw=="java").unwrap().1,selected);
        let mut env=TypeEnv::new();
        env.insert_static_type_alias("java","foreign.java"); // selected import is weaker than a real lexical member
        for (raw,owner) in aliases {env.insert_static_type_alias(raw,owner);}
        assert_eq!(env.static_type_alias("java"),Some(selected.as_str()));
        assert!(crate::call_plan::native_system_stream_field(&crate::parser::parse_expr("java.lang.System"),"out",&env,&FactSet::default()).is_none());
        env.insert_type_param_declaration("java",None);
        assert!(crate::call_plan::native_system_stream_field_type(&crate::parser::parse_expr("java.lang.System"),"out",&env,&FactSet::default()).is_none());
        let inherited=prepared("class Parent {static class java {}} class Child extends Parent {}");
        let inherited_symbols=source_symbols_from_program(&inherited);
        assert!(inherited_symbols.lexical_source_type_aliases("Child").iter().any(|(raw,_)|raw=="java"),"existing certified inherited member aliases use the same actual original raw name");

    }

    #[test]
    fn sibling_nested_raw_type_and_reparented_original_never_enter_caller_scope() {
        let mut program=prepared("class Owner {static class Left {static class java {}} static class Right {}} ");
        let symbols=source_symbols_from_program(&program);
        let owner=&program.types[0];
        let right=owner.members.iter().find_map(|m|match m {Member::Type(t) if t.name.ends_with("Right")=>Some(t),_=>None}).unwrap();
        assert!(!symbols.lexical_source_type_aliases(&right.name).iter().any(|(raw,_)|raw=="java"));
        assert!(symbols.symbols.lexical_source_type_name("java",&right.name).is_none());
        let root=&mut program.types[0];
        let left=root.members.iter_mut().find_map(|m|match m {Member::Type(t) if t.name.ends_with("Left")=>Some(t),_=>None}).unwrap();
        let moved=left.members.remove(0);
        let right=root.members.iter_mut().find_map(|m|match m {Member::Type(t) if t.name.ends_with("Right")=>Some(t),_=>None}).unwrap();
        right.members.push(moved);let right_name=right.name.clone();
        let changed=source_symbols_from_program(&program);
        assert!(!changed.lexical_source_type_aliases(&right_name).iter().any(|(raw,_)|raw=="java"),"original parent syntax identity must match current enclosing declaration");
        let mut raw=crate::parser::parse_java_source("class Owner {static class Left {static class java {}} static class Right {}} ").program;
        let root=&mut raw.types[0];let left=root.members.iter_mut().find_map(|m|match m{Member::Type(t) if t.name=="Left"=>Some(t),_=>None}).unwrap();let moved=left.members.remove(0);
        let right=root.members.iter_mut().find_map(|m|match m{Member::Type(t) if t.name=="Right"=>Some(t),_=>None}).unwrap();right.members.push(moved);
        let wrong=source_symbols_from_program(&raw);
        assert!(wrong.symbols.lexical_source_type_name("java","Owner.Right").is_none(),"a physical-parent convenience alias cannot restore a rejected original parent");

    }

    #[test]
    fn scoped_prefix_receipt_ignores_weak_aliases_but_retains_import_ambiguity_and_binders() {
        let program=prepared("class Host {static class Sibling {static class java {}}} class Other {static class System {}} ");
        let symbols=source_symbols_from_program(&program);let owner=&program.types[0];
        let mut env=TypeEnv::new();
        env.insert_static_type_alias("java","Host.Sibling.java");
        env.insert_static_type_alias("System","Other.System");
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&owner.name,&[]).unwrap());
        let qualified=crate::parser::parse_expr("java.lang.System");let facts=FactSet::default();
        assert_eq!(crate::call_plan::native_system_stream_field(&qualified,"out",&env,&facts),Some(crate::call_plan::NativeSystemStream::Out),"weak convenience aliases cannot capture a package prefix");
        assert_eq!(crate::call_plan::native_system_stream_field(&Expr::Var("System".into(), Default::default()),"out",&env,&facts),Some(crate::call_plan::NativeSystemStream::Out));
        let imports=vec![ImportDecl{path:"foreign.java".into(),is_static:false,is_wildcard:false}];
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&owner.name,&imports).unwrap());
        assert!(crate::call_plan::native_system_stream_field(&qualified,"out",&env,&facts).is_none(),"an actual imported TYPE named java wins over the package prefix");
        let ambiguous=vec![ImportDecl{path:"foreign.System".into(),is_static:false,is_wildcard:false},ImportDecl{path:"other.System".into(),is_static:false,is_wildcard:false}];
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&owner.name,&ambiguous).unwrap());
        assert!(crate::call_plan::native_system_stream_field(&Expr::Var("System".into(), Default::default()),"out",&env,&facts).is_none());
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&owner.name,&[]).unwrap());
        env.insert_type_param_declaration("java",None);
        assert!(crate::call_plan::native_system_stream_field_type(&qualified,"out",&env,&facts).is_none());
    }

    #[test]
    fn source_static_import_kind_keeps_type_value_and_method_names_distinct() {
        let parsed=crate::parser::parse_java_source("class Host {} class TypeImport {static class java {}} class ValueImport {static int java;} class MethodImport {static void java(){}} class InheritedImport extends TypeImport {} ");
        let symbols=source_symbols_from_program(&parsed.program);let mut env=TypeEnv::new();let facts=FactSet::default();let receiver=crate::parser::parse_expr("java.lang.System");
        let import=|path:&str,wildcard|ImportDecl{path:path.into(),is_static:true,is_wildcard:wildcard};
        for (path,wildcard) in [("TypeImport.java",false),("TypeImport",true),("InheritedImport.java",false),("InheritedImport",true)] {
            let scope=symbols.scoped_type_prefix_bindings("Host",&[import(path,wildcard)]).unwrap();
            assert!(scope.get("java").flatten().is_some());assert!(!scope.is_value_prefix("java"));
            env.set_scoped_type_prefix_bindings(scope);assert!(crate::call_plan::native_system_stream_field(&receiver,"out",&env,&facts).is_none());
        }
        for (path,wildcard) in [("ValueImport.java",false),("ValueImport",true)] {
            let scope=symbols.scoped_type_prefix_bindings("Host",&[import(path,wildcard)]).unwrap();
            assert!(scope.is_value_prefix("java"));assert!(scope.get("java").is_none());
            env.set_scoped_type_prefix_bindings(scope);assert!(crate::call_plan::native_system_stream_field(&receiver,"out",&env,&facts).is_none());
        }
        for (path,wildcard) in [("MethodImport.java",false),("MethodImport",true)] {
            let scope=symbols.scoped_type_prefix_bindings("Host",&[import(path,wildcard)]).unwrap();
            assert!(!scope.is_value_prefix("java"));assert!(scope.get("java").is_none());
            env.set_scoped_type_prefix_bindings(scope);assert_eq!(crate::call_plan::native_system_stream_field(&receiver,"out",&env,&facts),Some(crate::call_plan::NativeSystemStream::Out));
        }
        let mut merged=crate::parser::parse_java_source("package caller; public class Host {}").program;
        merged.types.extend(crate::parser::parse_java_source("package foreign; public class java {}").program.types);
        let packages=source_symbols_from_program(&merged);
        let scope=packages.scoped_type_prefix_bindings("Host",&[ImportDecl{path:"foreign".into(),is_static:false,is_wildcard:true}]).unwrap();
        assert!(scope.get("java").flatten().is_some(),"source package on-demand lookup is package exact");
        env.set_scoped_type_prefix_bindings(scope);assert!(crate::call_plan::native_system_stream_field(&receiver,"out",&env,&facts).is_none());

    }

    #[test]
    fn actual_local_type_statement_controls_only_following_block_scope_with_exact_callable_origin() {
        let parsed=crate::parser::parse_java_source(include_str!("../tests/fixtures/qualified_system/LocalPrefixSystemProbe.java"));
        let symbols=source_symbols_from_program(&parsed.program);let root=&parsed.program.types[0];
        let method=root.members.iter().find_map(|m|match m{Member::Method(m) if m.name=="run"=>Some(m),_=>None}).unwrap();
        let block=method.body.as_ref().unwrap().statements.iter().find_map(|stmt|match stmt{Stmt::Block(block)=>Some(block),_=>None}).unwrap();
        let local=block.statements.iter().find_map(|stmt|match stmt{Stmt::LocalType(local)=>Some(local),_=>None}).unwrap();
        let mut before=TypeEnv::new();before.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&root.name,&[]).unwrap());
        let written=crate::parser::parse_expr("java.lang.System");let facts=FactSet::default();
        assert_eq!(symbols.selected_type_expression_owner(&written,&root.name,&before,&[]).as_deref(),Some("java.lang.System"));
        assert!(source_static_type_receiver(&written,&root.name,&symbols.symbols,&before).is_none());
        let span=(method.span.start(),method.span.end());
        let binding=symbols.active_local_type_binding(local,&root.name,Some(span)).expect("actual statement in exact original callable");
        assert!(symbols.active_local_type_binding(local,&root.name,Some((span.0+1,span.1))).is_none());
        let mut inside=before.clone();inside.note_local_type_prefix(local);inside.install_active_local_type(binding);
        let selected=symbols.selected_type_expression_owner(&written,&root.name,&inside,&[]).expect("local member TYPE");
        assert_ne!(selected,"java.lang.System");assert!(symbols.has_source_type(&selected));
        assert!(crate::call_plan::native_system_stream_field(&written,"out",&inside,&facts).is_none());
        assert_eq!(crate::call_plan::native_system_stream_field(&written,"out",&before,&facts),Some(crate::call_plan::NativeSystemStream::Out),"outside block remains unchanged");
        inside.clear_local_scope();
        assert_eq!(crate::call_plan::native_system_stream_field(&written,"out",&inside,&facts),Some(crate::call_plan::NativeSystemStream::Out),"field scope cannot borrow ctor/method local TYPE bindings");
    }

    #[test]
    fn actual_field_model_type_controls_overload_and_rich_shape_before_native_default() {
        let parsed=crate::parser::parse_java_source("class Probe {static int take(int x){return 1;} static int take(java.io.PrintStream x){return 2;} static int run(){return take(java.lang.System.out);}} ");
        let mut facts=FactSet::default();
        facts.external_field_facts.push(crate::facts::ExternalFieldFact{field:crate::facts::FieldKey::named("java.lang.System","out"),field_type:Some(JavaType::Primitive(PrimitiveType::Int)),field_kind:crate::facts::ExternalFieldKind::StaticFinal,provenance:FactProvenance::UserOverride});
        let resolved=resolve_program_with_source_program_and_facts(&parsed.program,parsed.diagnostics,&parsed.program,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let method=resolved.program.types[0].members.iter().find_map(|m|match m{Member::Method(m) if m.name=="run"=>Some(m),_=>None}).unwrap();
        let Stmt::Return(Some(Expr::Call{resolved:Some(call),..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("source selected call")};
        assert_eq!(call.rust_name,"take_int");
        let expr=crate::parser::parse_expr("java.lang.System.out");
        let shape=crate::expr_shape::infer_expr_shape_with_context(&expr,&crate::expr_shape::ShapeEnv::new(),crate::expr_shape::ExprShapeContext::new(None,None,Some(&facts)));
        assert_eq!(shape.java_ty,JavaType::Primitive(PrimitiveType::Int));
        let owner=crate::parser::parse_expr("java.lang.System");
        assert!(crate::call_plan::native_system_stream_field(&owner,"out",&TypeEnv::new(),&facts).is_none());
        // The context-free query still knows the default JDK declaration.
        assert_eq!(crate::types::infer_member_access_type(&owner,"out",&TypeEnv::new()),Some(JavaType::Named{name:"java.io.PrintStream".into(),args:vec![]}));
    }
    #[test]
    fn selected_source_static_field_qualifies_declaring_scope_and_light_type_without_native_fallback(){
        let program=prepared("class Host {static class Sink {int seen;} static class java {static class lang {static class System {static Sink out;}}}} class Other {static class Sink {}} ");
        let symbols=source_symbols_from_program(&program);let mut env=TypeEnv::new();
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&program.types[0].name,&[]).unwrap());
        let receiver=crate::parser::parse_expr("java.lang.System");
        let field=env.scoped_type_prefix_bindings().unwrap().source_static_field(&receiver,"out",&env).expect("selected source VALUE field");
        assert!(field.declaring_owner.ends_with("System"));
        let expected=JavaType::Named{name:symbols.symbols.lexical_source_type_name("Sink",&field.declaring_owner).unwrap(),args:vec![]};
        assert_eq!(field.java_type,expected);
        assert_eq!(crate::types::infer_member_access_type(&receiver,"out",&env),Some(expected.clone()));
        assert_eq!(current_source_type_qualified_member_type(&receiver,"out",&program.types[0].name,&symbols.symbols,&env),Some(expected));
        assert!(env.scoped_type_prefix_bindings().unwrap().source_static_field(&receiver,"OUT",&env).is_none(),"exact Java field spelling, not compatibility snake aliases");
        assert!(crate::call_plan::native_system_stream_field(&receiver,"out",&env,&FactSet::default()).is_none());
        let collision=prepared("class Collision {static int fooBar;static long foo_bar;}");let symbols=source_symbols_from_program(&collision);let mut env=TypeEnv::new();
        env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&collision.types[0].name,&[]).unwrap());
        let selected=env.scoped_type_prefix_bindings().unwrap().source_static_field(&Expr::Var("Collision".into(), Default::default()),"foo_bar",&env).unwrap();
        assert!(matches!(selected.java_type,JavaType::Unknown(_)),"normalized field collision cannot acquire a first-match Java type");assert!(!selected.storage_key_unique,"shared Rust field key is explicitly unsupported, never first-match layout");
    }

    #[test]
    fn source_field_declaration_qualification_retains_owned_generic_binder(){
        let program=prepared("class Host<T> {static class Box<U>{} Box<T> value;}");let symbols=source_symbols_from_program(&program);
        let owner=symbols.symbols.source_type_name(&program.types[0].name);
        let declared=symbols.symbols.fields_for_hierarchy(owner).into_iter().find(|field|field.java_name=="value").unwrap();
        let qualified=symbols.symbols.member_type_in_owner(&declared.ty,&declared.declaring_type,&[]);
        let JavaType::Named{name,args}=qualified else{panic!("qualified generic field")};
        assert!(name.ends_with("Box"));assert_eq!(args,vec![JavaType::Named{name:"T".into(),args:vec![]}]);
    }

    #[test]
    fn active_local_source_utility_type_blocks_native_before_and_after_scope_only(){
        let program=prepared("class Host {static void run(){java.lang.System.identityHashCode(null);{class java {static class lang {static class System {static int identityHashCode(Object x){return 42;}}}} java.lang.System.identityHashCode(null);} java.lang.System.identityHashCode(null);}} ");
        let symbols=source_symbols_from_program(&program);let root=&program.types[0];
        let method=root.members.iter().find_map(|member|match member{Member::Method(m)=>Some(m),_=>None}).unwrap();
        let block=method.body.as_ref().unwrap().statements.iter().find_map(|stmt|match stmt{Stmt::Block(b)=>Some(b),_=>None}).unwrap();
        let local=block.statements.iter().find_map(|stmt|match stmt{Stmt::LocalType(t)=>Some(t),_=>None}).unwrap();
        let mut before=TypeEnv::new();before.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings(&root.name,&[]).unwrap());
        let receiver=crate::parser::parse_expr("java.lang.System");let facts=FactSet::default();
        assert!(crate::call_plan::native_utility_owner_for_scope_test(&receiver,&before,&facts));
        let mut inside=before.clone();inside.note_local_type_prefix(local);inside.install_active_local_type(symbols.active_local_type_binding(local,&root.name,Some((method.span.start(),method.span.end()))).unwrap());
        assert!(!crate::call_plan::native_utility_owner_for_scope_test(&receiver,&inside,&facts));
        let args=[Expr::Literal(crate::java_ir::Literal::Null)];
        assert!(crate::call_plan::plan_native_java_static_owner_call_with_facts("java.lang.System","identityHashCode",Some(&args),&inside,&facts).is_none(),"direct static/refinement path must share active TYPE proof");
        assert!(crate::call_plan::plan_native_java_static_owner_call_with_facts("java.lang.System","identityHashCode",Some(&args),&before,&facts).is_some(),"native JDK before/outside lexical block remains available");
        assert!(crate::call_plan::native_utility_owner_for_scope_test(&receiver,&before,&facts));
    }

}

#[cfg(test)]
#[path="resolve_scoped_receiver_contracts.rs"]
mod scoped_receiver_body_contracts;

#[cfg(test)]
mod initializer_prefix_publication_contracts {
    use super::*;
    #[test]
    fn missing_initializer_scope_cannot_publish_prefixes_from_ambient_imports(){
        let source="package p; import p.Holder.java; class Host { {int n=1;} } class Holder {static class java{}}";
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::InstanceInitializer(_))),"actual parser initializer, not a constructor/method stand-in");
        let symbols=source_symbols_from_program(&parsed.program);let owner=&parsed.program.types[0];
        let unconditionally=symbols.scoped_type_prefix_bindings(&owner.name,&parsed.program.imports).expect("ambient source imports are sufficient for the unguarded publication bug");
        assert!(unconditionally.get("java").flatten().is_some(),"actual imported SOURCE type establishes the counterexample");
        let facts=FactSet::default();let external=ResolverExternalFacts::new(&facts).with_import_rows(&parsed.program.imports);
        assert!(!external.type_prefix_imports.is_empty());assert!(external.initializer_scope.is_none());
        assert!(external.initializer_prefix_bindings(&symbols.symbols,&owner.name).is_none(),"import membership alone never creates initializer TYPE authority");
        let mut env=collect_field_env(owner,&symbols.symbols);
        if let Some(bindings)=external.initializer_prefix_bindings(&symbols.symbols,&owner.name){env.set_scoped_type_prefix_bindings(bindings);}
        assert!(env.scoped_type_prefix_bindings().is_none(),"legacy missing-role path retains its existing field-only environment");
    }
}

#[cfg(test)]
#[path = "resolve_constructor_owner_context_tests.rs"]
mod constructor_owner_context_contracts;

#[cfg(test)]
#[path = "resolve_constructor_expression_context_tests.rs"]
mod constructor_expression_context_tests;

#[cfg(test)]
#[path = "resolve_lambda_exception_contract_tests.rs"]
mod lambda_exception_contract_tests;

#[cfg(test)]
#[path = "resolve_cli_generation_contract_tests.rs"]
mod cli_generation_contracts;

#[cfg(test)]
#[path="resolve_native_schema_widening_tests.rs"]
mod native_schema_widening_contracts;
#[cfg(test)]
mod inherited_source_identity_candidate_contracts {
    use super::*;
    fn prepared(sources:&[&str])->Program {
        let mut units=sources.iter().map(|source|{
            let parsed=crate::parser::parse_java_source(source);
            assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);parsed.program
        }).collect::<Vec<_>>();
        let mut refs=units.iter_mut().zip(sources).map(|(unit,source)|(unit,*source)).collect::<Vec<_>>();
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut refs).expect("complete original SOURCE census");
        drop(refs);
        for(unit,source)in units.iter_mut().zip(sources){crate::prepare_program_after_parse(unit,source);}
        let mut namespace=Program::default();
        for unit in units{crate::merge_program_context(&mut namespace,unit);}
        // This test needs actual prepared names/IDs; a TYPE publication lease
        // is not needed to inspect the NAME product and raw ProgramSymbols.
        drop(receipt);qualify_nested_type_names(&mut namespace);namespace
    }
    fn owner(program:&Program,canonical:&str)->String {
        fn find(types:&[TypeDecl],canonical:&str)->Option<String>{
            for ty in types {
                if ty.source_names.as_ref().is_some_and(|names|names.canonical==canonical){return Some(ty.name.clone());}
                for member in &ty.members {if let Member::Type(child)=member{
                    if let Some(found)=find(std::slice::from_ref(child),canonical){return Some(found);}
                }}
            }None
        }
        find(&program.types,canonical).expect("actual SOURCE owner")
    }
    #[test]
    fn inherited_source_candidates_recover_accessible_origin_after_package_filter() {
        let program=prepared(&[
            "package p; public class A { static class Nominal {} }",
            "package p; public interface PublicI { class Nominal {} }",
            "package p; public class B extends A implements PublicI {}",
            "package q; public class C extends p.B { Nominal field; }",
        ]);
        let ids=source_type_identity_aliases(&program);let b=owner(&program,"p.B");let c=owner(&program,"q.C");let target=owner(&program,"p.PublicI.Nominal");
        assert_eq!(ids.member_bindings[&b].get("Nominal"),Some(&None));
        assert_eq!(ids.member_bindings[&c].get("Nominal"),Some(&Some(target.clone())));
        let symbols=ProgramSymbols::from_program(&program);
        assert_eq!(symbols.member_type_owner(&c,"Nominal"),Some(target.clone()));
        assert_eq!(symbols.member_type_in_owner(&crate::parser::parse_hierarchy_type("Nominal"),&c,&[]),crate::parser::parse_hierarchy_type(&target));
        assert!(matches!(symbols.member_type_in_owner(&crate::parser::parse_hierarchy_type("Nominal"),&b,&[]),JavaType::Unknown(_)));
    }
    #[test]
    fn inherited_source_candidates_cannot_resurrect_or_leak_unrelated_parent_import() {
        let program=prepared(&[
            "package p; public class A { static class Nominal {} }",
            "package q; public class B extends p.A {}",
            "package p; public class C extends q.B {}",
            "package other; public class Unrelated { public static class Nominal {} }",
            "package use; import external.Unrelated; public class Host extends Unrelated {}",
        ]);
        let ids=source_type_identity_aliases(&program);let b=owner(&program,"q.B");let c=owner(&program,"p.C");let host=owner(&program,"use.Host");
        assert!(!ids.member_bindings[&b].contains_key("Nominal"));assert!(!ids.member_bindings[&c].contains_key("Nominal"));
        assert!(!ids.member_bindings[&host].contains_key("Nominal"));assert!(ids.unknown_inherited.contains(&host));
        let symbols=ProgramSymbols::from_program(&program);
        assert_eq!(symbols.lexical_source_type_binding("Nominal",&host),Some(None));
        assert!(!symbols.lexical_source_type_aliases(&host).iter().any(|(raw,_)|raw=="Nominal"));
        assert!(matches!(symbols.member_type_in_owner(&crate::parser::parse_hierarchy_type("Nominal"),&host,&[]),JavaType::Unknown(_)));
    }
    #[test]
    fn inherited_source_identity_requires_matching_independent_declaration_carrier() {
        let program=prepared(&["package p; class Base { public static class Nominal {} }"]);
        let base=owner(&program,"p.Base");
        let foreign=crate::parser::parse_java_source("package p; class Peer { public static class Nominal {} }").program;
        assert_eq!(program.types[0].span,foreign.types[0].span,"foreign identity has the same span and kind");
        for replacement in [None,foreign.types[0].original_declaration.clone()]{
            let mut stale=program.clone();stale.types[0].original_declaration=replacement;
            let ids=source_type_identity_aliases(&stale);
            assert!(ids.unknown_inherited.contains(&base));
            assert_eq!(ids.aliases.get("p.Base"),Some(&None));
            assert_eq!(ids.aliases.get("p.Base.Nominal"),Some(&None));
            assert!(!ids.inherited.values().any(|owner|owner==&base));
        }
    }
    #[test]
    fn inherited_source_identity_accepts_only_declared_or_exact_captured_surfaces() {
        let program=prepared(&[
            "package p; class Box<T> { class Inner<U> {} static class Static<V> {} class Mid<V> { class Deep<W> {} } } class Other<T> {}",
        ]);
        fn declaration_mut<'a>(types:&'a mut[TypeDecl],name:&str)->Option<&'a mut TypeDecl>{
            for ty in types{
                if ty.name==name{return Some(ty);}
                for member in &mut ty.members{if let Member::Type(child)=member{
                    if let Some(found)=declaration_mut(std::slice::from_mut(child),name){return Some(found);}
                }}
            }None
        }
        let inner=owner(&program,"p.Box.Inner");let stat=owner(&program,"p.Box.Static");let deep=owner(&program,"p.Box.Mid.Deep");
        let ids=source_type_identity_aliases(&program);
        assert!(!ids.unknown_inherited.contains(&inner));assert!(!ids.unknown_inherited.contains(&deep));
        assert_eq!(ids.aliases.get("p.Box.Inner"),Some(&Some(inner.clone())));
        let mut declared=program.clone();let own=declaration_mut(&mut declared.types,&inner).unwrap();
        own.type_params.truncate(1);own.type_param_bounds.truncate(1);
        assert!(!source_type_identity_aliases(&declared).unknown_inherited.contains(&inner),"authentic own-only NAME surface is not a physical ABI receipt");
        for mutation in ["extra","wrong","bound","static"]{
            let mut stale=program.clone();let name=if mutation=="static"{&stat}else{&inner};let ty=declaration_mut(&mut stale.types,name).unwrap();
            match mutation{
                "extra"|"static"=>{ty.type_params.push("invented".into());ty.type_param_bounds.push(None);}
                "wrong"=>{*ty.type_params.last_mut().unwrap()="unrelated".into();}
                "bound"=>{*ty.type_param_bounds.last_mut().unwrap()=Some(crate::parser::parse_hierarchy_type("java.lang.Number"));}
                _=>unreachable!(),
            }
            assert!(source_type_identity_aliases(&stale).unknown_inherited.contains(name),"{mutation}");
        }
        let mut reparented=program.clone();let box_name=owner(&program,"p.Box");let other_name=owner(&program,"p.Other");
        let parent=declaration_mut(&mut reparented.types,&box_name).unwrap();let position=parent.members.iter().position(|m|matches!(m,Member::Type(child)if child.name==inner)).unwrap();let child=parent.members.remove(position);
        declaration_mut(&mut reparented.types,&other_name).unwrap().members.push(child);
        assert!(source_type_identity_aliases(&reparented).unknown_inherited.contains(&inner),"a matching suffix under a foreign current parent is not capture transport");
    }
    #[test]
    fn inherited_source_candidates_changed_parent_cannot_replay_original_edge() {
        let mut program=prepared(&[
            "package p; public class Base { public static class Nominal {} }",
            "package p; public class Child extends Base {}",
        ]);
        let child=owner(&program,"p.Child");
        assert!(source_type_identity_aliases(&program).member_bindings[&child].get("Nominal").is_some_and(Option::is_some));
        let changed=program.types.iter_mut().find(|ty|ty.name==child).unwrap();changed.extends=Some("other.Unproved".into());
        let ids=source_type_identity_aliases(&program);
        assert!(ids.unknown_inherited.contains(&child));assert!(!ids.member_bindings[&child].contains_key("Nominal"));
        assert!(!ids.inherited.contains_key("p.Child.Nominal"));
        for binary in [false,true]{
            let mut forged=prepared(&["package p; public class Base { public static class Nominal {} }"]);
            let base=owner(&forged,"p.Base");let names=forged.types[0].source_names.as_mut().unwrap();
            if binary{names.binary="foreign.Base".into();}else{names.canonical="foreign.Base".into();}
            let invalid=source_type_identity_aliases(&forged);
            assert!(invalid.unknown_inherited.contains(&base));
            assert_eq!(invalid.aliases.get("foreign.Base"),Some(&None));
            assert_eq!(invalid.aliases.get("foreign.Base.Nominal"),Some(&None));
            assert!(!invalid.inherited.values().any(|target|target==&base));
        }
    }
    #[test]
    fn inherited_source_candidates_preserve_protected_private_and_body_self_precedence() {
        let program=prepared(&[
            "package p; public class Base { protected static class Kept {} private static class Hidden {} public static class Child {} }",
            "package q; public class Child extends p.Base {}",
        ]);
        let ids=source_type_identity_aliases(&program);let child=owner(&program,"q.Child");let kept=owner(&program,"p.Base.Kept");let self_shadow=owner(&program,"p.Base.Child");
        assert_eq!(ids.member_bindings[&child].get("Kept"),Some(&Some(kept)));
        assert!(!ids.member_bindings[&child].contains_key("Hidden"));
        let symbols=ProgramSymbols::from_program(&program);
        assert_eq!(symbols.lexical_source_type_binding("Child",&child),Some(Some(self_shadow)));
        assert_eq!(symbols.member_type_in_header(&crate::parser::parse_hierarchy_type("q.Child"),&child),crate::parser::parse_hierarchy_type(&child));
    }
}

#[cfg(test)]
#[path = "resolve_source_interface_object_tests.rs"]
mod source_interface_object_contracts;

#[cfg(test)]
mod primitive_conditional_argument_contracts {
    use super::*;
    #[test]
    fn conditional_argument_types_select_actual_char_short_and_int_source_overloads() {
        let source=r#"class ConditionalArg {
 static int choose(char value){return 1;}
 static int choose(short value){return 2;}
 static int choose(int value){return 3;}
 static char identity(char value){return value;}
 static int dynamicInt(){return 7;}
 int literal(boolean flag,char c){return choose(flag?c:1);}
 int reversed(boolean flag,char c){return choose(flag?1:c);}
 int unary(boolean flag,char c){return choose(flag?c:+1);}
 int arithmetic(boolean flag,char c){return choose(flag?c:(1+2));}
 int dynamic(boolean flag,char c,int i){return choose(flag?c:i);}
 int outside(boolean flag,char c){return choose(flag?c:65536);}
 int signed(boolean flag,char c){return choose(flag?c:-1);}
 int bytes(boolean flag,byte b,short s){return choose(flag?b:s);}
 int deadCall(boolean flag,char c){return choose(flag?c:(false?dynamicInt():1));}
 char call(boolean flag,char c){return identity(flag?c:1);}
}"#;
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let resolved=resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let owner=&resolved.program.types[0];
        for (name,formal) in [("literal",PrimitiveType::Char),("reversed",PrimitiveType::Char),("unary",PrimitiveType::Char),("arithmetic",PrimitiveType::Char),("dynamic",PrimitiveType::Int),("outside",PrimitiveType::Int),("signed",PrimitiveType::Int),("bytes",PrimitiveType::Short),("deadCall",PrimitiveType::Int),("call",PrimitiveType::Char)] {
            let method=owner.members.iter().find_map(|member|match member{Member::Method(method) if method.name==name || method.name==crate::parser::to_snake_case(name)=>Some(method),_=>None}).unwrap();
            let Stmt::Return(Some(Expr::Call{resolved:Some(call),args,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("selected source call {name}")};
            assert_eq!(call.declaring_type,"ConditionalArg","{name}");
            assert_eq!(call.arg_target_types,vec![JavaType::Primitive(formal)],"exact selected overload {name}: {call:?}");
            assert_eq!(args.len(),1);
            assert!(matches!(args[0],Expr::Ternary{..}),"original conditional syntax must survive resolution");
            assert_eq!(call.return_type,JavaType::Primitive(if name=="call"{PrimitiveType::Char}else{PrimitiveType::Int}));
        }
    }
}

#[cfg(test)]
#[path = "resolve_callback_argument_target_contracts.rs"]
mod callback_argument_target_contracts;

#[cfg(test)]
#[path = "resolve_structured_capture_contracts.rs"]
mod structured_capture_contracts;

#[cfg(test)]
#[path = "resolve_qualified_exception_catch_tests.rs"]
mod qualified_exception_catch_contracts;

#[cfg(test)]
#[path = "resolve_local_wire_contracts.rs"]
mod local_wire_contracts;
