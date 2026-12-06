//! Private exact-current continuation. Public crate entry points below execute
//! specific compiler passes themselves; there is no pass-name/closure API and
//! no external operation that accepts a replacement body as proof.
use super::*;
use crate::java_ir::*;
use binding::InitializerTypeContext;
#[path = "constant_fields.rs"]
mod constant_fields;
pub(crate) use constant_fields::{CurrentSourceConstants, current_source_constants};
#[path = "declaration_projection.rs"]
mod declaration_projection;
pub(crate) use declaration_projection::{CurrentCaptureDeclarationProjection, SourceDeclarationSite, current_capture_declaration_projection, source_declaration_sites};
#[derive(Clone,PartialEq)]
struct InitializerInputFrame {path:PathBuf,role:OriginalTypeUnitRole}
#[derive(Clone,PartialEq)]
struct InitializerUniverse {environment:Arc<VerifiedOriginalEnvironment>,frames:Vec<InitializerInputFrame>}
/// Opaque scope-only metadata for every owned unit, including units without
/// initializer blocks. The snapshot strips this marker and all per-initializer
/// transport links; the immutable graph has no recursive Arc/equality cycle.
#[derive(Clone, PartialEq)]
struct LocalCaptureDerivation {
    root: OriginalDeclarationId,
    fields: Vec<(OriginalDeclarationId, crate::diagnostics::Span)>,
    prefix: usize,
}
#[derive(Clone,PartialEq)]
pub struct InitializerProgramContext {
    universe:Arc<InitializerUniverse>,
    program:Program,
    frames:Vec<usize>,
    bindings:Vec<InitializerTypeContext>,
    local_captures: Vec<LocalCaptureDerivation>,
}
impl std::fmt::Debug for InitializerProgramContext {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.debug_struct("InitializerProgramContext").field("owned_units",&self.universe.frames.len())
            .field("current_frames",&self.frames).field("initializer_bindings",&self.bindings.len()).finish()
    }
}
fn clean(program:&Program)->Program {
    let mut program=program.clone();program.initializer_type_context=None;
    tree::mutate(&mut program,&mut|init|init.original_initializer_context=None);program
}
fn stamps(program:&Program)->Vec<InitializerTypeContext>{
    let mut bindings=Vec::new();tree::visit(program,&mut|init|if let Some(context)=&init.original_initializer_context{
        let mut context=(**context).clone();context.program=None;bindings.push(context);
    });bindings
}
fn same_bindings(left:&[InitializerTypeContext],right:&[InitializerTypeContext])->bool{
    left==right&&left.iter().zip(right).all(|(left,right)|
        crate::original_java_authority::exact_block_image(&left.bound_body,&right.bound_body)
            &&crate::original_java_authority::exact_block_image(left.selection.original.body(),right.selection.original.body()))
}
fn ids(program:&Program)->Option<Vec<OriginalInitializerId>> {
    let mut values=Vec::new();let mut duplicate=false;
    tree::visit(program,&mut|init|if let Some(id)=init.original_initializer.as_deref(){
        if values.contains(id){duplicate=true;}values.push(id.clone());
    });(!duplicate).then_some(values)
}
struct Continuation {ids:Vec<OriginalInitializerId>,valid:bool,universe:Option<Arc<InitializerUniverse>>,frames:Vec<usize>,bindings:Vec<InitializerTypeContext>,local_captures:Vec<LocalCaptureDerivation>}
fn begin(program:&Program)->Continuation {
    let identities=ids(program);let bindings=stamps(program);let mut valid=identities.is_some();
    let (universe,frames)=if let Some(origin)=&program.initializer_type_context {
        valid&=crate::original_java_authority::exact_program_image(&origin.program,&clean(program))
            &&same_bindings(&origin.bindings,&bindings);
        let mut seen=std::collections::BTreeSet::new();
        valid&=origin.frames.iter().all(|frame|*frame<origin.universe.frames.len()&&seen.insert(*frame));
        tree::visit(program,&mut|init|if let Some(context)=&init.original_initializer_context{
            valid&=context.execution==origin.universe.environment.execution
                &&context.program.as_ref().is_some_and(|saved|Arc::ptr_eq(saved,origin));
        });
        (Some(origin.universe.clone()),origin.frames.clone())
    } else {valid&=bindings.is_empty();(None,Vec::new())};
    let local_captures = program.initializer_type_context.as_ref().map(|origin| origin.local_captures.clone()).unwrap_or_default();
    Continuation{ids:identities.unwrap_or_default(),valid,universe,frames,bindings,local_captures}
}
fn invalidate(program:&mut Program){
    program.initializer_type_context=None;
    tree::mutate(program,&mut|init|if let Some(context)=&init.original_initializer_context{
        let mut context=(**context).clone();context.program=None;init.original_initializer_context=Some(Arc::new(context));
    });
}
fn finish(pass:Continuation,program:&mut Program) {
    if !pass.valid||ids(program).as_ref()!=Some(&pass.ids)||!same_bindings(&stamps(program),&pass.bindings) {invalidate(program);return;}
    let Some(universe)=pass.universe else {invalidate(program);return;};
    let snapshot=Arc::new(InitializerProgramContext{universe,program:clean(program),frames:pass.frames,bindings:pass.bindings,local_captures:pass.local_captures});
    tree::mutate(program,&mut|init|if let Some(context)=&init.original_initializer_context{
        let mut context=(**context).clone();context.program=Some(snapshot.clone());
        init.original_initializer_context=Some(Arc::new(context));
    });program.initializer_type_context=Some(snapshot);
}
pub(crate) fn bind_raw_units(units:&mut[(&mut Program,&str)],binding:Option<crate::original_string_type_binding::OriginalTypeContextBinding<'_>>,literal_rows:Option<&[crate::original_string_type_binding::PreparedClassLiteralIdentity]>)->Vec<String>{
    let exact=units.iter().all(|(program,source)|crate::parser::parse_exact_original(source,program).is_some());
    let identities=units.iter().map(|(program,_)|ids(program)).collect::<Vec<_>>();
    // This is the same actual complete source/path/role census consumed by the
    // binder, not source text/name membership or a registry of prior snapshots.
    let provenance=binding.and_then(|binding|{
        if binding.units.len()!=units.len(){return None;}
        let inputs=units.iter().zip(binding.units).map(|((program,source),(path,role))|OriginalTypeSelectionInput{path:*path,role:*role,source,program}).collect::<Vec<_>>();
        let census=binding.context.validate_raw_units(&inputs).ok()?;
        Some((Arc::new(InitializerUniverse{environment:binding.context.environment.clone(),frames:binding.context.units.iter().map(|unit|InitializerInputFrame{path:unit.path.clone(),role:unit.role}).collect()}),census.association.clone()))
    });
    let result=crate::original_string_type_binding::bind_raw_units_implementation(units,binding,literal_rows);
    if exact&&result.is_empty(){if let Some((universe,frames))=provenance{
        for (((program,_),identity),frame)in units.iter_mut().zip(identities).zip(frames){
            let mut valid=identity.is_some()&&ids(program)==identity;
            tree::visit(program,&mut|init|if let Some(context)=&init.original_initializer_context{
                valid&=context.program.is_none()&&init.analysis_frame().body.as_ref().is_some_and(|body|
                    crate::original_java_authority::exact_block_image(body,&context.bound_body))
                    &&context.execution==universe.environment.execution;
            });
            let bindings=stamps(program);
            finish(Continuation{ids:identity.unwrap_or_default(),valid,universe:Some(universe.clone()),frames:vec![frame],bindings,local_captures:Vec::new()},program);
        }
    }}result
}
pub(crate) fn prepare(program:&mut Program,source:&str)->Vec<String>{
    let pass=begin(program);let pending=crate::prepare_program_after_parse_implementation(program,source);finish(pass,program);pending
}
pub(crate) fn prepare_source_symbol_program(
    program:&mut Program,canonical:bool,prepared:bool,
)->(crate::scoped_type_parameters::BinderCatalog,Vec<String>){
    let pass=begin(program);
    let result=crate::resolve::prepare_source_symbol_program_implementation(program,canonical,prepared);
    finish(pass,program);result
}
pub(crate) fn prepare_source_symbol_names(
    program:&mut Program,inputs:crate::resolve::SourceSymbolNamingInputs,
)->crate::resolve::SourceSymbolNamingResult{
    let pass=begin(program);
    let result=crate::resolve::prepare_source_symbol_names_implementation(program,inputs);
    finish(pass,program);result
}
pub(crate) fn materialize_source_class_initializers(
    program:&mut Program,census:Option<&VerifiedSourceConstantCensus>,
)->Result<(),String>{
    let pass=begin(program);
    let result=crate::class_initialization::materialize_with_census(program,census);
    finish(pass,program);result
}
pub(crate) fn prepare_resolver_declaration_surface(program:&mut Program,symbols:&crate::resolve::SourceSymbols){
    let pass=begin(program);
    crate::resolve::prepare_resolver_declaration_surface_implementation(program,symbols);
    finish(pass,program);
}
pub(crate) fn assign_source_local_bindings(
    program:&mut Program,layouts:&crate::class_initialization::InitializationLayoutCatalog,
)->Result<(),String>{
    let pass=begin(program);
    let result=crate::resolve::assign_local_binding_ids_with_layouts(program,layouts);
    finish(pass,program);result
}
pub(crate) fn prepare_resolver_declaration_names(
    program:&mut Program,diagnostics:&mut crate::diagnostics::DiagnosticBag,symbols:&crate::resolve::SourceSymbols,
){
    let pass=begin(program);
    crate::resolve::prepare_resolver_declaration_names_implementation(program,diagnostics,symbols);
    finish(pass,program);
}
pub(crate) fn prepare_with_scopes(program:&mut Program,source:&str,scopes:&Result<Arc<crate::original_binder_body_scopes::OriginalBinderBodyScopes>,String>,used:&mut std::collections::BTreeSet<String>)->Vec<String>{
    let pass=begin(program);let pending=crate::prepare_program_after_parse_with_scopes_implementation(program,source,scopes,used);finish(pass,program);pending
}
pub(crate) fn normalize_binders(catalog:&crate::scoped_type_parameters::BinderCatalog,program:&mut Program)->Vec<String>{
    let pass=begin(program);let pending=catalog.normalize_implementation(program);finish(pass,program);pending
}
pub(crate) fn duplicate_names(programs:&mut[&mut Program]) {
    let passes=programs.iter().map(|program|begin(program)).collect::<Vec<_>>();
    crate::qualify_duplicate_program_type_names_implementation(programs);
    for (program,pass)in programs.iter_mut().zip(passes){finish(pass,program);}
}
pub(crate) fn merge(target:&mut Program,source:Program) {
    let a=begin(target);let b=begin(&source);let mut identities=a.ids;
    let mut valid=a.valid&&b.valid;let mut frames=a.frames;let mut bindings=a.bindings;
    let mut local_captures=a.local_captures;
    for derivation in b.local_captures {
        if local_captures.iter().any(|old|old.root==derivation.root){valid=false;}
        local_captures.push(derivation);
    }
    let universe=match(a.universe,b.universe){
        (Some(a),Some(b))=>{valid&=a==b;Some(a)},
        (Some(a),None)=>{valid&=source==Program::default();Some(a)},
        (None,Some(b))=>{valid&=*target==Program::default();Some(b)},
        (None,None)=>None,
    };
    for frame in b.frames{if frames.contains(&frame){valid=false;}frames.push(frame);}
    bindings.extend(b.bindings);
    for id in b.ids{if identities.contains(&id){valid=false;}identities.push(id);}
    crate::merge_program_context_implementation(target,source);
    finish(Continuation{ids:identities,valid,universe,frames,bindings,local_captures},target);
}
pub(crate) fn valid_current(program:&Program,init:&InstanceInitializerDecl)->bool {
    let pass=begin(program);if !pass.valid||pass.universe.is_none()||init.analysis_frame().body.is_none(){return false;}
    let mut members=0;tree::visit(program,&mut|current|if std::ptr::eq(current,init){members+=1;});members==1
}

pub(crate) fn optional(programs:&mut[&mut Program]) {
    let passes=programs.iter().map(|program|begin(program)).collect::<Vec<_>>();
    crate::resolve::normalize_native_optional_units_implementation(programs);
    for (program,pass)in programs.iter_mut().zip(passes){finish(pass,program);}
}
pub(crate) fn context_names(program:&mut Program) {
    let pass=begin(program);crate::resolve::assign_rust_names_to_context_program_implementation(program);finish(pass,program);
}
fn capture_core_matches(source:&TypeDecl,derived:&TypeDecl,prefix:usize)->bool {
    if prefix>derived.members.len(){return false;}
    let mut core=derived.clone();core.members.drain(..prefix);
    crate::original_java_authority::exact_type_image(source,&core)
}

pub(crate) fn capture(program:Program,facts:&crate::facts::FactSet)->Program {
    let mut pass=begin(&program);
    let (mut result, derivations)=crate::program_with_synthetic_local_capture_types_implementation(program,facts);
    for (original, derived) in derivations {
        // The executing transform visits genuine Stmt::LocalType nodes.
        // Named local type IDs encode callable ancestry in lexical_owners;
        // their separate enclosing_callable field is deliberately absent.
        let Some(root)=constant_fields::owner_identity(&original).filter(|_|
            original.source_names.is_none()).cloned() else {
            pass.valid=false;continue;
        };
        if constant_fields::owner_identity(&derived)!=Some(&root)
            || pass.local_captures.iter().any(|old|old.root==root) {
            pass.valid=false;continue;
        }
        let prefix=derived.members.len().checked_sub(original.members.len()).unwrap_or(usize::MAX);
        if !capture_core_matches(&original,&derived,prefix){pass.valid=false;continue;}
        let original_program=Program {types:vec![original],..Program::default()};
        let derived_program=Program {types:vec![derived],..Program::default()};
        let originals=super::super::source_constants::declared_fields(&original_program);
        let derived=super::super::source_constants::declared_fields(&derived_program);
        let mut fields=Vec::new();
        for (owner, field, _) in originals {
            if field.original_type_use.is_none() && !field.is_enum_constant(){continue;}
            let Some(owner)=constant_fields::owner_identity(owner) else {pass.valid=false;continue;};
            let matches=derived.iter().filter(|(candidate, copied, _)|
                constant_fields::owner_identity(candidate)==Some(owner) && copied.span==field.span
                    && constant_fields::same_field_image(field,copied)).collect::<Vec<_>>();
            let key=(owner.clone(),field.span);
            if matches.len()!=1 || fields.contains(&key){pass.valid=false;}else{fields.push(key);}
        }
        pass.local_captures.push(LocalCaptureDerivation {root,fields,prefix});
    }
    finish(pass,&mut result);result
}

/// Lookup never authorizes a detached clone. It returns the actual appended
/// owner from the exact published program, after the compiler's capture pass
/// recorded its derivation and the candidate still has that complete image.
pub(crate) fn captured_local_emission_type<'a>(
    program:&'a Program,candidate:&TypeDecl,
)->Result<Option<&'a TypeDecl>,String>{
    if program.initializer_type_context.is_none(){return Ok(None);}
    let pass=begin(program);
    if !pass.valid{return Err("captured local emission has no exact current program continuation".into());}
    let Some(id)=constant_fields::owner_identity(candidate) else{return Ok(None);};
    let Some(origin)=program.initializer_type_context.as_ref() else{return Ok(None);};
    if !origin.local_captures.iter().any(|derivation|&derivation.root==id){return Ok(None);}
    let mut roots=program.types.iter().filter(|owner|constant_fields::owner_identity(owner)==Some(id));
    let root=roots.next().ok_or("captured local emission root was omitted")?;
    if roots.next().is_some() || !crate::original_java_authority::exact_type_image(root,candidate){
        return Err("captured local emission differs from its exact published compiler derivation".into());
    }
    Ok(Some(root))
}
pub(crate) fn lift_anonymous(units:&mut[(&mut Program,&str,OriginalTypeUnitRole)],receipt:&crate::original_string_type_binding::OriginalTypeCensusReceipt,context:Option<&VerifiedAnonymousClassContext>)->Result<crate::anonymous_lifting::AnonymousLiftReport,String> {
    let passes=units.iter().map(|(program,_,_)|begin(program)).collect::<Vec<_>>();
    let result=crate::anonymous_lifting::lift_stateless_anonymous_units_implementation(units,receipt,context);
    for ((program,_,_),pass)in units.iter_mut().zip(passes){finish(pass,program);}
    result
}
/// This permit never escapes the one resolver invocation which created it.
/// Its private entries admit only aliases already produced by exact original
/// TYPE binding, after the whole input/census passed `begin`.
#[derive(Clone)]
pub(crate) struct ResolverInitializerPermit {
    allowed:Vec<Arc<join::InitializerSelection>>,verified_program:bool,
    types:Vec<(usize,ResolverInitializerOwner)>,
    anonymous:Vec<(ResolverInitializerExpressionSite,crate::original_java_authority::OriginalAnonymousClassId,ResolverInitializerOwner)>,
    constant_layouts:Result<Option<crate::class_initialization::InitializationLayoutCatalog>,String>,
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(crate) struct ResolverInitializerExpressionSite(usize);
impl ResolverInitializerExpressionSite {pub(crate) fn of(expr:&Expr)->Self{Self(expr as *const Expr as usize)}}
/// Query receipt for one exact current owner during this resolver invocation.
/// Pointer keys prevent a copied initializer/ID from borrowing another site.
#[derive(Clone)]
pub(crate) struct ResolverInitializerOwner {
    owner:InitializerOwner,
    members:Vec<(usize,OriginalInitializerId)>,
}
#[derive(Clone,Debug)]
pub(crate) struct ResolverInitializerScope { aliases:Vec<binding::InitializerQualifierAlias>,imports:Vec<ImportDecl> }
impl ResolverInitializerScope {
    pub(crate) fn install_aliases(&self,env:&mut crate::types::TypeEnv){for alias in &self.aliases{env.insert_static_type_alias(alias.token.clone(),alias.owner.clone());}}
    pub(crate) fn imports(&self)->&[ImportDecl]{&self.imports}
}
fn aliases_match(context:&InitializerTypeContext,init:&InstanceInitializerDecl)->bool {
    let mut matched=std::collections::BTreeSet::new();let mut valid=true;
    paths::sites(init.body(),&mut|path,site|if let paths::Site::Expression(expr)=site{
        if let Some(alias)=context.aliases.iter().find(|alias|alias.path==path){
            let receiver=match expr {Expr::Call{receiver:Some(value),..}|Expr::FieldAccess(value,_, _)=>Some(value.as_ref()),Expr::MethodReference{receiver:Some(value),..}=>Some(value.as_ref()),_=>None};
            valid&=matches!(receiver,Some(Expr::Var(token, _))if token==&alias.token)&&matched.insert(path);
        }
    });valid&&matched.len()==context.aliases.len()
}
impl ResolverInitializerPermit {
    pub(crate) fn has_verified_program(&self)->bool{self.verified_program}
    fn owner_from_members(&self,owner:InitializerOwner,members:&[Member])->Option<ResolverInitializerOwner>{
        if !self.verified_program{return None;}
        let mut sites=Vec::new();
        for member in members {if let Member::InstanceInitializer(init)=member {
            let id=init.original_initializer.as_deref()?;
            if id.owner!=owner||!self.allowed.iter().any(|selection|selection.id==*id){return None;}
            sites.push((init as *const InstanceInitializerDecl as usize,id.clone()));
        }}
        Some(ResolverInitializerOwner{owner,members:sites})
    }
    fn for_current_program(program:&Program)->Self {
        let checked=begin(program);let valid=checked.valid&&checked.universe.is_some();
        let mut allowed=Vec::new();
        if valid{tree::visit(program,&mut|init|if let Some(context)=&init.original_initializer_context{allowed.push(context.selection.clone());});}
        let mut result=Self{allowed,verified_program:valid&&program.initializer_type_context.is_some(),types:Vec::new(),anonymous:Vec::new(),constant_layouts:Ok(None)};
        fn capture_type(permit:&mut ResolverInitializerPermit,ty:&TypeDecl){
            let pointer=ty as *const TypeDecl as usize;
            if permit.types.iter().any(|(current,_)|*current==pointer){return;}
            let identity=if let Some(original)=ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()){
                Some(InitializerOwner::Named(original.clone()))
            }else{ty.compiler_anonymous_origin.as_ref().filter(|origin|origin.current_type_matches(ty)).map(|origin|InitializerOwner::Anonymous(origin.original().clone()))};
            if let Some(owner)=identity.and_then(|owner|permit.owner_from_members(owner,&ty.members)){permit.types.push((pointer,owner));}
            for member in &ty.members{match member{
                Member::Type(child)=>capture_type(permit,child),
                Member::Method(method)=>if let Some(body)=&method.body{capture_locals(permit,body);},
                Member::Constructor(ctor)=>if let Some(body)=&ctor.body{capture_locals(permit,body);},
                Member::InstanceInitializer(init)=>if let Some(body)=&init.analysis_frame().body{capture_locals(permit,body);},_=>{},
            }}
            for block in &ty.static_init_blocks{capture_locals(permit,&block.block);}
        }
        fn capture_locals(permit:&mut ResolverInitializerPermit,body:&Block){
            crate::semantic_analysis::walk_block_stmts(body,&mut|stmt|if let Stmt::LocalType(ty)=stmt{capture_type(permit,ty);});
        }
        for ty in &program.types{capture_type(&mut result,ty);}
        crate::semantic_analysis::walk_program_exprs(program,&mut|expr|{
            let Expr::New{origin,body:Some(members),..}=expr else{return;};
            let Some(original)=origin.anonymous_class()else{return;};
            if let Some(owner)=result.owner_from_members(InitializerOwner::Anonymous(original.clone()),members){
                result.anonymous.push((ResolverInitializerExpressionSite::of(expr),original.clone(),owner));
            }
        });result
    }
    pub(crate) fn owner_for_type(&self,owner:&TypeDecl)->Option<ResolverInitializerOwner>{
        let mut matches=self.types.iter().filter(|(pointer,_)|*pointer==owner as *const TypeDecl as usize);
        let result=matches.next()?.1.clone();if matches.next().is_some(){return None;}Some(result)
    }
    pub(crate) fn initialization_layout_for_type(&self,owner:&TypeDecl)
        ->Result<Option<&crate::class_initialization::InitializationLayout>,String>
    {
        match self.constant_layouts.as_ref().map_err(Clone::clone)? {
            Some(layouts)=>layouts.for_type(owner).map(Some),
            None=>Ok(None),
        }
    }
    pub(crate) fn owner_for_anonymous(&self,site:ResolverInitializerExpressionSite,original:&crate::original_java_authority::OriginalAnonymousClassId)->Option<ResolverInitializerOwner>{
        let mut matches=self.anonymous.iter().filter(|(current,id,_)|*current==site&&id==original);
        let result=matches.next()?.2.clone();if matches.next().is_some(){return None;}Some(result)
    }
    pub(crate) fn scope(&self,owner:&ResolverInitializerOwner,init:&InstanceInitializerDecl)->Option<ResolverInitializerScope>{
        let context=init.original_initializer_context.as_ref()?;
        if !self.allowed.iter().any(|selected|Arc::ptr_eq(selected,&context.selection))
            ||context.selection.id.owner!=owner.owner
            ||!owner.members.iter().any(|(pointer,id)|*pointer==init as *const InstanceInitializerDecl as usize&&id==&context.selection.id)
            ||init.analysis_frame().original_type_context.is_some()||!aliases_match(context,init){return None;}
        Some(ResolverInitializerScope{aliases:context.aliases.clone(),imports:context.imports.clone()})
    }
}
pub(crate) fn resolve(mut program:Program,mut diagnostics:crate::diagnostics::DiagnosticBag,symbols:&crate::resolve::SourceSymbols,facts:&crate::facts::FactSet)->crate::resolve::ResolvedProgram {
    let preparation=begin(&program);
    if !preparation.valid{diagnostics.error("original_initializer_type_derivation_pending","initializer TYPE context does not match the exact current resolver input");}
    // Execute the actual known declaration phase before taking address keys:
    // its member materialization may reallocate Vecs. This is not an API for
    // retaining authority over a caller-supplied replacement body.
    crate::resolve::prepare_resolver_declarations_implementation(&mut program,&mut diagnostics,symbols);
    finish(preparation,&mut program);
    let pass=begin(&program);
    let mut permit=ResolverInitializerPermit::for_current_program(&program);
    if symbols.prepared_original_types().is_some_and(|prepared|prepared.has_owned_source_constant_authority()) {
        let constants=crate::source_constant_plan::SourceConstantViews::from_prepared(symbols.prepared_original_types(),&[&program]);
        permit.constant_layouts=crate::class_initialization::InitializationLayoutCatalog::capture(&program,&constants).map(Some);
        if let Err(reason)=&permit.constant_layouts { diagnostics.error("source_constant_initializer_layout_pending",reason.clone()); }
    }
    let permit=Arc::new(permit);
    let mut result=crate::resolve::resolve_program_after_original_type_interpretation_implementation(program,diagnostics,symbols,facts,permit);
    finish(pass,&mut result.program);result
}
/// Exact borrowed final-body lease. Checking the whole recorded current program
/// happens before this value exists; callers cannot mutate the borrowed tree.
#[derive(Clone,Copy)]
pub(crate) struct CurrentInitializerTypeScope<'a>{context:&'a InitializerTypeContext,init:&'a InstanceInitializerDecl}
impl std::fmt::Debug for CurrentInitializerTypeScope<'_>{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("CurrentInitializerTypeScope").field("original",&self.context.selection.id).finish()}}
impl<'a> CurrentInitializerTypeScope<'a>{
    /// A selected call must belong to this actual current block, not merely
    /// to another original initializer retained in the same source owner.
    pub(crate) fn method_call_context(&self, expression:&Expr)->Option<crate::original_java_authority::OriginalExecutableContext>{
        use crate::original_java_authority::OriginalExecutableContext;
        let Expr::Call{origin,..}=expression else{return None;};
        let site=origin.original_site()?;
        let OriginalExecutableContext::InitializerBlock{owner,span,is_static:false,..}=site.executable_context() else{return None;};
        let original=&self.context.selection.id;
        if original.named_owner()!=Some(owner)
            ||site.original_source()!=original.original_source_arc().as_ref()
            ||span.start()!=original.original_byte_range().start
            ||span.end()!=original.original_byte_range().end{return None;}
        let mut count=0;
        crate::semantic_analysis::walk_block_exprs(self.init.body(),&mut|actual|
            if crate::original_java_authority::exact_expr_image(actual,expression){count+=1;});
        (count==1).then(||site.executable_context().clone())
    }
    /// Bind an original FIELD site to this exact current instance initializer.
    /// This grants the lexical context only, not the selected field, its value
    /// representation, initialization effects or an executable native body.
    pub(crate) fn field_selection_context(&self, expression:&Expr)->Option<crate::original_java_authority::OriginalExecutableContext>{
        use crate::original_java_authority::OriginalExecutableContext;
        let origin=match expression {
            Expr::Var(_,origin)|Expr::FieldAccess(_,_,origin)=>origin,
            _=>return None,
        };
        let site=origin.field_selection_site()?;
        let OriginalExecutableContext::InitializerBlock{owner,span,is_static:false,..}=site.executable_context() else{return None;};
        let original=&self.context.selection.id;
        if original.named_owner()!=Some(owner)
            ||site.original_source()!=original.original_source_arc().as_ref()
            ||span.start()!=original.original_byte_range().start
            ||span.end()!=original.original_byte_range().end{return None;}
        let mut count=0;
        crate::semantic_analysis::walk_block_exprs(self.init.body(),&mut|actual|
            if crate::original_java_authority::exact_expr_image(actual,expression){count+=1;});
        (count==1).then(||site.executable_context().clone())
    }
    /// Join an actual current literal to this validated original block. The
    /// saved site alone cannot authenticate a literal transplanted elsewhere.
    pub(crate) fn class_literal_context(
        &self, ty:&JavaType, origin:&crate::original_java_authority::ClassLiteralExprOrigin,
    )->Option<crate::original_java_authority::OriginalExecutableContext>{
        use crate::original_java_authority::OriginalExecutableContext;
        let site=origin.original_site()?;
        let OriginalExecutableContext::InitializerBlock{owner,span,is_static:false,..}=site.executable_context() else{return None;};
        let original=&self.context.selection.id;
        if original.named_owner()!=Some(owner)
            ||site.original_source()!=original.original_source_arc().as_ref()
            ||span.start()!=original.original_byte_range().start
            ||span.end()!=original.original_byte_range().end {return None;}
        let mut count=0;
        crate::semantic_analysis::walk_block_exprs(self.init.body(),&mut|expr|{
            if let Expr::ClassLiteral(actual_ty,actual_origin)=expr
                &&std::ptr::eq(actual_ty,ty)&&std::ptr::eq(actual_origin,origin){count+=1;}
        });
        (count==1).then(||site.executable_context().clone())
    }
    pub(crate) fn source(&self)->Arc<str>{self.context.selection.id.unit.clone()}
    pub(crate) fn install_aliases(&self,env:&mut crate::types::TypeEnv){for alias in &self.context.aliases{env.insert_static_type_alias(alias.token.clone(),alias.owner.clone());}}
    pub(crate) fn install_shape_aliases(&self,env:&mut crate::expr_shape::ShapeEnv){for alias in &self.context.aliases{env.insert_static_type_alias(alias.token.clone(),alias.owner.clone());}}
    pub(crate) fn selected_owner(&self,receiver:&Expr)->Option<String>{
        let mut result=None;
        paths::sites(self.init.body(),&mut|path,site|if let paths::Site::Expression(expr)=site{
            let child=match expr {Expr::Call{receiver:Some(value),..}|Expr::FieldAccess(value,_, _)=>Some(value.as_ref()),Expr::MethodReference{receiver:Some(value),..}=>Some(value.as_ref()),_=>None};
            if !child.is_some_and(|child|std::ptr::eq(child,receiver)){return;}
            if let Some(alias)=self.context.aliases.iter().find(|alias|alias.path==path){result=Some(alias.owner.clone());return;}
            if let Some(qualifier)=self.context.selection.qualifiers.iter().find(|qualifier|qualifier.path==path&&qualifier.type_qualifier){
                if let Some(graph)=&qualifier.selected{result=binding::qualifier_owner(graph,&self.context.source_names);}
            }
        });result
    }
}
pub(crate) fn current_scope<'a>(program:&'a Program,owner:&'a TypeDecl,init:&'a InstanceInitializerDecl)->Option<CurrentInitializerTypeScope<'a>>{
    if !valid_current(program,init){return None;}
    let context=init.original_initializer_context.as_deref()?;
    let owner_matches=match (&context.selection.id.owner,owner.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())) {
        (InitializerOwner::Named(original),Some(current))=>original==current,
        (InitializerOwner::Anonymous(original),_)=>owner.compiler_anonymous_origin.as_ref().is_some_and(|origin|origin.original()==original&&origin.current_type_matches(owner)),
        _=>false,
    };
    if !owner_matches||!owner.members.iter().any(|member|matches!(member,Member::InstanceInitializer(current)if std::ptr::eq(current,init))){return None;}
    aliases_match(context,init).then_some(CurrentInitializerTypeScope{context,init})
}

pub(crate) fn summary(program:Program)->Program{
    let mut pass=begin(&program);
    if let Some(universe)=&pass.universe {pass.valid&=pass.frames.iter().all(|frame|universe.frames.get(*frame).is_some_and(|frame|frame.role==OriginalTypeUnitRole::Summary));}
    let mut result=crate::declaration_only_program_implementation(program);
    // Summary bodies have an explicit non-executable disposition. They retain
    // original unit/role closure, but no initializer body TYPE lease or alias.
    tree::mutate(&mut result,&mut|init|init.original_initializer_context=None);
    pass.bindings.clear();finish(pass,&mut result);result
}
#[cfg(test)]
impl InitializerProgramContext {
    pub(crate) fn snapshot_is_flat(&self)->bool{
        let mut flat=self.program.initializer_type_context.is_none()&&self.bindings.iter().all(|context|context.program.is_none());
        tree::visit(&self.program,&mut|init|flat&=init.original_initializer_context.is_none());flat
    }
}

#[cfg(test)]
pub(super) fn assert_raw_anonymous_query_sites(program:&Program){
    let permit=ResolverInitializerPermit::for_current_program(program);
    assert!(permit.verified_program);let mut checked=0;
    crate::semantic_analysis::walk_program_exprs(program,&mut|expr|{
        let Expr::New{origin,body:Some(members),..}=expr else{return;};
        if !members.iter().any(|member|matches!(member,Member::InstanceInitializer(_))){return;}
        let Some(original)=origin.anonymous_class()else{return;};checked+=1;
        let site=ResolverInitializerExpressionSite::of(expr);
        let owner=permit.owner_for_anonymous(site,original).expect("actual current New has its captured owner association");
        let copied=expr.clone();
        assert!(permit.owner_for_anonymous(ResolverInitializerExpressionSite::of(&copied),original).is_none(),"copied original ID plus detached members cannot mint an owner association");
        let init=members.iter().find_map(|member|if let Member::InstanceInitializer(init)=member{Some(init)}else{None}).unwrap();
        assert!(permit.scope(&owner,init).is_some());
        assert!(permit.scope(&owner,&init.clone()).is_none(),"same body/ID on a copied initializer is not the captured actual member");
        let mut other_checked=false;
        crate::semantic_analysis::walk_program_exprs(program,&mut|other|{
            let Expr::New{origin,body:Some(members),..}=other else{return;};
            let Some(other_id)=origin.anonymous_class().filter(|id|*id!=original)else{return;};
            let Some(other_init)=members.iter().find_map(|member|if let Member::InstanceInitializer(init)=member{Some(init)}else{None})else{return;};
            other_checked=true;
            assert!(permit.owner_for_anonymous(site,other_id).is_none(),"the actual expression site cannot borrow another same-universe anonymous owner");
            assert!(permit.scope(&owner,other_init).is_none());
        });assert!(other_checked);
    });assert!(checked>=2);
}

#[cfg(test)]
mod field_selection_context_contracts {
    use super::*;

    fn first_init(program:&Program)->&InstanceInitializerDecl {
        program.types[0].members.iter().find_map(|member|
            if let Member::InstanceInitializer(init)=member{Some(init)}else{None}).unwrap()
    }

    #[test]
    fn original_field_sites_require_their_exact_current_instance_initializer() {
        const SOURCE:&str=r#"import java.nio.charset.*;
import static java.nio.charset.StandardCharsets.UTF_8;
class Host {
    Charset first;
    { first = UTF_8; first = StandardCharsets.UTF_8; first = UTF_8; }
    { first = StandardCharsets.UTF_8; }
    static { Charset ignored = StandardCharsets.UTF_8; }
    Charset method() { return StandardCharsets.UTF_8; }
}
class Other { { Charset foreign = StandardCharsets.UTF_8; } }
"#;
        let root=std::env::temp_dir().join(format!("initializer-field-context-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path=root.join("Host.java");std::fs::write(&path,SOURCE).unwrap();
        let path=path.canonicalize().unwrap();
        let mut parsed=crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],
            encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
        }).unwrap());
        let raw=first_init(&parsed.program);
        let range=raw.original_initializer.as_ref().unwrap().original_byte_range();
        let syntax=crate::parser::original_initializer_syntax(&parsed.original_syntax,(range.start,range.end)).unwrap();
        assert!(crate::original_java_authority::exact_block_image(&syntax.body,raw.body()),
            "genuine initializer extraction preserves attached native FIELD metadata");
        assert!(environment.join_initializer(&path,&parsed.original_syntax,raw).is_some());
        let mut raw_forged=raw.clone();
        raw_forged.body_mut().statements.swap(0,2);
        assert_eq!(&raw_forged,raw,"only native FIELD origins changed before binding");
        assert!(!crate::original_java_authority::exact_block_image(&syntax.body,raw_forged.body()));
        assert!(environment.join_initializer(&path,&parsed.original_syntax,&raw_forged).is_none(),
            "a forged FIELD image cannot seed the raw initializer selection");
        let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
        let units=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut[(&mut parsed.program,SOURCE)],Some(crate::original_string_type_binding::OriginalTypeContextBinding {
                context:&context,units:&units,
            }),
        ).unwrap();
        let owner=&parsed.program.types[0];
        let initializers=owner.members.iter().filter_map(|member|match member {
            Member::InstanceInitializer(init)=>Some(init),_=>None,
        }).collect::<Vec<_>>();
        assert_eq!(initializers.len(),2);
        let scope=current_scope(&parsed.program,owner,initializers[0]).unwrap();
        let mut own=Vec::new();
        crate::semantic_analysis::walk_block_exprs(initializers[0].body(),&mut|expr| {
            if matches!(expr,Expr::Var(name,_)|Expr::FieldAccess(_,name,_) if name=="UTF_8") {
                own.push(expr.clone());
            }
        });
        assert_eq!(own.len(),3,"repeated static-import Var and qualified FieldAccess sites must be exercised");
        assert!(own.iter().any(|expr|matches!(expr,Expr::Var(..))));
        assert!(own.iter().any(|expr|matches!(expr,Expr::FieldAccess(..))));
        assert_eq!(own[0],own[2],"native semantic equality ignores FIELD authority metadata");
        assert!(!crate::original_java_authority::exact_expr_image(&own[0],&own[2]),
            "equal values at different original sites remain distinct authority images");
        for expression in &own {
            let origin=expression.value_origin().unwrap();
            assert!(origin.field_selection_site().is_some());
            assert!(origin.original_site().is_none()&&origin.source_span().is_none(),
                "native FIELD selection must not enable JVM VALUE authority");
            assert!(scope.field_selection_context(expression).is_some());
            assert!(current_scope(&parsed.program,owner,initializers[1]).unwrap()
                .field_selection_context(expression).is_none(),"another block of the same owner cannot borrow a FIELD site");
        }
        let mut changed=own.iter().find(|expr|matches!(expr,Expr::FieldAccess(..))).unwrap().clone();
        let Expr::FieldAccess(_,name,_)=&mut changed else{unreachable!()};*name="US_ASCII".into();
        assert!(scope.field_selection_context(&changed).is_none(),"immutable origin is insufficient after expression mutation");
        let mut foreign=Vec::new();
        crate::semantic_analysis::walk_program_exprs(&parsed.program,&mut|expr| {
            if matches!(expr,Expr::Var(name,_)|Expr::FieldAccess(_,name,_) if name=="UTF_8")
                && !own.iter().any(|own|crate::original_java_authority::exact_expr_image(own,expr))
            {foreign.push(expr.clone());}
        });
        assert!(foreign.len()>=4,"second initializer, static block, method and other owner remain in the census");
        assert!(foreign.iter().all(|expr|scope.field_selection_context(expr).is_none()));
        assert!(scope.field_selection_context(&Expr::Literal(Literal::Null)).is_none());
        let mut swapped=parsed.program.clone();
        let Member::InstanceInitializer(init)=swapped.types[0].members.iter_mut()
            .find(|member|matches!(member,Member::InstanceInitializer(_))).unwrap() else{unreachable!()};
        init.body_mut().statements.swap(0,2);
        assert_eq!(swapped,parsed.program,"only independent native FIELD provenance changed");
        assert!(!crate::original_java_authority::exact_program_image(&swapped,&parsed.program));
        assert!(!valid_current(&swapped,first_init(&swapped)),
            "a semantically equal initializer cannot swap original FIELD origins");
        assert!(current_scope(&swapped,&swapped.types[0],first_init(&swapped)).is_none());
        let mut changed_binding=parsed.program.clone();
        let Member::InstanceInitializer(init)=changed_binding.types[0].members.iter_mut()
            .find(|member|matches!(member,Member::InstanceInitializer(_))).unwrap() else{unreachable!()};
        let mut context=(**init.original_initializer_context.as_ref().unwrap()).clone();
        context.bound_body.statements.swap(0,2);
        init.original_initializer_context=Some(Arc::new(context));
        assert_eq!(changed_binding,parsed.program,"the saved binding changed only native FIELD origins");
        assert!(!valid_current(&changed_binding,first_init(&changed_binding)),
            "binding stamps require strict FIELD images as well as current program bodies");
        let mut rebound=initializers[0].clone();
        let mut raw_context=(**rebound.original_initializer_context.as_ref().unwrap()).clone();
        raw_context.program=None;
        rebound.original_initializer_context=Some(Arc::new(raw_context));
        assert!(binding::has_exact_raw_binding(&rebound),"genuine bound raw body retains strict metadata");
        rebound.body_mut().statements.swap(0,2);
        assert!(!binding::has_exact_raw_binding(&rebound),
            "raw binding cannot replace independent FIELD sites under native semantic equality");
        let mut duplicated=parsed.program.clone();
        let Member::InstanceInitializer(init)=duplicated.types[0].members.iter_mut()
            .find(|member|matches!(member,Member::InstanceInitializer(_))).unwrap() else{unreachable!()};
        let repeated=init.body().statements[0].clone();
        init.body_mut().statements.push(repeated);
        assert!(!valid_current(&duplicated,first_init(&duplicated)),
            "duplicate original sites invalidate the current initializer lease instead of choosing one");
        environment.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
    }
}
