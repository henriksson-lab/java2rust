//! Instance-initializer syntax identity. Owned javac scope selection is a
//! separate capability; none of these parser identities grants TYPE authority.
use super::*;
mod paths;
mod join;
mod tree;
mod mut_paths;
mod binding;
pub(in crate::original_java_authority) use binding::{project as project_body_type,qualifier_owner as selected_qualifier_owner};
mod transport;
pub use transport::InitializerProgramContext;
pub(crate) use transport::{CurrentSourceConstants, current_source_constants};
pub(crate) use transport::captured_local_emission_type;
pub(crate) use transport::{CurrentCaptureDeclarationProjection, SourceDeclarationSite, current_capture_declaration_projection, source_declaration_sites};
pub(crate) use transport::{prepare_source_symbol_program,prepare_source_symbol_names,materialize_source_class_initializers,prepare_resolver_declaration_surface,assign_source_local_bindings,prepare_resolver_declaration_names};
pub(crate) use transport::{summary as initializer_summary_declarations,optional as normalize_initializer_optional,context_names as assign_initializer_context_names,capture as capture_initializer_program,lift_anonymous as lift_initializer_anonymous,resolve as resolve_initializer_program,CurrentInitializerTypeScope,ResolverInitializerPermit,ResolverInitializerExpressionSite,ResolverInitializerOwner,ResolverInitializerScope,current_scope as current_initializer_scope,bind_raw_units as bind_original_raw_units, prepare as prepare_initializer_unit, prepare_with_scopes as prepare_initializer_unit_with_scopes, normalize_binders as normalize_initializer_binders, duplicate_names as normalize_initializer_duplicate_names, merge as merge_initializer_units};
pub(crate) use binding::{InitializerTypeContext,OriginalInitializerTypeSelection,has_exact_raw_binding};
pub(super) fn raw_initializer_values(program:&crate::java_ir::Program)->Vec<crate::java_ir::InstanceInitializerDecl>{
    let mut values=Vec::new();tree::visit(program,&mut|init|values.push(init.clone()));values
}
pub(super) use join::InitializerSelection;

#[derive(Clone, PartialEq, Eq)]
enum InitializerOwner {
    Named(OriginalDeclarationId),
    Anonymous(OriginalAnonymousClassId),
}

#[derive(Clone, PartialEq, Eq)]
pub struct OriginalInitializerId {
    unit: Arc<str>,
    owner: InitializerOwner,
    start: usize,
    end: usize,
    ordinal: usize,
}
impl std::fmt::Debug for OriginalInitializerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalInitializerId")
            .field("block", &(self.start..self.end))
            .field("ordinal", &self.ordinal)
            .field("anonymous_owner", &matches!(self.owner, InitializerOwner::Anonymous(_)))
            .finish()
    }
}
impl OriginalInitializerId {
    pub fn original_byte_range(&self) -> std::ops::Range<usize> { self.start..self.end }
    pub(crate) fn original_source_arc(&self) -> Arc<str> { self.unit.clone() }
    pub(crate) fn named_owner(&self) -> Option<&OriginalDeclarationId> {
        match &self.owner { InitializerOwner::Named(owner) => Some(owner), _ => None }
    }
    pub(crate) fn anonymous_owner(&self) -> Option<&OriginalAnonymousClassId> {
        match &self.owner { InitializerOwner::Anonymous(owner) => Some(owner), _ => None }
    }
}

pub(super) fn capture_initializers(
    root: tree_sitter::Node<'_>, index: &OriginalSyntaxIndex,
) -> Vec<OriginalInitializerId> {
    fn visit(node: tree_sitter::Node<'_>, index: &OriginalSyntaxIndex, out: &mut Vec<OriginalInitializerId>) {
        if node.kind() == "block"
            && let Some(body) = node.parent().filter(|parent| parent.kind() == "class_body")
            && let Some(declaration) = body.parent()
        {
            let owner = if declaration.kind() == "object_creation_expression" {
                let matches = index.anonymous_classes.iter().filter(|owner|
                    owner.construction_start == declaration.start_byte() && owner.construction_end == declaration.end_byte()
                    && owner.body_start == body.start_byte() && owner.body_end == body.end_byte()).collect::<Vec<_>>();
                match matches.as_slice() { [owner] => Some(InitializerOwner::Anonymous((*owner).clone())), _ => None }
            } else {
                let matches = index.named_declarations.iter().filter(|owner|
                    owner.start == declaration.start_byte() && owner.end == declaration.end_byte()
                    && owner.kind == declaration.kind()).collect::<Vec<_>>();
                match matches.as_slice() { [owner] => Some(InitializerOwner::Named((*owner).clone())), _ => None }
            };
            if let Some(owner) = owner {
                let mut cursor = body.walk();
                let ordinal = body.named_children(&mut cursor).filter(|item| item.kind() == "block")
                    .position(|item| item.id() == node.id());
                if let Some(ordinal) = ordinal {
                    out.push(OriginalInitializerId { unit: index.unit.clone(), owner,
                        start: node.start_byte(), end: node.end_byte(), ordinal });
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) { visit(child, index, out); }
    }
    let mut result = Vec::new(); visit(root, index, &mut result); result
}

// These are observations of an actual owned execution, not selection authority.
// In particular a qualifier's VALUE/TYPE classification is never inferred from
// the spelling of its type or from the fact that its mirror is declared.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct OwnedInitializerScope {
    source: PathBuf,
    owner_utf16: (usize, usize),
    block_utf16: (usize, usize),
    ordinal: usize,
    binary_owner: String,
    slice: String,
}
#[derive(Clone, PartialEq, Eq)]
pub(in crate::original_java_authority) struct OwnedInitializerType {
    pub(in crate::original_java_authority) source: PathBuf,
    pub(in crate::original_java_authority) block_utf16: (usize, usize),
    pub(in crate::original_java_authority) role: String,
    pub(in crate::original_java_authority) range_utf16: (usize, usize),
    pub(in crate::original_java_authority) anchor_utf16: (usize, usize),
    pub(in crate::original_java_authority) slice: String,
    pub(in crate::original_java_authority) selected: String,
    pub(in crate::original_java_authority) declaration: String,
    pub(in crate::original_java_authority) kind: String,
    pub(in crate::original_java_authority) provenance: InitializerTypeProvenance,
}
#[derive(Clone, PartialEq, Eq)]
pub(in crate::original_java_authority) struct OwnedInitializerBinder {
    pub(in crate::original_java_authority) source: PathBuf, pub(in crate::original_java_authority) block_utf16:(usize,usize), pub(in crate::original_java_authority) declaration_utf16:(usize,usize),
    pub(in crate::original_java_authority) owner_utf16:(usize,usize), pub(in crate::original_java_authority) owner_kind:String, pub(in crate::original_java_authority) identity:String, pub(in crate::original_java_authority) name:String, pub(in crate::original_java_authority) slice:String,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::original_java_authority) enum InitializerTypeProvenance { Written, WrittenDiamond, Inferred, TypeQualifier, ValueQualifier, PackageQualifier }

pub(super) fn parse_observation(
    kind: &str, fields: &[String], sources: &BTreeMap<PathBuf, String>,
    scopes: &mut Vec<OwnedInitializerScope>, types: &mut Vec<OwnedInitializerType>, binders:&mut Vec<OwnedInitializerBinder>,
) -> Result<(), String> {
    let expected=if kind=="INIT_SCOPE" {8} else if kind=="INIT_TYPE" {13} else if kind=="INIT_BINDER" {11} else {
        return Err("unknown initializer observation channel".into());
    };
    if fields.len()!=expected {return Err("malformed owned initializer observation".into());}
    let uri=fields[0].strip_prefix("file://").ok_or("initializer source URI is not file")?;
    if uri.contains('%') {return Err("encoded initializer source URI is not admitted".into());}
    let source=PathBuf::from(uri).canonicalize().map_err(|e|e.to_string())?;
    let text=sources.get(&source).ok_or("unlisted initializer source")?;
    let number=|n:usize| fields[n].parse::<usize>().map_err(|_|"invalid initializer position".to_string());
    let boundaries=OriginalUtf16BoundaryIndex::new(text);
    let range=|a:usize,b:usize| -> Result<(usize,usize),String> {
        let start=number(a)?;let end=number(b)?;
        if start>=end || boundaries.byte(start).is_none() || boundaries.byte(end).is_none() {
            return Err("initializer range is not an exact scalar boundary".into());
        } Ok((start,end))
    };
    if kind=="INIT_SCOPE" {
        let owner=range(1,2)?;let block=range(3,4)?;
        if block.0<owner.0||block.1>owner.1||fields[6].is_empty()
            || &text[boundaries.byte(block.0).unwrap()..boundaries.byte(block.1).unwrap()]!=fields[7] {
            return Err("initializer scope original slice mismatch".into());
        }
        scopes.push(OwnedInitializerScope {source,owner_utf16:owner,block_utf16:block,
            ordinal:number(5)?,binary_owner:fields[6].clone(),slice:fields[7].clone()});
    } else if kind=="INIT_BINDER" {
        let block=range(1,2)?;let declaration=range(3,4)?;let owner=range(5,6)?;
        if !matches!(fields[7].as_str(),"CLASS"|"METHOD"|"CONSTRUCTOR") || fields[8].is_empty() || fields[9].is_empty()
            || owner.0>block.0||owner.1<block.1||declaration.0<owner.0||declaration.1>owner.1
            || &text[boundaries.byte(declaration.0).unwrap()..boundaries.byte(declaration.1).unwrap()]!=fields[10] {
            return Err("initializer lexical binder original anchor mismatch".into());
        }
        binders.push(OwnedInitializerBinder{source,block_utf16:block,declaration_utf16:declaration,owner_utf16:owner,
            owner_kind:fields[7].clone(),identity:fields[8].clone(),name:fields[9].clone(),slice:fields[10].clone()});
    } else {
        let block=range(1,2)?;let written=range(4,5)?;let anchor=range(6,7)?;
        if written.0<block.0||written.1>block.1||anchor.0<block.0||anchor.1>block.1||written.0<anchor.0||written.1>anchor.1
            || &text[boundaries.byte(written.0).unwrap()..boundaries.byte(written.1).unwrap()]!=fields[8] {
            return Err("initializer TYPE original slice mismatch".into());
        }
        let role=fields[3].as_str();
        let provenance=match (role,fields[12].as_str()) {
            ("QUALIFIER"|"REFERENCE_QUALIFIER","TYPE")=>InitializerTypeProvenance::TypeQualifier,
            ("QUALIFIER"|"REFERENCE_QUALIFIER","VALUE")=>InitializerTypeProvenance::ValueQualifier,
            ("QUALIFIER"|"REFERENCE_QUALIFIER","PACKAGE")=>InitializerTypeProvenance::PackageQualifier,
            ("LOCAL","INFERRED") if fields[8]=="var"=>InitializerTypeProvenance::Inferred,
            ("LOCAL_INFERRED","INFERRED_DECLARATION") if written==anchor=>InitializerTypeProvenance::Inferred,
            ("NEW_WRITTEN","WRITTEN_DIAMOND")=>InitializerTypeProvenance::WrittenDiamond,
            ("LOCAL"|"CAST"|"INSTANCEOF"|"ARRAY_ELEMENT"|"CLASS_LITERAL"|"CALL_TYPE_ARGUMENT"|"NEW_WRITTEN"|"NEW_TYPE_ARGUMENT"|"REFERENCE_TYPE_ARGUMENT"|"ANNOTATION","WRITTEN")=>InitializerTypeProvenance::Written,
            _=>return Err("unknown initializer TYPE role or provenance".into()),
        };
        types.push(OwnedInitializerType {source,block_utf16:block,role:fields[3].clone(),range_utf16:written,anchor_utf16:anchor,
            slice:fields[8].clone(),selected:fields[9].clone(),declaration:fields[10].clone(),
            kind:fields[11].clone(),provenance});
    }
    Ok(())
}

/// Exact raw syntax/owned scope join. This is intentionally not a current-body
/// lease and exposes no TYPE selection or mutation API. The complete role/path
/// inventory and controlled compiler derivation must be proven before a binding
/// consumer can obtain such a lease.
struct VerifiedInitializerObservations<'a> {
    original: &'a OriginalInitializerId,
    scope: &'a OwnedInitializerScope,
    roles: Vec<&'a OwnedInitializerType>,
    binders: Vec<&'a OwnedInitializerBinder>,
}
impl VerifiedOriginalEnvironment {
    fn initializer_observations<'a>(
        &'a self, source: &Path, syntax: &'a OriginalSyntaxIndex,
    ) -> Option<Vec<VerifiedInitializerObservations<'a>>> {
        if !syntax.valid_syntax || self.sources.get(source)?!=syntax.unit.as_ref() {return None;}
        let boundaries=OriginalUtf16BoundaryIndex::new(&syntax.unit);
        let byte_range=|range:(usize,usize)| Some((boundaries.byte(range.0)?,boundaries.byte(range.1)?));
        let scopes=self.initializer_scopes.iter().filter(|row|row.source==source).collect::<Vec<_>>();
        if scopes.len()!=syntax.initializers.len() {return None;}
        let mut result=Vec::new();
        for original in &syntax.initializers {
            let owner=match &original.owner {
                InitializerOwner::Named(owner)=>(owner.start,owner.end),
                InitializerOwner::Anonymous(owner)=>(owner.body_start,owner.body_end),
            };
            let rows=scopes.iter().copied().filter(|row|
                byte_range(row.owner_utf16)==Some(owner)
                && byte_range(row.block_utf16)==Some((original.start,original.end))
                && row.ordinal==original.ordinal).collect::<Vec<_>>();
            let [scope]=rows.as_slice() else {return None;};
            if scope.slice!=syntax.unit[original.start..original.end] {return None;}
            let roles=self.initializer_types.iter().filter(|row|
                row.source==source && row.block_utf16==scope.block_utf16).collect::<Vec<_>>();
            let mut unique=std::collections::BTreeSet::new();
            for row in &roles {
                let (start,end)=byte_range(row.range_utf16)?;
                if start<original.start || end>original.end || start>=end
                    || row.slice!=syntax.unit[start..end]
                    || !unique.insert((row.role.as_str(),start,end,row.anchor_utf16)) {return None;}
            }
            let binders=self.initializer_binders.iter().filter(|row|row.source==source&&row.block_utf16==scope.block_utf16).collect::<Vec<_>>();
            let mut unique_binders=std::collections::BTreeSet::new();
            for row in &binders {
                if !unique_binders.insert((&row.identity,row.declaration_utf16,row.owner_utf16)){return None;}
            }
            result.push(VerifiedInitializerObservations {original,scope,roles,binders});
        }
        // No orphan row can be silently ignored merely because its block does
        // not match a parser identity. Child initializers need their own ID.
        if self.initializer_types.iter().filter(|row|row.source==source)
            .any(|row| !result.iter().any(|item|item.scope.block_utf16==row.block_utf16)) {return None;}
        if self.initializer_binders.iter().filter(|row|row.source==source)
            .any(|row|!result.iter().any(|item|item.scope.block_utf16==row.block_utf16)){return None;}
        Some(result)
    }
}

#[cfg(test)]
mod initializer_syntax_identity_contracts {
    use super::*;
    #[test]
    fn initializer_identity_distinguishes_actual_direct_named_and_anonymous_blocks() {
        let source="class Host<T> { static { int ignored=1; } { int a=1; {a++;} Runnable r=()->{int l=2;}; } Object child=new Object(){ {int b=2;} void f(){int c=3;} }; class Nested { {int d=4;} } {int e=5;} }";
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let ids=&parsed.original_syntax.initializers;
        assert_eq!(ids.len(),4,"nested ordinary blocks, static blocks, methods, and lambdas are not instance initializer declarations");
        assert_eq!(ids.iter().filter(|id|id.anonymous_owner().is_some()).count(),1);
        let host=ids.iter().filter(|id|id.named_owner().is_some_and(|owner|owner.raw_name=="Host")).collect::<Vec<_>>();
        assert_eq!(host.len(),2);assert_eq!(host[0].ordinal,0);assert_eq!(host[1].ordinal,1);
        assert!(ids.iter().any(|id|id.named_owner().is_some_and(|owner|owner.raw_name=="Nested")));
        for id in ids {assert!(source[id.original_byte_range()].starts_with('{'));}
        let initializer=parsed.program.types[0].members.iter().find_map(|member|match member {crate::java_ir::Member::InstanceInitializer(value)=>Some(value),_=>None}).expect("real original initializer member");
        assert_eq!(initializer.original_initializer.as_deref(),Some(host[0]));
        assert!(initializer.analysis_frame().original_type_context.is_none(),"a syntax initializer ID does not fabricate method authority");
    }
    #[test]
    fn initializer_identity_preserves_original_unicode_byte_ranges_and_owner() {
        let source="// 😀 é\r\nclass Host { { String text=\"é\"; } }";
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let [id]=parsed.original_syntax.initializers.as_slice() else {panic!("one initializer")};
        assert_eq!(&source[id.original_byte_range()],"{ String text=\"é\"; }");
        let boundary=OriginalUtf16BoundaryIndex::new(source);
        let start16=source[..id.start].encode_utf16().count();
        assert_eq!(boundary.byte(start16),Some(id.start));
        let surrogate=source.find('😀').unwrap();let prefix=source[..surrogate].encode_utf16().count();
        assert_eq!(boundary.byte(prefix+1),None,"the interior of a surrogate pair is never an original source boundary");
        assert_eq!(id.named_owner().unwrap().raw_name,"Host");
    }
    #[test]
    fn initializer_schema_rejects_partial_rows_unknown_roles_and_scalar_interior() {
        let root=std::env::temp_dir().join(format!("java2rust-init-schema-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();let file=root.join("Host.java");
        let source="// 😀\nclass Host { { String text=null; } }";std::fs::write(&file,source).unwrap();
        let file=file.canonicalize().unwrap();let sources=BTreeMap::from([(file.clone(),source.to_string())]);
        let pos=|n:usize|source[..n].encode_utf16().count().to_string();
        let owner=source.find("class Host").unwrap();let start=source.find("{ String").unwrap();let end=start+"{ String text=null; }".len();let ty=source.find("String").unwrap();
        let scope=vec![format!("file://{}",file.display()),pos(owner),pos(source.len()),pos(start),pos(end),"0".into(),"Host".into(),source[start..end].into()];
        let role=vec![scope[0].clone(),pos(start),pos(end),"LOCAL".into(),pos(ty),pos(ty+6),pos(ty),pos(end-2),"String".into(),"DECLARED[java.lang.String;module=java.base;origin=CLASS;enclosing=<none>;args=[]]".into(),"Host#LOCAL_VARIABLE:text".into(),"CLASS".into(),"WRITTEN".into()];
        let parse=|kind:&str,fields:&[String]|parse_observation(kind,fields,&sources,&mut Vec::new(),&mut Vec::new(),&mut Vec::new());
        assert!(parse("INIT_SCOPE",&scope).is_ok());assert!(parse("INIT_TYPE",&role).is_ok(),"raw observations are parsed without minting binding authority");
        let mut bad=role.clone();bad.pop();assert!(parse("INIT_TYPE",&bad).is_err());
        let mut bad=role.clone();bad[3]="GUESS".into();assert!(parse("INIT_TYPE",&bad).is_err());
        let mut bad=role.clone();bad[12]="INFERRED".into();assert!(parse("INIT_TYPE",&bad).is_err(),"written String cannot borrow inference provenance");
        let mut bad=scope.clone();bad[3]="4".into();assert!(parse("INIT_SCOPE",&bad).is_err(),"low-surrogate UTF16 boundary rejected");
        let mut bad=scope.clone();bad[7]="{ String changed=null; }".into();assert!(parse("INIT_SCOPE",&bad).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod initializer_owned_join_contracts {
    use super::*;
    use crate::java_ir::{Expr,Member};
    fn initializers(program:&crate::java_ir::Program)->Vec<&crate::java_ir::InstanceInitializerDecl>{
        let mut out=Vec::new();for ty in &program.types{for member in &ty.members{match member{
            Member::InstanceInitializer(value)=>out.push(value),
            Member::Field(field)=>if let Some(Expr::New{body:Some(members),..})=&field.initializer{
                for member in members{if let Member::InstanceInitializer(value)=member{out.push(value);}}
            },_=>{},
        }}}out
    }
    #[test]
    fn actual_owned_initializer_roles_join_exact_raw_body_and_current_scope() {
        let root=std::env::temp_dir().join(format!("java2rust-init-owned-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();let path=root.join("Host.java");
        let source="// 😀 UTF16 original\nclass Host<T> { { String first=\"a\"; Object value=first; String cast=(String)value; Class<?> kind=String.class; String result=String.valueOf(1); int[] a=new int[]{1}; T binder=null; } Object child=new Object(){ {String second=\"b\"; Object value=second; String cast=(String)value;} }; <Ctor> Host(Ctor constructorOnly){} }";
        std::fs::write(&path,source).unwrap();let path=path.canonicalize().unwrap();
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let env=VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap();
        let originals=initializers(&parsed.program);assert_eq!(originals.len(),2);
        let a=env.join_initializer(&path,&parsed.original_syntax,originals[0]).expect("complete named initializer role-to-body join");
        let b=env.join_initializer(&path,&parsed.original_syntax,originals[1]).expect("complete anonymous initializer role-to-body join");
        assert_ne!(a.id,b.id);assert!(a.id.named_owner().is_some());assert!(b.id.anonymous_owner().is_some());
        assert!(a.types.iter().any(|row|matches!(&row.selected,OriginalJavaTypeSelection::TypeVariable{identity}if identity=="Host:T")));
        assert!(a.qualifiers.iter().any(|row|row.type_qualifier&&row.selected.as_ref().is_some_and(OriginalJavaTypeSelection::is_jdk_string)));
        assert!(a.types.iter().any(|row|row.selected.is_jdk_string()));assert!(b.types.iter().any(|row|row.selected.is_jdk_string()));
        assert!(a.original.analysis_frame().original_type_context.is_none());assert!(b.original.analysis_frame().original_type_context.is_none());
        let selected=env.initializer_types.iter().find(|row|row.role=="CAST"&&row.block_utf16==env.initializer_scopes.iter().find(|scope|scope.binary_owner=="Host").unwrap().block_utf16).unwrap().clone();
        let mut missing=env.clone();missing.initializer_types.retain(|row|row!=&selected);
        assert!(missing.join_initializer(&path,&parsed.original_syntax,originals[0]).is_none());
        let mut duplicate=env.clone();duplicate.initializer_types.push(selected);
        assert!(duplicate.join_initializer(&path,&parsed.original_syntax,originals[0]).is_none());
        let mut stale=originals[0].clone();stale.body_mut().statements.push(crate::java_ir::Stmt::Expr(Expr::Literal(crate::java_ir::Literal::Int(1))));
        assert!(env.join_initializer(&path,&parsed.original_syntax,&stale).is_none(),"copied syntax ID cannot authorize a changed body");
        let mut foreign=originals[0].clone();foreign.original_initializer=originals[1].original_initializer.clone();
        assert!(env.join_initializer(&path,&parsed.original_syntax,&foreign).is_none());
        env.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
    }
}

pub(super) fn initializer_selection<'a>(selection:&'a InitializerSelection,environment:&'a Arc<VerifiedOriginalEnvironment>,units:&[OriginalTypeSelectionUnitSnapshot])->OriginalInitializerTypeSelection<'a>{
    fn collect(ty:&crate::java_ir::TypeDecl,names:&mut BTreeMap<String,Option<String>>){
        if let Some(source)=&ty.source_names&&source.original_declaration.is_some(){names.entry(source.binary.clone()).and_modify(|value|*value=None).or_insert_with(||Some(source.canonical.clone()));}
        for member in &ty.members{if let crate::java_ir::Member::Type(child)=member{collect(child,names);}}
    }
    let mut names=BTreeMap::new();for unit in units{for ty in &unit.program.types{collect(ty,&mut names);}}
    binding::OriginalInitializerTypeSelection{selection,environment,names}
}

pub(super) fn bind_initializers_in_unit(program:&mut crate::java_ir::Program,unit:Option<&OriginalTypeSelectionUnit<'_>>,_names:&std::collections::HashMap<String,Option<String>>)->Vec<String>{
    let mut pending=Vec::new();
    if let Some(unit)=unit {tree::mutate(program,&mut|init|{
        match unit.initializer(init) {
            Some(selection)=>if let Err(error)=selection.bind(init){pending.push(error);},
            None=>pending.push("initializer TYPE roles lack a complete exact original scope/body join".into()),
        }
    });}
    pending
}

pub(super) fn raw_ancestor_expression(value:&crate::java_ir::Expr,environment:&Arc<VerifiedOriginalEnvironment>,selections:&[InitializerSelection])->Option<crate::java_ir::Expr>{binding::raw_ancestor_expression(value,environment,selections)}

pub(super) fn mask_covered_initializers(probe:&mut crate::java_ir::Member,current:&[crate::java_ir::InstanceInitializerDecl],environment:&Arc<VerifiedOriginalEnvironment>,selections:&[InitializerSelection]) {
    tree::mutate_member(probe,&mut|raw|{
        let matches=current.iter().filter(|init|init.original_initializer==raw.original_initializer).collect::<Vec<_>>();
        let [actual]=matches.as_slice()else{return;};
        let Some(context)=actual.original_initializer_context.as_ref()else{return;};
        if binding::has_exact_raw_binding(actual)&&context.execution==environment.execution
            &&selections.iter().filter(|selection|*selection==context.selection.as_ref()).count()==1
            &&context.selection.original==*raw {
            // This private clone is queried only for remaining TYPE demands.
            // The actual initializer body and its context are never changed.
            *raw.body_mut()=crate::java_ir::Block{statements:Vec::new()};
        }
    });
}

pub(super) fn raw_ancestor_member(value:&crate::java_ir::Member,environment:&Arc<VerifiedOriginalEnvironment>,selections:&[InitializerSelection])->Option<crate::java_ir::Member>{binding::raw_ancestor_member(value,environment,selections)}

#[cfg(test)]
mod initializer_current_transport_contracts {
    use super::*;
    use crate::java_ir::*;
    use crate::original_string_type_binding::{OriginalTypeContextBinding,PreparedNamespaceMerge};
    fn init(owner:&TypeDecl)->&InstanceInitializerDecl{owner.members.iter().find_map(|member|match member{Member::InstanceInitializer(init)=>Some(init),_=>None}).unwrap()}
    #[test]
    fn actual_owned_initializer_binding_survives_only_known_passes_and_exact_ast_scope() {
        let root=std::env::temp_dir().join(format!("java2rust-init-transport-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let host="package p; import java.lang.String; class Host { Object java; String result; { String local=String.valueOf(12); result=(String)(Object)local; Class<?> token=String.class; } Host(){} }";
        let peer="package p; class String {int value; {String same=this; String copy=(String)same;} static int valueOf(int value){return -1;} }";
        let helper="package p; class Helper { static int number(){return 3;} }";
        let c=root.join("Helper.java");std::fs::write(&c,helper).unwrap();let c=c.canonicalize().unwrap();
        let a=root.join("Host.java");let b=root.join("String.java");std::fs::write(&a,host).unwrap();std::fs::write(&b,peer).unwrap();
        let a=a.canonicalize().unwrap();let b=b.canonicalize().unwrap();
        let mut pa=crate::parser::parse_java_source(host);let mut pb=crate::parser::parse_java_source(peer);let mut pc=crate::parser::parse_java_source(helper);assert!(!pa.diagnostics.has_errors()&&!pb.diagnostics.has_errors());
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![a.clone(),b.clone(),c.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let context=environment.type_selection_context(&[(a.clone(),OriginalTypeUnitRole::Primary,&pa),(b.clone(),OriginalTypeUnitRole::Context,&pb),(c.clone(),OriginalTypeUnitRole::Context,&pc)]).unwrap();
        let paths=[(Some(a.as_path()),OriginalTypeUnitRole::Primary),(Some(b.as_path()),OriginalTypeUnitRole::Context),(Some(c.as_path()),OriginalTypeUnitRole::Context)];
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut pa.program,host),(&mut pb.program,peer),(&mut pc.program,helper)],Some(OriginalTypeContextBinding{context:&context,units:&paths})).unwrap();
        assert!(current_initializer_scope(&pa.program,&pa.program.types[0],init(&pa.program.types[0])).is_some());
        assert!(pc.program.initializer_type_context.is_some(),"a peer without initializer still needs its exact owned-unit marker");
        assert!(pa.program.initializer_type_context.as_ref().unwrap().snapshot_is_flat());
        assert!(pc.program.initializer_type_context.as_ref().unwrap().snapshot_is_flat());
        let has_scope=|program:&Program|{let owner=program.types.iter().find(|owner|owner.source_names.as_ref().is_some_and(|names|names.canonical=="p.Host")).unwrap();current_initializer_scope(program,owner,init(owner)).is_some()};
        let mut missing=pc.program.clone();missing.initializer_type_context=None;
        let mut bad=pa.program.clone();crate::merge_program_context(&mut bad,missing);assert!(!has_scope(&bad));
        let mut stale=pc.program.clone();let method=stale.types[0].members.iter_mut().find_map(|member|match member{Member::Method(method)=>Some(method),_=>None}).unwrap();method.body=Some(Block{statements:vec![Stmt::Return(Some(Expr::Literal(Literal::Int(4))))]});
        crate::prepare_program_after_parse(&mut stale,helper);assert!(stale.initializer_type_context.is_none(),"known passes cannot recapture a stale zero-initializer peer");
        let mut bad=pa.program.clone();crate::merge_program_context(&mut bad,stale);assert!(!has_scope(&bad));
        let mut copied=crate::parser::parse_java_source("package p; class Foreign {static int number(){return 3;}}").program;copied.initializer_type_context=pc.program.initializer_type_context.clone();
        let mut bad=pa.program.clone();crate::merge_program_context(&mut bad,copied);assert!(!has_scope(&bad));
        // A second real owned execution has the same source text and no-init
        // peer AST, but is a distinct authority universe; no fake witness.
        let mut qa=crate::parser::parse_java_source(host);let mut qb=crate::parser::parse_java_source(peer);let mut qc=crate::parser::parse_java_source(helper);
        let independent=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![a.clone(),b.clone(),c.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("independent")}).unwrap());
        let foreign=independent.type_selection_context(&[(a.clone(),OriginalTypeUnitRole::Primary,&qa),(b.clone(),OriginalTypeUnitRole::Context,&qb),(c.clone(),OriginalTypeUnitRole::Context,&qc)]).unwrap();
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut qa.program,host),(&mut qb.program,peer),(&mut qc.program,helper)],Some(OriginalTypeContextBinding{context:&foreign,units:&paths})).unwrap();
        let mut bad=pa.program.clone();crate::merge_program_context(&mut bad,qc.program);assert!(!has_scope(&bad),"same no-init peer AST from another actual execution is not this universe's marker");

        let source_init=init(&pb.program.types[0]);
        let Stmt::VarDecl{ty,..}=&source_init.body().statements[0]else{panic!()};assert_eq!(ty,&JavaType::Named{name:"p.String".into(),args:vec![]});
        let original=init(&pa.program.types[0]);assert!(original.analysis_frame().original_type_context.is_none());
        let Stmt::VarDecl{initializer:Some(Expr::Call{receiver:Some(receiver),..}),ty,..}=&original.body().statements[0]else{panic!()};
        assert_eq!(ty,&JavaType::Named{name:"java.lang.String".into(),args:vec![]});
        assert!(matches!(receiver.as_ref(),Expr::Var(token, _)if token.starts_with('\0')),"only the sealed actual TYPE role receives a compiler alias");
        crate::prepare_program_after_parse(&mut pa.program,host);crate::prepare_program_after_parse(&mut pb.program,peer);crate::prepare_program_after_parse(&mut pc.program,helper);
        {let mut units=vec![&mut pa.program,&mut pb.program,&mut pc.program];crate::qualify_duplicate_program_type_names(&mut units);let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);for unit in &mut units{binders.normalize(unit);}crate::resolve::normalize_native_optional_units(&mut units);}
        let mut namespace=Program::default();crate::merge_program_context(&mut namespace,pa.program.clone());crate::merge_program_context(&mut namespace,pb.program.clone());crate::merge_program_context(&mut namespace,pc.program.clone());
        let prepared=receipt.seal_prepared(&namespace,&[&pa.program,&pb.program,&pc.program],PreparedNamespaceMerge::Empty).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared).unwrap();
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,crate::diagnostics::DiagnosticBag::new(),&symbols,&crate::stdlib::rust_stdlib_signature_facts());
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let owner=resolved.program.types.iter().find(|owner|owner.source_names.as_ref().is_some_and(|names|names.canonical=="p.Host")).unwrap();let current=init(owner);
        let scope=current_initializer_scope(&resolved.program,owner,current).expect("complete exact final current scope");
        let Stmt::VarDecl{initializer:Some(Expr::Call{receiver:Some(receiver),..}),..}=&current.body().statements[0]else{panic!()};
        assert_eq!(scope.selected_owner(receiver).as_deref(),Some("java.lang.String"));
        if let Expr::Call{resolved:Some(call),..}=current.body().statements.iter().find_map(|statement|match statement{Stmt::VarDecl{initializer:Some(expr),..}=>Some(expr),_=>None}).unwrap(){
            assert!(!symbols.has_source_type(&call.declaring_type),"a selected source call cannot be repaired into native dispatch by a TYPE receipt");
        }

        assert!(scope.selected_owner(&receiver.clone()).is_none(),"same alias spelling on a copied expression is not an AST receipt");
        let mut changed=resolved.program.clone();let current=changed.types.iter_mut().find(|owner|owner.source_names.as_ref().is_some_and(|names|names.canonical=="p.Host")).unwrap();
        let initializer=current.members.iter_mut().find_map(|member|match member{Member::InstanceInitializer(init)=>Some(init),_=>None}).unwrap();initializer.body_mut().statements.push(Stmt::Expr(Expr::Literal(Literal::Int(1))));
        crate::prepare_program_after_parse(&mut changed,host);
        let owner=changed.types.iter().find(|owner|owner.source_names.as_ref().is_some_and(|names|names.canonical=="p.Host")).unwrap();
        assert!(current_initializer_scope(&changed,owner,init(owner)).is_none(),"a known pass cannot recapture an already stale body");
        let mut duplicate=resolved.program.clone();let original_owner=resolved.program.types.iter().find(|owner|owner.source_names.as_ref().is_some_and(|names|names.canonical=="p.Host")).unwrap();duplicate.types.push(original_owner.clone());
        let owner=&duplicate.types[0];assert!(current_initializer_scope(&duplicate,owner,init(owner)).is_none());
        environment.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod initializer_anonymous_lexical_contracts {
    use super::*;
    use crate::java_ir::*;
    #[test]
    fn actual_owned_anonymous_initializers_retain_only_real_lexical_binders_and_owner_sites() {
        let source=r#"class AnonymousBinderHost<C> {
            Object field=new Object(){ { C fromClass=null; String text=String.valueOf(1); } };
            <M> Object make(M input){return new Object(){ { M fromMethod=input; String text=String.valueOf(2); } };}
            <K> AnonymousBinderHost(K input){Object local=new Object(){ { K fromConstructor=input; String text=String.valueOf(3); } };}
            { C namedClassScope=null; }
        }"#;
        let root=std::env::temp_dir().join(format!("java2rust-init-lexical-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();let path=root.join("AnonymousBinderHost.java");std::fs::write(&path,source).unwrap();let path=path.canonicalize().unwrap();
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let originals=raw_initializer_values(&parsed.program);assert_eq!(originals.len(),4);
        for original in &originals {
            let selection=environment.join_initializer(&path,&parsed.original_syntax,original).expect("actual owned complete lexical TYPE role join");
            let expected=if selection.id.named_owner().is_some(){"C"}else if selection.types.iter().any(|t|matches!(&t.written,JavaType::Named{name,..}if name=="M")){"M"}else if selection.types.iter().any(|t|matches!(&t.written,JavaType::Named{name,..}if name=="K")){"K"}else{"C"};
            assert!(selection.lexical_binders.values().any(|name|name==expected));
            if selection.id.named_owner().is_some(){assert!(selection.lexical_binders.values().all(|name|name=="C"),"a named initializer cannot borrow its own constructor/method parameters");}
        }
        let method_binder=environment.initializer_binders.iter().find(|binder|binder.owner_kind=="METHOD").unwrap().clone();
        let method_init=originals.iter().find(|init|init.body().statements.iter().any(|stmt|matches!(stmt,Stmt::VarDecl{ty:JavaType::Named{name,..},..}if name=="M"))).unwrap();
        let mut missing=(*environment).clone();missing.initializer_binders.retain(|row|row!=&method_binder);assert!(missing.join_initializer(&path,&parsed.original_syntax,method_init).is_none());
        let mut duplicate=(*environment).clone();duplicate.initializer_binders.push(method_binder.clone());assert!(duplicate.join_initializer(&path,&parsed.original_syntax,method_init).is_none());
        let mut reparented=(*environment).clone();let wrong_owner=reparented.initializer_binders.iter().find(|row|row.owner_kind=="CLASS").unwrap().owner_utf16;let row=reparented.initializer_binders.iter_mut().find(|row|**row==method_binder).unwrap();row.owner_utf16=wrong_owner;
        assert!(reparented.join_initializer(&path,&parsed.original_syntax,method_init).is_none(),"a copied binder identity with another owner anchor has no authority");
        let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
        let paths=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut parsed.program,source)],Some(crate::original_string_type_binding::OriginalTypeContextBinding{context:&context,units:&paths})).unwrap();
        // The owner query is only usable inside the actual resolver invocation;
        // run that real entry rather than constructing a permit or a header.
        crate::prepare_program_after_parse(&mut parsed.program,source);
        {let mut units=vec![&mut parsed.program];let catalog=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);catalog.normalize(units[0]);}
        let mut namespace=Program::default();crate::merge_program_context(&mut namespace,parsed.program.clone());
        transport::assert_raw_anonymous_query_sites(&namespace);
        let prepared=receipt.seal_prepared(&namespace,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared).unwrap();
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        let mut stale=namespace.clone();let mut changed=false;
        tree::mutate(&mut stale,&mut|init|if !changed&&init.original_initializer.as_ref().is_some_and(|id|id.anonymous_owner().is_some()){
            init.body_mut().statements.push(Stmt::Expr(Expr::Literal(Literal::Int(99))));changed=true;
        });assert!(changed);
        crate::prepare_program_after_parse(&mut stale,source);
        assert!(stale.initializer_type_context.is_none(),"known passes cannot recapture a stale anonymous body");
        let rejected=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&stale,crate::diagnostics::DiagnosticBag::new(),&symbols,&facts);
        assert!(rejected.diagnostics.has_errors(),"a copied current marker/ID cannot repair an altered anonymous body");
        let anonymous=raw_initializer_values(&namespace).into_iter().filter(|init|init.original_initializer.as_ref().is_some_and(|id|id.anonymous_owner().is_some())).collect::<Vec<_>>();
        let mut reparented=namespace.clone();
        tree::mutate(&mut reparented,&mut|init|{
            if init.original_initializer==anonymous[0].original_initializer{*init=anonymous[1].clone();}
            else if init.original_initializer==anonymous[1].original_initializer{*init=anonymous[0].clone();}
        });
        crate::prepare_program_after_parse(&mut reparented,source);
        assert!(reparented.initializer_type_context.is_none(),"same-universe initializer scopes cannot move between anonymous owners");
        let rejected=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&reparented,crate::diagnostics::DiagnosticBag::new(),&symbols,&facts);
        assert!(rejected.diagnostics.has_errors());
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,parsed.diagnostics,&symbols,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let bound=raw_initializer_values(&resolved.program);assert_eq!(bound.len(),4);
        assert!(bound.iter().all(|init|init.analysis_frame().original_type_context.is_none()));
        assert!(bound.iter().all(|init|init.original_initializer_context.is_some()));
        assert!(resolved.program.types.iter().all(|owner|owner.compiler_anonymous_origin.is_none()),"TYPE resolution grants no anonymous emission/backend readiness");
        let sibling="class UnprovedSibling { Object child=new Object(){ {String accepted=\"ok\";} Object rejected(Object value){return (String)value;} }; }";
        let sibling_path=root.join("UnprovedSibling.java");std::fs::write(&sibling_path,sibling).unwrap();let sibling_path=sibling_path.canonicalize().unwrap();
        let mut sibling_parsed=crate::parser::parse_java_source(sibling);
        let sibling_environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![sibling_path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned-sibling")}).unwrap());
        let sibling_context=sibling_environment.type_selection_context(&[(sibling_path.clone(),OriginalTypeUnitRole::Primary,&sibling_parsed)]).unwrap();
        let sibling_paths=[(Some(sibling_path.as_path()),OriginalTypeUnitRole::Primary)];
        let pending=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut sibling_parsed.program,sibling)],Some(crate::original_string_type_binding::OriginalTypeContextBinding{context:&sibling_context,units:&sibling_paths})).unwrap_err();
        assert!(pending.iter().any(|message|message.contains("anonymous String TYPE scope")),"a complete initializer never masks an unproved sibling method's TYPE use: {pending:?}");
        assert!(sibling_parsed.program.initializer_type_context.is_none());
        sibling_environment.validate_unchanged().unwrap();
        environment.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
    }
}
