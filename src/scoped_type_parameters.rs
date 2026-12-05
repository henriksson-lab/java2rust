//! Give colliding source binders distinct identities before resolution.
//!
//! JavaType still spells both nominal types and variables as names. A scoped,
//! capture-avoiding alpha rename is sufficient to keep nominal storage facts
//! from being applied to an unrelated binder. One immutable catalog is shared
//! by the full symbol program and its separately resolved primary/support units.
use crate::java_ir::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub(crate) struct BinderCatalog {
    nominal: BTreeSet<String>,
    binders: BTreeMap<String, BTreeSet<String>>,
    rename_scopes:Option<std::sync::Arc<crate::original_binder_body_scopes::OriginalBinderBodyScopes>>,
    scope_error:Option<String>,
    original_sources:Vec<std::sync::Arc<str>>,
    observed_declarations:Vec<BinderDeclaration>,
    replay:std::sync::Arc<std::sync::OnceLock<Result<std::sync::Arc<OriginalBinderRecipe>,String>>>,
}

impl BinderCatalog {
    /// Borrows a mutable AST solely to reuse the declaration walker. Collection
    /// does not mutate it or clone another whole source program.
    pub(crate) fn collect(program: &mut Program) -> Self {
        let mut catalog = Self::default();
        walk_program(program, &mut Collector(&mut catalog));
        catalog.observe(program);
        catalog.capture_scopes(&[program]);
        catalog
    }

    pub(crate) fn collect_many(programs: &mut [&mut Program]) -> Self {
        let mut catalog = Self::default();
        for program in programs.iter_mut() {
            walk_program(program, &mut Collector(&mut catalog));
            catalog.observe(program);
        }
        catalog.capture_scopes(&programs.iter().map(|p|&**p).collect::<Vec<_>>());
        catalog
    }

    fn capture_scopes(&mut self,programs:&[&Program]){
        if !self.binders.iter().any(|(name,owners)|self.nominal.contains(name)||owners.len()>1||crate::platform_type_parameter_requires_distinct_identity(name)){return;}
        match original_scopes_for_programs(programs){Ok(scopes)=>self.rename_scopes=Some(scopes),Err(reason)=>self.scope_error=Some(reason)}
    }
    pub(crate) fn normalize(&self, program: &mut Program)->Vec<String> {
        crate::original_java_authority::normalize_initializer_binders(self,program)
    }
    fn observe(&mut self,program:&mut Program){
        for ty in &program.types{if let Some(id)=ty.original_declaration.as_ref().filter(|id|id.matches_type_declaration(ty)){
            let source=id.original_source_arc();if !self.original_sources.contains(&source){self.original_sources.push(source);}
        }}
        self.observed_declarations.extend(binder_declarations(program));
    }
    fn original_recipe(&self)->Result<std::sync::Arc<OriginalBinderRecipe>,String>{
        self.replay.get_or_init(||self.replay_original_census()).clone()
    }
    fn replay_original_census(&self)->Result<std::sync::Arc<OriginalBinderRecipe>,String>{
        if self.original_sources.is_empty(){return Err("original binder replay lacks an owned original-unit census".into());}
        let mut parsed=self.original_sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        if parsed.iter().any(|p|p.diagnostics.has_errors()){return Err("invalid original binder replay syntax".into());}
        let mut nominal=BTreeSet::new();let mut binders=BTreeMap::new();
        let mut raw_catalog=BinderCatalog::default();let mut raw_rows=Vec::new();
        for p in &mut parsed{walk_program(&mut p.program,&mut Collector(&mut raw_catalog));raw_rows.extend(binder_declarations(&mut p.program));}
        nominal.append(&mut raw_catalog.nominal);binders.append(&mut raw_catalog.binders);
        let scopes=std::sync::Arc::new(crate::original_binder_body_scopes::OriginalBinderBodyScopes::capture(&parsed.iter().map(|p|&p.program).collect::<Vec<_>>())?);
        let mut used=BTreeSet::new();scopes.reserve_identifiers(&mut used);
        let mut expected_rows=Vec::new();
        for p in &mut parsed{
            let pending=prepare_alpha(&mut p.program,std::sync::Arc::clone(&scopes),&mut used);
            if !pending.is_empty(){return Err(format!("original binder replay is unproved: {}",pending.join("; ")));}
            expected_rows.extend(binder_declarations(&mut p.program));
        }
        if raw_rows.len()!=expected_rows.len(){return Err("original binder replay changed declaration inventory".into());}
        let rows=raw_rows.into_iter().zip(expected_rows).map(|(raw,expected)|{
            if raw.key!=expected.key||raw.owner!=expected.owner||raw.names.len()!=expected.names.len(){return Err("original binder replay changed declaration identity/arity".into());}
            Ok(BinderRecipeRow{declaration:raw,expected:expected.names})
        }).collect::<Result<Vec<_>,String>>()?;
        let mut minted=BTreeSet::new();
        for row in &rows{for(raw,name)in row.declaration.names.iter().zip(&row.expected){if raw!=name&&!minted.insert(name.clone()){return Err("original binder replay minted an ambiguous spelling".into());}}}
        let recipe=OriginalBinderRecipe{scopes,nominal,binders,rows};
        recipe.validate_declarations(&self.observed_declarations)?;
        for name in &minted{if self.nominal.contains(name){return Err("current nominal declaration captures a replayed binder spelling".into());}}
        Ok(std::sync::Arc::new(recipe))
    }
    pub(crate) fn normalize_implementation(&self,program:&mut Program)->Vec<String>{
        if !needs_rename(program,&self.nominal){return Vec::new();}
        let recipe=match self.original_recipe(){Ok(recipe)=>recipe,Err(reason)=>return vec![reason]};
        if let Err(reason)=recipe.validate_declarations(&binder_declarations(program)){return vec![reason];}
        let mut used=self.nominal.clone();used.extend(self.binders.keys().cloned());recipe.scopes.reserve_identifiers(&mut used);
        for row in &recipe.rows{used.extend(row.expected.iter().cloned());}
        let replay_catalog=BinderCatalog{nominal:recipe.nominal.clone(),binders:recipe.binders.clone(),rename_scopes:Some(std::sync::Arc::clone(&recipe.scopes)),..BinderCatalog::default()};
        replay_catalog.normalize_with_names(program,&mut used,Some(recipe))
    }
    fn normalize_with_names(&self,program:&mut Program,used:&mut BTreeSet<String>,recipe:Option<std::sync::Arc<OriginalBinderRecipe>>)->Vec<String>{
        if !needs_rename(program,&self.nominal){return Vec::new();}
        let mut normalizer=Normalizer{catalog:self,used,enclosing:Vec::new(),fresh:BTreeSet::new(),pending:Vec::new(),recipe};
        walk_program(program,&mut normalizer);normalizer.pending
    }

    fn fresh(&self, scope: &str, index: usize, old: &str) -> String {
        let identity = format!("{scope}/parameter:{index}");
        // An injective spelling avoids depending on hash collision luck for
        // semantic identity. This only affects binders that actually collide.
        use std::fmt::Write;
        let mut encoded = String::new();
        for byte in identity.bytes().chain([0]).chain(old.bytes()) {
            write!(&mut encoded, "{byte:02x}").unwrap();
        }
        for attempt in 0_u64.. {
            let name = format!("__JavaTypeParam_{encoded}_{attempt}");
            // A second catalog can see an already-normalized copy of this
            // very binder. Reusing its identity is safe; another lexical
            // binder or any nominal declaration must never be captured.
            let captured = self
                .binders
                .get(&name)
                .is_some_and(|owners| owners.iter().any(|owner| owner != &identity));
            if !self.nominal.contains(&name) && !captured {
                return name;
            }
        }
        unreachable!()
    }
}

/// NAME-only accepted parameter surfaces; caller authenticates original own
/// arity, actual enclosing declaration identity and whether it can be captured.
pub(crate) fn declared_or_captured_parameter_surface(own:usize,names:&[String],bounds:&[Option<JavaType>],parent:Option<&[String]>,captures:bool)->bool{
    if names.len()<own||bounds.len()!=names.len(){return false;}
    let prefix=&names[..own];if prefix.iter().collect::<BTreeSet<_>>().len()!=prefix.len(){return false;}
    if names.len()==own{return true;}
    let Some(parent)=parent.filter(|_|captures)else{return false};
    let mut expected=prefix.to_vec();for name in parent{if !expected.contains(name){expected.push(name.clone());}}
    names==expected&&bounds[own..].iter().all(Option::is_none)
}

#[derive(Clone,Debug,PartialEq,Eq)]
struct BinderDeclarationKey {original:crate::original_java_authority::OriginalDeclarationId,kind:u8}
#[derive(Clone,Debug)]
struct BinderDeclaration {
    key:Option<BinderDeclarationKey>,
    owner:Option<crate::original_java_authority::OriginalDeclarationId>,
    names:Vec<String>,
    bounds:Vec<Option<JavaType>>,
    modifiers:Vec<Modifier>,
    class_kind:Option<TypeKind>,
    captures_parent:bool,
}
#[derive(Clone,Debug)]
struct BinderRecipeRow {declaration:BinderDeclaration,expected:Vec<String>}
#[derive(Debug)]
struct OriginalBinderRecipe {
    scopes:std::sync::Arc<crate::original_binder_body_scopes::OriginalBinderBodyScopes>,
    nominal:BTreeSet<String>,binders:BTreeMap<String,BTreeSet<String>>,
    rows:Vec<BinderRecipeRow>,
}
impl OriginalBinderRecipe {
    fn validate_declarations(&self,current_rows:&[BinderDeclaration])->Result<(),String>{
        let mut seen=Vec::new();
        for current in current_rows {
            let Some(key)=current.key.as_ref()else{
                if !current.names.is_empty(){return Err("binder replay declaration lacks original identity".into());}continue;
            };
            if seen.contains(key){return Err("binder replay repeats original declaration ownership".into());}seen.push(key.clone());
            let matches=self.rows.iter().filter(|r|r.declaration.key.as_ref()==Some(key)).collect::<Vec<_>>();
            if matches.len()!=1{return Err("binder replay owner is foreign or ambiguous".into());}
            let row=matches[0];
            if current.owner!=row.declaration.owner||current.class_kind!=row.declaration.class_kind||current.modifiers!=row.declaration.modifiers||current.captures_parent!=row.declaration.captures_parent{return Err("binder replay declaration was reparented or changed kind/modifiers".into());}
            let own=row.declaration.names.len();
            let parent=current.owner.as_ref().and_then(|id|current_rows.iter().find(|p|p.key.as_ref().is_some_and(|k|&k.original==id)));
            if !declared_or_captured_parameter_surface(own,&current.names,&current.bounds,parent.map(|p|p.names.as_slice()),key.kind==0&&row.declaration.captures_parent){return Err("binder replay declared/captured parameter surface is unproved".into());}
            for(index,name)in current.names.iter().take(own).enumerate(){if name!=&row.declaration.names[index]&&name!=&row.expected[index]{return Err("binder spelling is neither original nor authenticated replay".into());}}
        }
        Ok(())
    }
    fn expected(&self,key:&BinderDeclarationKey,index:usize,raw:&str)->Result<String,String>{
        let mut rows=self.rows.iter().filter(|row|row.declaration.key.as_ref()==Some(key));
        let row=rows.next().ok_or("raw binder replay declaration is outside original census")?;
        if rows.next().is_some()||row.declaration.names.get(index).map(String::as_str)!=Some(raw){return Err("raw binder replay declaration/index/name mismatch".into());}
        row.expected.get(index).cloned().ok_or_else(||"raw binder replay ordinal is not declared".into())
    }
}
struct BinderDeclarations {rows:Vec<BinderDeclaration>,owners:Vec<Option<crate::original_java_authority::OriginalDeclarationId>>,classes:Vec<Option<TypeKind>>}
impl BinderDeclarations {
    fn push(&mut self,id:Option<crate::original_java_authority::OriginalDeclarationId>,kind:u8,names:&[String],bounds:&[Option<JavaType>],modifiers:&[Modifier],class_kind:Option<TypeKind>,captures_parent:bool){
        self.rows.push(BinderDeclaration{key:id.clone().map(|original|BinderDeclarationKey{original,kind}),owner:self.owners.iter().rev().find_map(Clone::clone),names:names.to_vec(),bounds:bounds.to_vec(),modifiers:modifiers.to_vec(),class_kind,captures_parent});
        self.owners.push(id);self.classes.push(class_kind);
    }
}
fn class_key(ty:&TypeDecl)->Option<BinderDeclarationKey>{ty.original_declaration.as_ref().filter(|id|id.matches_type_declaration(ty)).cloned().map(|original|BinderDeclarationKey{original,kind:0})}
fn method_key(method:&MethodDecl)->Option<BinderDeclarationKey>{method.original_type_context.as_ref()?.named_declaration_at(method.span,"method_declaration").cloned().map(|original|BinderDeclarationKey{original,kind:1})}
fn constructor_key(ctor:&ConstructorDecl)->Option<BinderDeclarationKey>{ctor.original_type_context.as_ref()?.named_declaration_at(ctor.span,"constructor_declaration").cloned().map(|original|BinderDeclarationKey{original,kind:2})}
impl Declarations for BinderDeclarations {
    fn declaration(&mut self,t:&mut TypeDecl,_:&str,_:&crate::types::TypeEnv){let captures=self.classes.last().copied().flatten().is_some_and(|kind|t.has_enclosing_instance_in(kind));self.push(class_key(t).map(|k|k.original),0,&t.type_params,&t.type_param_bounds,&t.modifiers,Some(t.kind),captures);}
    fn method(&mut self,m:&mut MethodDecl,_:&str,_:&crate::types::TypeEnv){self.push(method_key(m).map(|k|k.original),1,&m.type_params,&m.type_param_bounds,&m.modifiers,None,false);}
    fn constructor(&mut self,c:&mut ConstructorDecl,_:&str,_:&crate::types::TypeEnv){self.push(constructor_key(c).map(|k|k.original),2,&c.type_params,&c.type_param_bounds,&c.modifiers,None,false);}
    fn leave_declaration(&mut self){self.owners.pop();self.classes.pop();}
    fn leave_method(&mut self){self.owners.pop();self.classes.pop();}
    fn leave_constructor(&mut self){self.owners.pop();self.classes.pop();}
}
fn binder_declarations(program:&mut Program)->Vec<BinderDeclaration>{let mut visitor=BinderDeclarations{rows:Vec::new(),owners:Vec::new(),classes:Vec::new()};walk_program(program,&mut visitor);visitor.rows}
struct RenameDemand<'a>{nominal:&'a BTreeSet<String>,enclosing:Vec<Vec<String>>,needed:bool}
impl RenameDemand<'_>{fn callable(&mut self,names:&[String]){self.needed|=names.iter().any(|n|self.nominal.contains(n)||crate::platform_type_parameter_requires_distinct_identity(n)||self.enclosing.iter().any(|outer|outer.contains(n)));self.enclosing.push(names.to_vec());}}
impl Declarations for RenameDemand<'_>{
    fn declaration(&mut self,t:&mut TypeDecl,_:&str,_:&crate::types::TypeEnv){self.needed|=t.type_params.iter().any(|n|self.nominal.contains(n)||crate::platform_type_parameter_requires_distinct_identity(n));self.enclosing.push(t.type_params.clone());}
    fn method(&mut self,m:&mut MethodDecl,_:&str,_:&crate::types::TypeEnv){self.callable(&m.type_params);}
    fn constructor(&mut self,c:&mut ConstructorDecl,_:&str,_:&crate::types::TypeEnv){self.callable(&c.type_params);}
    fn leave_declaration(&mut self){self.enclosing.pop();}
    fn leave_method(&mut self){self.enclosing.pop();}
    fn leave_constructor(&mut self){self.enclosing.pop();}
}
fn needs_rename(program:&mut Program,nominal:&BTreeSet<String>)->bool{let mut visitor=RenameDemand{nominal,enclosing:Vec::new(),needed:false};walk_program(program,&mut visitor);visitor.needed}

trait Declarations {
    fn declaration(&mut self, ty: &mut TypeDecl, scope: &str, values: &crate::types::TypeEnv);
    fn method(&mut self, method: &mut MethodDecl, scope: &str, values: &crate::types::TypeEnv);
    fn constructor(
        &mut self,
        constructor: &mut ConstructorDecl,
        scope: &str,
        values: &crate::types::TypeEnv,
    );
    fn expression(&mut self, _expr: &mut Expr) {}
    fn leave_declaration(&mut self){}
    fn leave_method(&mut self){}
    fn leave_constructor(&mut self){}
}

struct Collector<'a>(&'a mut BinderCatalog);
impl Collector<'_> {
    fn parameters(&mut self, parameters: &[String], scope: &str) {
        for (index, name) in parameters.iter().enumerate() {
            self.0
                .binders
                .entry(name.clone())
                .or_default()
                .insert(format!("{scope}/parameter:{index}"));
        }
    }
}
impl Declarations for Collector<'_> {
    fn declaration(&mut self, ty: &mut TypeDecl, scope: &str, _values: &crate::types::TypeEnv) {
        self.0.nominal.insert(ty.name.clone());
        self.0
            .nominal
            .insert(ty.name.rsplit('.').next().unwrap_or(&ty.name).into());
        if let Some(names) = &ty.source_names {
            self.0.nominal.insert(names.canonical.clone());
            // A binary source alias is just as capable of colliding with a
            // legal Java binder (for example <Outer$Inner>) as its canonical
            // spelling. Keep that binder distinct before source alias use.
            self.0.nominal.insert(names.binary.clone());
            self.0.nominal.insert(
                names
                    .canonical
                    .rsplit('.')
                    .next()
                    .unwrap_or(&names.canonical)
                    .into(),
            );
        }
        self.parameters(&ty.type_params, scope);
    }
    fn method(&mut self, method: &mut MethodDecl, scope: &str, _values: &crate::types::TypeEnv) {
        self.parameters(&method.type_params, scope);
    }
    fn constructor(
        &mut self,
        constructor: &mut ConstructorDecl,
        scope: &str,
        _values: &crate::types::TypeEnv,
    ) {
        self.parameters(&constructor.type_params, scope);
    }
}

struct Normalizer<'a>{catalog:&'a BinderCatalog,used:&'a mut BTreeSet<String>,enclosing:Vec<Vec<String>>,fresh:BTreeSet<String>,pending:Vec<String>,recipe:Option<std::sync::Arc<OriginalBinderRecipe>>}
impl Normalizer<'_>{
    fn enclosing(&self,name:&str)->bool{self.enclosing.iter().any(|names|names.iter().any(|n|n==name))}
    fn scope_error(&self)->String{self.catalog.scope_error.clone().unwrap_or_else(||"complete original binder body census unavailable".into())}
    fn name(&mut self,scope:&str,index:usize,old:&str,kind:&str,legacy:bool,key:Option<BinderDeclarationKey>)->Result<String,String>{
        if let Some(recipe)=&self.recipe {
            let key=key.ok_or("rename replay lacks original declaration identity")?;
            let name=recipe.expected(&key,index,old)?;self.used.insert(name.clone());self.fresh.insert(name.clone());return Ok(name);
        }
        let mut name=if legacy{crate::unique_callable_type_param_name(old,kind,self.used)}else{self.catalog.fresh(scope,index,old)};
        if self.used.contains(&name){let base=name;name=(2..).map(|n|format!("{base}_{n}")).find(|n|!self.used.contains(n)).unwrap();}
        self.used.insert(name.clone());self.fresh.insert(name.clone());Ok(name)
    }
}
impl Declarations for Normalizer<'_>{
    fn declaration(&mut self,ty:&mut TypeDecl,scope:&str,values:&crate::types::TypeEnv){
        let raw=ty.type_params.clone();
        for index in 0..ty.type_params.len(){let old=ty.type_params[index].clone();
            let platform=crate::platform_type_parameter_requires_distinct_identity(&old);
            if self.catalog.nominal.contains(&old)||platform{
                let rename=self.catalog.rename_scopes.as_ref().ok_or_else(||self.scope_error()).and_then(|s|s.class_rename(ty,index));
                let fresh=match self.name(scope,index,&old,"Type",platform,class_key(ty)){Ok(name)=>name,Err(reason)=>{self.pending.push(reason);continue;}};
                self.pending.extend(crate::java_type_substitution::rename_class_parameter_in_original_scope(ty,index,fresh,values,rename));
            }
        }self.enclosing.push(raw);
    }
    fn method(&mut self,method:&mut MethodDecl,scope:&str,values:&crate::types::TypeEnv){
        let raw=method.type_params.clone();
        for index in 0..method.type_params.len(){let old=method.type_params[index].clone();let legacy=self.enclosing(&old)||crate::platform_type_parameter_requires_distinct_identity(&old);
            if self.catalog.nominal.contains(&old)||legacy{
                let rename=self.catalog.rename_scopes.as_ref().ok_or_else(||self.scope_error()).and_then(|s|s.method_rename(method,index));
                let fresh=match self.name(scope,index,&old,"Method",legacy,method_key(method)){Ok(name)=>name,Err(reason)=>{self.pending.push(reason);continue;}};
                self.pending.extend(crate::java_type_substitution::rename_method_parameter_in_original_scope(method,index,fresh,values,rename));
            }
        }self.enclosing.push(raw);
    }
    fn constructor(&mut self,constructor:&mut ConstructorDecl,scope:&str,values:&crate::types::TypeEnv){
        let raw=constructor.type_params.clone();
        for index in 0..constructor.type_params.len(){let old=constructor.type_params[index].clone();let legacy=self.enclosing(&old)||crate::platform_type_parameter_requires_distinct_identity(&old);
            if self.catalog.nominal.contains(&old)||legacy{
                let rename=self.catalog.rename_scopes.as_ref().ok_or_else(||self.scope_error()).and_then(|s|s.constructor_rename(constructor,index));
                let fresh=match self.name(scope,index,&old,"Constructor",legacy,constructor_key(constructor)){Ok(name)=>name,Err(reason)=>{self.pending.push(reason);continue;}};
                self.pending.extend(crate::java_type_substitution::rename_constructor_parameter_in_original_scope(constructor,index,fresh,values,rename));
            }
        }self.enclosing.push(raw);
    }
    fn leave_declaration(&mut self){self.enclosing.pop();}
    fn leave_method(&mut self){self.enclosing.pop();}
    fn leave_constructor(&mut self){self.enclosing.pop();}
    fn expression(&mut self,expr:&mut Expr){
        if matches!(expr,Expr::MethodReference{target,..}if self.fresh.contains(target)){
            *expr=Expr::Unsupported{reason:"method reference through a renamed type parameter requires a selected callable/backend proof".into(),span:crate::diagnostics::Span::default()};
        }
    }
}

/// Original immutable units are recovered only when a real alpha trigger is
/// present. The index never uses current rewritten imports as NAME authority.
pub(crate) fn original_scopes_for_programs(programs:&[&Program])->Result<std::sync::Arc<crate::original_binder_body_scopes::OriginalBinderBodyScopes>,String>{
    if let Some(metadata)=crate::original_binder_body_scopes::OriginalBinderBodyScopes::metadata_without_rename_if_proven(programs){return Ok(std::sync::Arc::new(metadata));}
    let mut sources=Vec::<std::sync::Arc<str>>::new();
    fn collect(t:&TypeDecl,out:&mut Vec<std::sync::Arc<str>>){if let Some(id)=t.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()){
        let source=id.original_source_arc();if !out.contains(&source){out.push(source);}
    }for m in &t.members{if let Member::Type(c)=m{collect(c,out);}}}
    for p in programs{for t in &p.types{collect(t,&mut sources);}}
    let parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
    if parsed.iter().any(|p|p.diagnostics.has_errors()){return Err("invalid original binder body source".into());}
    let units=parsed.iter().map(|p|&p.program).collect::<Vec<_>>();
    crate::original_binder_body_scopes::OriginalBinderBodyScopes::capture(&units).map(std::sync::Arc::new)
}

pub(crate) fn prepare_alpha(program:&mut Program,scopes:std::sync::Arc<crate::original_binder_body_scopes::OriginalBinderBodyScopes>,used:&mut BTreeSet<String>)->Vec<String>{
    let mut catalog=BinderCatalog::default();walk_program(program,&mut Collector(&mut catalog));catalog.nominal.extend(scopes.nominal_identifiers().iter().cloned());catalog.rename_scopes=Some(scopes);catalog.normalize_with_names(program,used,None)
}

fn walk_program(program: &mut Program, visitor: &mut impl Declarations) {
    let values = &crate::types::TypeEnv::new();
    let package = program.package.as_deref().unwrap_or("");
    for ty in &mut program.types {
        walk_type(ty, package, visitor, values);
    }
}
fn walk_type(
    ty: &mut TypeDecl,
    parent: &str,
    visitor: &mut impl Declarations,
    values: &crate::types::TypeEnv,
) {
    let scope = ty
        .source_names
        .as_ref()
        .map(|names| names.canonical.clone())
        .unwrap_or_else(|| {
            if parent.is_empty() || ty.name.contains('.') {
                ty.name.clone()
            } else {
                format!("{parent}.{}", ty.name)
            }
        });
    let declaration_values =
        crate::java_type_substitution::value_scope_for_members(&ty.members, values);
    let values = &declaration_values;
    visitor.declaration(ty, &scope, values);
    walk_members(&mut ty.members, &scope, visitor, values);
    for (index, init) in ty.static_init_blocks.iter_mut().enumerate() {
        walk_block(
            &mut init.block,
            &format!("{scope}/initializer:{index}"),
            visitor,
            values,
        );
    }
    visitor.leave_declaration();
}
fn walk_members(
    members: &mut [Member],
    parent: &str,
    visitor: &mut impl Declarations,
    values: &crate::types::TypeEnv,
) {
    for member in members {
        match member {
            Member::Type(ty) => walk_type(ty, parent, visitor, values),
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let scope = format!("{parent}/method:{}", method.name);
                visitor.method(method, &scope, values);
                let mut callable_values = values.clone();
                for param in &method.params {
                    crate::java_type_substitution::insert_value_binding(
                        &mut callable_values,
                        &param.name,
                        &param.source_name,
                        &param.ty,
                    );
                }
                if let Some(body) = &mut method.body {
                    walk_block(body, &scope, visitor, &callable_values);
                }
                visitor.leave_method();
            }
            Member::Constructor(constructor) => {
                let scope = format!("{parent}/constructor:{}", constructor.params.len());
                visitor.constructor(constructor, &scope, values);
                let mut callable_values = values.clone();
                for param in &constructor.params {
                    crate::java_type_substitution::insert_value_binding(
                        &mut callable_values,
                        &param.name,
                        &param.source_name,
                        &param.ty,
                    );
                }
                if let Some(body) = &mut constructor.body {
                    walk_block(body, &scope, visitor, &callable_values);
                }
                visitor.leave_constructor();
            }
            Member::Field(field) => {
                if let Some(value) = &mut field.initializer {
                    walk_expr(
                        value,
                        &format!("{parent}/field:{}", field.name),
                        visitor,
                        values,
                    );
                }
            }
            Member::Unsupported { .. } => {}
        }
    }
}
fn walk_block(
    block: &mut Block,
    scope: &str,
    visitor: &mut impl Declarations,
    values: &crate::types::TypeEnv,
) {
    let mut block_values = values.clone();
    for (index, stmt) in block.statements.iter_mut().enumerate() {
        if let Stmt::VarDecl {
            name,
            source_name,
            ty,
            ..
        } = stmt
        {
            crate::java_type_substitution::insert_value_binding(
                &mut block_values,
                name,
                source_name,
                ty,
            );
        }
        walk_stmt(
            stmt,
            &format!("{scope}/statement:{index}"),
            visitor,
            &block_values,
        );
    }
}
fn walk_stmt(
    stmt: &mut Stmt,
    scope: &str,
    visitor: &mut impl Declarations,
    values: &crate::types::TypeEnv,
) {
    match stmt {
        Stmt::LocalType(ty) => walk_type(ty, scope, visitor, values),
        Stmt::VarDecl { initializer, .. } => {
            if let Some(expr) = initializer {
                walk_expr(expr, scope, visitor, values);
            }
        }
        Stmt::Assign { target, value } => {
            walk_expr(target, scope, visitor, values);
            walk_expr(value, scope, visitor, values);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            walk_expr(expr, scope, visitor, values)
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            walk_expr(condition, scope, visitor, values);
            walk_block(then_block, &format!("{scope}/then"), visitor, values);
            if let Some(body) = else_block {
                walk_block(body, &format!("{scope}/else"), visitor, values);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            walk_expr(condition, scope, visitor, values);
            walk_block(body, scope, visitor, values);
        }
        Stmt::EnhancedFor {
            var_type,
            var_name,
            source_var_name,
            iterable,
            body,
            ..
        } => {
            walk_expr(iterable, scope, visitor, values);
            let mut loop_values = values.clone();
            crate::java_type_substitution::insert_value_binding(
                &mut loop_values,
                var_name,
                source_var_name,
                var_type,
            );
            walk_block(body, scope, visitor, &loop_values);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            let mut loop_values = values.clone();
            for stmt in init {
                if let Stmt::VarDecl {
                    name,
                    source_name,
                    ty,
                    ..
                } = stmt
                {
                    crate::java_type_substitution::insert_value_binding(
                        &mut loop_values,
                        name,
                        source_name,
                        ty,
                    );
                }
                walk_stmt(stmt, scope, visitor, &loop_values);
            }
            if let Some(expr) = condition {
                walk_expr(expr, scope, visitor, &loop_values);
            }
            for expr in update {
                walk_expr(expr, scope, visitor, &loop_values);
            }
            walk_block(body, scope, visitor, &loop_values);
        }
        Stmt::Switch { selector, cases } => {
            walk_expr(selector, scope, visitor, values);
            let mut case_values = values.clone();
            for (index, case) in cases.iter_mut().enumerate() {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        walk_expr(expr, scope, visitor, values);
                    }
                }
                for stmt in &mut case.statements {
                    if let Stmt::VarDecl {
                        name,
                        source_name,
                        ty,
                        ..
                    } = stmt
                    {
                        crate::java_type_substitution::insert_value_binding(
                            &mut case_values,
                            name,
                            source_name,
                            ty,
                        );
                    }
                    walk_stmt(
                        stmt,
                        &format!("{scope}/case:{index}"),
                        visitor,
                        &case_values,
                    );
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let mut resource_values = values.clone();
            for stmt in resources {
                if let Stmt::VarDecl {
                    name,
                    source_name,
                    ty,
                    ..
                } = stmt
                {
                    crate::java_type_substitution::insert_value_binding(
                        &mut resource_values,
                        name,
                        source_name,
                        ty,
                    );
                }
                walk_stmt(stmt, scope, visitor, &resource_values);
            }
            walk_block(body, scope, visitor, &resource_values);
            for (index, catch) in catches.iter_mut().enumerate() {
                let mut catch_values = values.clone();
                let ty = catch
                    .types
                    .first()
                    .cloned()
                    .unwrap_or_else(|| JavaType::Unknown(catch.name.clone()));
                crate::java_type_substitution::insert_value_binding(
                    &mut catch_values,
                    &catch.name,
                    &catch.source_name,
                    &ty,
                );
                walk_block(
                    &mut catch.body,
                    &format!("{scope}/catch:{index}"),
                    visitor,
                    &catch_values,
                );
            }
            if let Some(body) = finally_block {
                walk_block(body, &format!("{scope}/finally"), visitor, values);
            }
        }
        Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
            walk_block(body, scope, visitor, values)
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for expr in args {
                walk_expr(expr, scope, visitor, values);
            }
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}
fn walk_expr(
    expr: &mut Expr,
    scope: &str,
    visitor: &mut impl Declarations,
    values: &crate::types::TypeEnv,
) {
    visitor.expression(expr);
    match expr {
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            if let Some(expr) = qualifier {
                walk_expr(expr, scope, visitor, values);
            }
            for (index, expr) in args.iter_mut().enumerate() {
                walk_expr(expr, &format!("{scope}/argument:{index}"), visitor, values);
            }
            if let Some(members) = body {
                let anonymous_values =
                    crate::java_type_substitution::value_scope_for_members(members, values);
                walk_members(
                    members,
                    &format!("{scope}/anonymous"),
                    visitor,
                    &anonymous_values,
                );
            }
        }
        Expr::FieldAccess(expr, _, _)
        | Expr::Unary { expr, .. }
        | Expr::Cast { expr, .. }
        | Expr::InstanceOf { expr, .. } => walk_expr(expr, scope, visitor, values),
        Expr::MethodReference { receiver, .. } => {
            if let Some(expr) = receiver {
                walk_expr(expr, scope, visitor, values);
            }
        }
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            walk_expr(left, &format!("{scope}/left"), visitor, values);
            walk_expr(right, &format!("{scope}/right"), visitor, values);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                walk_expr(expr, scope, visitor, values);
            }
            if let Some(elements) = initializer {
                for expr in elements {
                    walk_expr(expr, scope, visitor, values);
                }
            }
        }
        Expr::ArrayInitializer(elements) => {
            for expr in elements {
                walk_expr(expr, scope, visitor, values);
            }
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            walk_expr(condition, scope, visitor, values);
            walk_expr(then_expr, &format!("{scope}/then"), visitor, values);
            walk_expr(else_expr, &format!("{scope}/else"), visitor, values);
        }
        Expr::Switch { selector, cases } => {
            walk_expr(selector, scope, visitor, values);
            for (index, case) in cases.iter_mut().enumerate() {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        walk_expr(expr, scope, visitor, values);
                    }
                }
                walk_expr(
                    &mut case.value,
                    &format!("{scope}/case:{index}"),
                    visitor,
                    values,
                );
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(expr) = receiver {
                walk_expr(expr, scope, visitor, values);
            }
            for (index, expr) in args.iter_mut().enumerate() {
                walk_expr(expr, &format!("{scope}/argument:{index}"), visitor, values);
            }
        }
        Expr::Lambda { params, body , ..} => {
            let mut lambda_values = values.clone();
            for param in params {
                let ty = param
                    .ty
                    .clone()
                    .unwrap_or_else(|| JavaType::Unknown(param.name.clone()));
                crate::java_type_substitution::insert_value_binding(
                    &mut lambda_values,
                    &param.name,
                    &param.source_name,
                    &ty,
                );
            }
            match body {
                LambdaBody::Expr(expr) => walk_expr(expr, scope, visitor, &lambda_values),
                LambdaBody::Block(body) => walk_block(body, scope, visitor, &lambda_values),
            }
        }
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn named(ty: &JavaType) -> &str {
        match ty {
            JavaType::Named { name, .. } | JavaType::Unknown(name) => name,
            _ => panic!("expected named type: {ty:?}"),
        }
    }
    fn original_alpha(source:&str)->Program {
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let scopes=original_scopes_for_programs(&[&parsed.program]).unwrap();let mut names=BTreeSet::new();scopes.reserve_identifiers(&mut names);
        assert!(prepare_alpha(&mut parsed.program,scopes,&mut names).is_empty());parsed.program
    }
    #[test]
    fn native_bytebuffer_binders_keep_original_scoped_identity() {
        use crate::instantiated_native_ancestry::{OriginalTypeNameBinding as Binding,
            OriginalTypeNameRole as Role,OriginalTypeNameScopes};
        let source=r#"class BoundProbe<ByteBuffer extends java.nio.ByteBuffer> {
 static int read(java.nio.ByteBuffer value){return value.remaining();}
 int pass(ByteBuffer value){return read(value);}
}
class CastProbe<ByteBuffer> {
 ByteBuffer toBinder(java.nio.ByteBuffer value){return (ByteBuffer)(Object)value;}
 java.nio.ByteBuffer toNative(ByteBuffer value){return (java.nio.ByteBuffer)(Object)value;}
}
class Scoped<ByteBuffer> {
 ByteBuffer field;
 <ByteBuffer> ByteBuffer method(ByteBuffer value){return value;}
 <ByteBuffer> Scoped(ByteBuffer value){}
}"#;
        let raw=crate::parser::parse_java_source(source).program;
        let scoped=&raw.types[2];
        let method=scoped.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        let ctor=scoped.members.iter().find_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).unwrap();
        let names=OriginalTypeNameScopes::from_original_units(&[&raw]).unwrap();
        let class_id=names.bind_name("Scoped",None,None,"ByteBuffer",Role::Header).unwrap();
        let method_id=names.bind_name("Scoped",Some(method),None,"ByteBuffer",Role::Header).unwrap();
        let ctor_id=names.bind_name("Scoped",None,Some(ctor),"ByteBuffer",Role::Header).unwrap();
        assert!(matches!(&class_id,Binding::Binder(id) if id.java_name()=="ByteBuffer"));
        assert!(matches!(&method_id,Binding::Binder(id) if id.java_name()=="ByteBuffer"));
        assert!(matches!(&ctor_id,Binding::Binder(id) if id.java_name()=="ByteBuffer"));
        assert_ne!(class_id,method_id);assert_ne!(class_id,ctor_id);assert_ne!(method_id,ctor_id);
        let scopes=original_scopes_for_programs(&[&raw]).unwrap();
        assert!(scopes.class_rename(scoped,0).unwrap().matches_class(scoped,0));
        assert!(scopes.method_rename(method,0).unwrap().matches_method(method,0));
        assert!(scopes.constructor_rename(ctor,0).unwrap().matches_constructor(ctor,0));
        let mut prepared=original_alpha(source);
        for ty in &prepared.types {assert_ne!(ty.type_params[0],"ByteBuffer");}
        let bound=&prepared.types[0];
        assert_eq!(bound.type_param_bounds[0],Some(crate::parser::parse_hierarchy_type("java.nio.ByteBuffer")));
        let read=bound.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="read"=>Some(m),_=>None}).unwrap();
        let pass=bound.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="pass"=>Some(m),_=>None}).unwrap();
        assert_eq!(named(&read.params[0].ty),"java.nio.ByteBuffer");
        assert_eq!(named(&pass.params[0].ty),bound.type_params[0]);
        let cast=&prepared.types[1];
        for member in &cast.members {
            let Member::Method(method)=member else{continue};
            let Stmt::Return(Some(Expr::Cast{ty,expr,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("original cast");};
            assert!(matches!(expr.as_ref(),Expr::Cast{..}),"Object cast remains present");
            if method.name=="toBinder" {
                assert_eq!(named(&method.return_type),cast.type_params[0]);
                assert_eq!(named(ty),cast.type_params[0]);
                assert_eq!(named(&method.params[0].ty),"java.nio.ByteBuffer");
            }else{
                assert_eq!(named(&method.return_type),"java.nio.ByteBuffer");
                assert_eq!(named(ty),"java.nio.ByteBuffer");
                assert_eq!(named(&method.params[0].ty),cast.type_params[0]);
            }
        }
        let scoped=&prepared.types[2];
        let Member::Field(field)=&scoped.members[0]else{panic!("field");};
        assert_eq!(named(&field.ty),scoped.type_params[0]);
        let method=scoped.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        let ctor=scoped.members.iter().find_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).unwrap();
        assert_ne!(method.type_params[0],scoped.type_params[0]);
        assert_ne!(ctor.type_params[0],scoped.type_params[0]);
        assert_ne!(method.type_params[0],ctor.type_params[0]);
        assert_eq!(named(&method.params[0].ty),method.type_params[0]);
        assert_eq!(named(&method.return_type),method.type_params[0]);
        assert_eq!(named(&ctor.params[0].ty),ctor.type_params[0]);
        let catalog=BinderCatalog::collect(&mut prepared);
        let mut replay=raw.clone();
        assert!(catalog.normalize(&mut replay).is_empty());
        assert_eq!(replay,prepared,"raw sibling replays the same original binder-index recipe");
        // This is preparation identity coverage, not bounded native class delivery.
    }

    #[test]
    fn imported_native_bytebuffer_without_binders_is_unchanged() {
        let source="import java.nio.ByteBuffer; class Positive { ByteBuffer pass(ByteBuffer value){return value;} java.nio.ByteBuffer qualified(java.nio.ByteBuffer value){return value;} }";
        let raw=crate::parser::parse_java_source(source).program;
        assert_eq!(original_alpha(source),raw);
    }

    #[test]
    fn rebuilt_original_recipe_reuses_own_names_and_distinguishes_overloaded_declarations() {
        let source="class Token{} class TokenMethod{} class TokenConstructor{} class O<Token>{<Token>Token f(Token x,int y){return x;} <Token>Token f(int x,Token y){return y;} <Token>O(Token x){}}";
        let expected=original_alpha(source);let mut prepared=expected.clone();let catalog=BinderCatalog::collect(&mut prepared);
        assert!(catalog.replay.get().is_none(),"no raw counterpart demand has occurred");
        let mut raw=crate::parser::parse_java_source(source).program;
        assert!(catalog.normalize(&mut raw).is_empty());assert_eq!(raw,expected);
        let o=raw.types.iter().find(|t|t.name=="O").unwrap();let names=o.members.iter().filter_map(|m|if let Member::Method(m)=m{Some(m.type_params[0].clone())}else{None}).collect::<Vec<_>>();
        assert_eq!(names.len(),2);assert_ne!(names[0],names[1]);assert!(names.iter().all(|n|n!="TokenMethod"));
        let once=raw.clone();assert!(catalog.normalize(&mut raw).is_empty());assert_eq!(raw,once);
    }
    #[test]
    fn original_recipe_refuses_forged_minted_names_duplicate_and_foreign_owner() {
        let source="class Token{} class O<Token>{<Token>Token f(Token x){return x;}} class Other{}";
        let expected=original_alpha(source);
        for mutation in 0..3 {
            let mut current=expected.clone();
            let o=current.types.iter().position(|t|t.name=="O").unwrap();
            match mutation {
                0=>current.types[o].type_params[0]="UnattestedFresh".into(),
                1=>current.types.push(current.types[o].clone()),
                _=>{let member=current.types[o].members.remove(0);current.types.iter_mut().find(|t|t.name=="Other").unwrap().members.push(member);},
            }
            let catalog=BinderCatalog::collect(&mut current);
            let mut raw=crate::parser::parse_java_source(source).program;
            let pending=catalog.normalize(&mut raw);assert!(!pending.is_empty(),"forged/repeated/reparented current binder ownership {mutation} must not authenticate raw replay");
        }
    }
    #[test]
    fn original_recipe_valid_catalog_rejects_reparented_target_and_nongeneric_ancestor() {
        let source="class Token{} class O{class Plain{<Token>Token f(Token x){return x;}}} class Other{}";
        let mut support=original_alpha(source);let catalog=BinderCatalog::collect(&mut support);
        for move_ancestor in [false,true] {
            let mut target=crate::parser::parse_java_source(source).program;
            let owner=target.types.iter().position(|t|t.name=="O").unwrap();
            let plain=target.types[owner].members.remove(0);
            let moved=if move_ancestor {plain}else{let Member::Type(mut plain)=plain else{panic!()};plain.members.remove(0)};
            target.types.iter_mut().find(|t|t.name=="Other").unwrap().members.push(moved);
            assert!(!catalog.normalize(&mut target).is_empty(),"actual incoming owner chain must authenticate even for zero-binder ancestor, move_ancestor={move_ancestor}");
        }
    }
    #[test]
    fn original_recipe_rebuilt_callable_shadow_without_nominal_trigger_keeps_identity() {
        let source="class O<T>{void f(){class Local{<T>T g(T x){return x;}}}}";
        let expected=original_alpha(source);let mut support=expected.clone();let catalog=BinderCatalog::collect(&mut support);
        let mut target=crate::parser::parse_java_source(source).program;
        assert!(catalog.normalize(&mut target).is_empty());assert_eq!(target,expected);
    }
    #[test]
    fn original_recipe_zero_demand_keeps_no_parse_or_name_scope_rows() {
        let mut raw=crate::parser::parse_java_source("class O<T>{T id(T x){return x;}}").program;
        let catalog=BinderCatalog::collect(&mut raw);assert!(catalog.rename_scopes.is_none());assert!(catalog.replay.get().is_none());
        let before=raw.clone();assert!(catalog.normalize(&mut raw).is_empty());assert_eq!(raw,before);
        assert!(catalog.replay.get().is_none(),"no-trigger input must not reconstruct original programs");
    }
    #[test]
    fn class_callable_constructor_and_nested_binders_keep_distinct_scopes() {
        let mut program = crate::parser::parse_java_source("class Cell {} class Box<Cell> { Cell value; <Cell> Cell own(Cell input) { return input; } <Cell> Box(Cell input) {} static class Nested<Cell> { Cell nested; } }").program;
        let catalog = BinderCatalog::collect(&mut program);
        catalog.normalize(&mut program);
        let owner = &program.types[1];
        let class = &owner.type_params[0];
        assert_ne!(class, "Cell");
        let Member::Field(field) = &owner.members[0] else {
            panic!()
        };
        assert_eq!(named(&field.ty), class);
        let Member::Method(method) = &owner.members[1] else {
            panic!()
        };
        assert_ne!(&method.type_params[0], class);
        assert_eq!(named(&method.params[0].ty), method.type_params[0]);
        assert_eq!(named(&method.return_type), method.type_params[0]);
        let Member::Constructor(ctor) = &owner.members[2] else {
            panic!()
        };
        assert_ne!(&ctor.type_params[0], class);
        assert_ne!(ctor.type_params[0], method.type_params[0]);
        assert_eq!(named(&ctor.params[0].ty), ctor.type_params[0]);
        let Member::Type(nested) = &owner.members[3] else {
            panic!()
        };
        assert_ne!(&nested.type_params[0], class);
        let once = program.clone();
        catalog.normalize(&mut program);
        assert_eq!(program, once);
    }
    #[test]
    fn separate_source_units_and_explicit_method_witnesses_use_the_same_identity() {
        let source = "class Box<Cell> { <X> X identity(X value) { return value; } Cell relay(Cell value) { return this.<Cell>identity(value); } }";
        let mut unit = crate::parser::parse_java_source(source).program;
        // A source-unit prefix changes every authentic declaration/context ID.
        // Build the full census from the exact primary unit and a real peer.
        let mut full=crate::parser::parse_java_source("class Cell {}").program;
        crate::merge_program_context(&mut full,unit.clone());
        let symbols = crate::resolve::source_symbols_from_program(&full);
        symbols.normalize_type_parameters(&mut unit);
        symbols.normalize_type_parameters(&mut full);
        let expected = full.types[1].clone();
        assert_eq!(unit.types[0], expected);
        let owner = &unit.types[0];
        let Member::Method(method) = &owner.members[1] else {
            panic!()
        };
        let Stmt::Return(Some(Expr::Call { type_args, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("explicit generic call")
        };
        assert_eq!(named(&type_args[0]), owner.type_params[0]);
        // Rebuilding a catalog on normalized support must not rename its copy
        // differently from an unresolved primary unit of the same declaration.
        let mut raw = crate::parser::parse_java_source(source).program;
        let again = crate::resolve::source_symbols_from_program(&full);
        again.normalize_type_parameters(&mut raw);
        assert_eq!(unit, raw);
    }
    #[test]
    fn ambiguous_method_reference_targets_are_loud_until_namespace_identity_is_available() {
        let mut program = crate::parser::parse_java_source("class Cell {} class Owner<Cell> { Object typeTarget() { return Cell::toString; } Object valueTarget(Cell Cell) { return Cell::toString; } }").program;
        let catalog = BinderCatalog::collect(&mut program);
        assert!(catalog.normalize(&mut program).is_empty(),"authentic lexical normalization must not hide pending scope failures");
        let Member::Method(by_type) = &program.types[1].members[0] else {
            panic!()
        };
        assert!(
            matches!(&by_type.body.as_ref().unwrap().statements[0], Stmt::Return(Some(Expr::Unsupported { reason, .. })) if reason == "method reference through a renamed type parameter requires a selected callable/backend proof")
        );
        let Member::Method(by_value) = &program.types[1].members[1] else {
            panic!()
        };
        assert!(
            matches!(&by_value.body.as_ref().unwrap().statements[0], Stmt::Return(Some(Expr::MethodReference { target, .. })) if target == "Cell")
        );
    }

    #[test]
    fn value_target_names_follow_block_lambda_loop_catch_and_nested_scopes() {
        let mut program = crate::parser::parse_java_source(r#"
class Cell {}
class FieldOwner<Cell> {
    java.util.function.IntSupplier Cell;
    java.util.function.IntSupplier byField() { return Cell::getAsInt; }
}
class Owner<Cell> {
    Object scopes(java.util.function.IntSupplier input, java.util.function.IntSupplier[] all) {
        { java.util.function.IntSupplier Cell = input; java.util.function.IntSupplier a = Cell::getAsInt; }
        java.util.function.Function<java.util.function.IntSupplier, java.util.function.IntSupplier> f = (Cell) -> Cell::getAsInt;
        for (java.util.function.IntSupplier Cell : all) { java.util.function.IntSupplier a = Cell::getAsInt; }
        for (java.util.function.IntSupplier Cell = input; false;) { java.util.function.IntSupplier a = Cell::getAsInt; }
        try {} catch (RuntimeException Cell) { java.util.function.Supplier<String> a = Cell::getMessage; }
        class Local { <Cell> java.util.function.IntSupplier fromCapture() { return input::getAsInt; } }
        return Cell::toString;
    }
}
"#).program;
        let catalog = BinderCatalog::collect(&mut program);
        assert!(catalog.normalize(&mut program).is_empty(),"authentic lexical normalization must not hide pending scope failures");
        let mut targets = Vec::new();
        let mut unsupported = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&program, &mut |expr| match expr {
            Expr::MethodReference { target, .. } => targets.push(target.clone()),
            Expr::Unsupported { reason, .. } => unsupported.push(reason.clone()),
            _ => {}
        });
        assert_eq!(
            targets
                .iter()
                .filter(|target| target.as_str() == "Cell")
                .count(),
            6,
            "{targets:?}"
        );
        assert!(targets.iter().any(|target| target == "input"));
        // No value named Cell escapes its lexical block/loop/lambda/catch.
        assert_eq!(unsupported.len(),1,"all Unsupported nodes must be counted: {unsupported:?}");
        assert_eq!(unsupported[0],"method reference through a renamed type parameter requires a selected callable/backend proof");
    }

    #[test]
    fn local_and_anonymous_callable_binders_are_normalized_before_lifting() {
        let mut program = crate::parser::parse_java_source("class Cell {} class Use { Object build() { class Local<Cell> { Cell item; } return new Object() { <Cell> Cell id(Cell input) { return input; } }; } }").program;
        let catalog = BinderCatalog::collect(&mut program);
        catalog.normalize(&mut program);
        let Member::Method(method) = &program.types[1].members[0] else {
            panic!()
        };
        let body = method.body.as_ref().unwrap();
        let Stmt::LocalType(local) = &body.statements[0] else {
            panic!("local class")
        };
        assert_ne!(local.type_params[0], "Cell");
        let Stmt::Return(Some(Expr::New {
            body: Some(members),
            ..
        })) = &body.statements[1]
        else {
            panic!("anonymous object")
        };
        let Member::Method(method) = &members[0] else {
            panic!()
        };
        assert_ne!(method.type_params[0], "Cell");
        assert_eq!(named(&method.params[0].ty), method.type_params[0]);
    }
}

#[cfg(test)]
mod nullable_stage0_binder_tests {
    use super::*;

    #[test]
    fn nullable_stage0_binder_normalization_reaches_dormant_storage_shell() {
        let mut program = crate::parser::parse_java_source("class T {} class Box<T> { T value; }").program;
        let Member::Field(field) = &mut program.types[1].members[0] else { panic!("field"); };
        field.ty = crate::types::nullable_java_type(field.ty.clone());
        let catalog = BinderCatalog::collect(&mut program);
        catalog.normalize(&mut program);
        let owner = &program.types[1];
        let Member::Field(field) = &owner.members[0] else { panic!("field"); };
        let JavaType::Nullable(inner) = &field.ty else { panic!("storage wrapper"); };
        assert!(matches!(inner.as_ref(), JavaType::Named { name, args } if name == &owner.type_params[0] && args.is_empty()));
        assert_ne!(owner.type_params[0], "T");
    }
}
