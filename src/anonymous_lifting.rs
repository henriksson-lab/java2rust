//! Compiler-owned anonymous declarations. Their internal owner keys cannot be
//! written as Java identifiers and never enter the parsed source alias index.
use std::sync::Arc;
use std::collections::BTreeSet;
use crate::java_ir::*;
use crate::original_java_authority::{OriginalAnonymousClassId,OriginalDeclarationId,VerifiedAnonymousClass,VerifiedAnonymousClassContext};

mod lambda_frames;
mod retained_iterator;
#[cfg(test)]
mod lambda_contracts;
use lambda_frames::{BoundAnonymousLiftRoot,LambdaLiftFrame};

const WIRE_PREFIX:&str="\0anonymous:";
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct AnonymousLexicalStaticField {
    declaration:OriginalDeclarationId,
    owner_declaration:OriginalDeclarationId,
    owner:String,
    name:String,
    java_ty:JavaType,
    modifiers:Vec<Modifier>,
}
impl AnonymousLexicalStaticField {
    pub(crate) fn owner(&self)->&str{&self.owner}
    pub(crate) fn name(&self)->&str{&self.name}
    pub(crate) fn java_type(&self)->&JavaType{&self.java_ty}
    pub(crate) fn matches_current_declaration(&self,owner:&TypeDecl,field:&FieldDecl)->bool{
        owner.source_names.as_ref().is_some_and(|names|names.canonical==self.owner&&names.original_declaration.as_ref()==Some(&self.owner_declaration))
            &&field.original_type_use.as_ref().is_some_and(|id|id.declaration()==&self.declaration)
            &&field.name==self.name&&field.ty==self.java_ty&&field.modifiers==self.modifiers
    }
}
#[derive(Clone,Debug,PartialEq)]
pub struct AnonymousTypeOrigin {
    original:OriginalAnonymousClassId,
    verified:VerifiedAnonymousClass,
    universe:Arc<VerifiedAnonymousClassContext>,
    wire_owner:String,
    rust_owner:String,
    lexical_owner:String,
    methods:Vec<OriginalDeclarationId>,
    original_members:Arc<Vec<Member>>,
    interface:Option<String>,
    lexical_static_fields:Vec<AnonymousLexicalStaticField>,
    retained_iterator: Option<retained_iterator::RetainedIteratorReceipt>,
}
impl AnonymousTypeOrigin {
    pub fn original(&self)->&OriginalAnonymousClassId{&self.original}
    pub fn wire_owner(&self)->&str{&self.wire_owner}
    pub fn rust_owner(&self)->&str{&self.rust_owner}
    pub fn binary_name(&self)->&str{self.verified.binary_owner()}
    pub fn canonical_name(&self)->Option<&str>{None}
    pub fn simple_name(&self)->&str{""}
    pub(crate) fn lexical_owner(&self)->&str{&self.lexical_owner}
    pub(crate) fn lexical_static_fields(&self)->&[AnonymousLexicalStaticField]{&self.lexical_static_fields}
    pub(crate) fn lexical_static_field(&self,name:&str)->Option<&AnonymousLexicalStaticField>{self.lexical_static_fields.iter().find(|field|field.name==name)}
    pub(crate) fn equals_dispatch(&self)->Option<&crate::original_java_authority::VerifiedObjectEqualsDispatch>{self.verified.equals_dispatch()}
    pub(crate) fn hash_dispatch(&self)->Option<&crate::original_java_authority::VerifiedObjectHashDispatch>{self.verified.hash_dispatch()}
    pub(crate) fn retained_iterator_binder(&self) -> Option<&str> {
        Some(self.retained_iterator.as_ref()?.binder())
    }
    pub(crate) fn retained_enclosing_declaration(&self) -> Option<&OriginalDeclarationId> {
        Some(self.retained_iterator.as_ref()?.enclosing_declaration())
    }
    pub(crate) fn original_source_interface(&self) -> Option<&str> {
        self.interface.as_deref()
    }
    pub(crate) fn matches_retained_enclosing_type(&self, enclosing: &TypeDecl) -> bool {
        self.retained_iterator.as_ref().is_some_and(|receipt| receipt.matches_enclosing(enclosing))
    }

    pub(crate) fn matches_retained_iterator_factory(&self, factory: &MethodDecl) -> bool {
        let Some(receipt) = &self.retained_iterator else { return false; };
        let Some(allocation @ Expr::New { origin, .. }) = retained_iterator::returned_allocation(factory)
        else { return false; };
        crate::original_java_authority::VerifiedObjectEqualsContext::source_method_matches(
            receipt.enclosing_callable(), factory,
        ) && origin.ready_lifted(allocation) == Some(self)
    }

    pub(crate) fn stocks_retained_sorted_key_initializer(&self, field: &FieldDecl, initializer: &Expr) -> bool {
        let Some(retained) = &self.retained_iterator else { return false; };
        if !retained.matches_field_initializer(field, initializer) {
            return false;
        }
        let Some(declaration) = field.original_type_use.as_ref().map(|origin| origin.declaration())
        else { return false; };
        let Some(tree) = crate::native_checked_map_key_tree::operands(initializer) else { return false; };
        let (
            Expr::Call { origin: iterator, .. },
            Expr::New { origin: allocation, .. },
            Expr::Call { origin: key_view, .. },
        ) = (initializer, tree.allocation, tree.key_view) else { return false; };
        let (Some(iterator), Some(allocation), Some(key_view)) =
            (iterator.source_span(), allocation.source_span(), key_view.source_span())
        else { return false; };
        self.universe.anonymous_stock_sorted_key_initializer(
            &self.verified, declaration, iterator, allocation, key_view,
        )
    }

    pub(crate) fn stocks_retained_iterator_remove(&self, method: &MethodDecl, constructor: &Expr) -> bool {
        let Some(retained) = &self.retained_iterator else {
            return false;
        };
        let Some(declaration) = method.original_type_context.as_ref().and_then(|syntax| {
            syntax.named_declaration_at(method.span, "method_declaration")
        }) else { return false; };
        let Some(Block { statements }) = &method.body else { return false; };
        let [Stmt::Throw(value)] = statements.as_slice() else { return false; };
        let Expr::New { origin, args, qualifier: None, body: None, .. } = constructor else {
            return false;
        };
        args.is_empty() && retained.methods().contains(declaration)
            && crate::original_java_authority::exact_expr_image(value, constructor)
            && origin.source_span().is_some_and(|site| {
                self.universe.anonymous_stock_remove_constructor(&self.verified, declaration, site)
            })
    }
    /// Original declaration attribution only; actual current body/ABI and
    /// post-emission inventory are additional factory-publication gates.
    pub(crate) fn original_method(&self,method:&MethodDecl)->bool{
        self.methods.iter().any(|id|crate::original_java_authority::VerifiedObjectEqualsContext::source_method_matches(id,method))
    }
    /// A cloned origin/member ID is insufficient. Compare the complete body
    /// through only the resolver metadata erasures admitted by this slice.
    pub(crate) fn current_type_matches(&self,ty:&TypeDecl)->bool{
        if let Some(retained) = &self.retained_iterator {
            return retained.matches_current(ty, &self.wire_owner);
        }
        if ty.name!=self.wire_owner||ty.kind!=TypeKind::Class||ty.source_names.is_some()||!ty.type_params.is_empty()
            ||!ty.type_param_bounds.is_empty()||!ty.permits.is_empty()||ty.extends.is_some()||!ty.static_init_blocks.is_empty()
            ||ty.modifiers!=vec![Modifier::Private,Modifier::Static,Modifier::Final]
            ||ty.implements!=self.interface.iter().cloned().collect::<Vec<_>>(){return false;}
        let methods=ty.members.iter().filter_map(|m|if let Member::Method(f)=m{Some(f)}else{None}).collect::<Vec<_>>();
        if methods.len()!=self.original_members.len(){return false;}
        for (current,original) in methods.iter().zip(self.original_members.iter()){
            let Member::Method(original)=original else{return false};
            if !self.original_method(current)||normalized_method(current)!=normalized_method(original){return false;}
        }
        let others=ty.members.iter().filter(|m|!matches!(m,Member::Method(_))).collect::<Vec<_>>();
        matches!(others.as_slice(),[Member::Constructor(ctor)]if ctor.original_type_context.is_none()
            &&ctor.name==self.wire_owner&&ctor.params.is_empty()&&ctor.type_params.is_empty()
            &&ctor.type_param_bounds.is_empty()&&ctor.throws.is_empty()&&ctor.modifiers==vec![Modifier::Private]
            &&ctor.rust_name.as_deref()==Some("new")
            &&ctor.body.as_ref().is_some_and(|body|body.statements.is_empty()))
    }
}
fn exclude_resolution_metadata(value: &mut Expr) {
    match value {
        Expr::Call { resolved, .. } => *resolved = None,
        Expr::New { resolved, .. } => *resolved = None,
        _ => {}
    }
    walk_expr_children(value, &mut exclude_resolution_metadata);
}

fn normalized_method(method:&MethodDecl)->MethodDecl{
    fn block(value:&mut Block){for stmt in &mut value.statements{match stmt{
        Stmt::VarDecl{binding,initializer,..}=>{*binding=None;if let Some(e)=initializer{exclude_resolution_metadata(e);}},
        Stmt::Return(e)=>if let Some(e)=e{exclude_resolution_metadata(e);},Stmt::Expr(e)|Stmt::Throw(e)=>exclude_resolution_metadata(e),
        Stmt::Assign{target,value}=>{exclude_resolution_metadata(target);exclude_resolution_metadata(value);},
        Stmt::If{condition,then_block,else_block}=>{exclude_resolution_metadata(condition);block(then_block);if let Some(b)=else_block{block(b);}},
        Stmt::Block(b)=>block(b),_=>{},
    }}}
    let mut method=method.clone();method.rust_name=None;method.original_type_context=None;
    for param in &mut method.params{param.binding=None;}
    if let Some(body)=&mut method.body{block(body);}method
}

/// An internal IR name encoding, not a Java spelling/alias or native owner.
pub(crate) fn rust_owner_for_wire(name:&str)->Option<String>{
    let encoded=name.strip_prefix(WIRE_PREFIX)?;
    (!encoded.is_empty()&&encoded.bytes().all(|b|b.is_ascii_hexdigit()))
        .then(||format!("__JavaAnonymous_{encoded}"))
}
pub(crate) fn is_wire_owner(name:&str)->bool{rust_owner_for_wire(name).is_some()}
fn wire_names(binary:&str,reserved:&BTreeSet<String>)->(String,String){
    use std::fmt::Write;let mut encoded=String::new();
    for byte in binary.bytes(){write!(&mut encoded,"{byte:02x}").unwrap();}
    // Java binary names contain no NUL. The 00 delimiter and fixed-width
    // suffix preserve an injective internal encoding across all source sites.
    for suffix in 0u64.. {
        let wire=format!("{WIRE_PREFIX}{encoded}00{suffix:016x}");let rust=rust_owner_for_wire(&wire).unwrap();
        if !reserved.contains(&rust){return (wire,rust);}
    }
    unreachable!()
}

#[derive(Debug,Default)]
pub(crate) struct AnonymousLiftReport {pub lifted:usize,pub pending:usize}

/// Snapshot only disjoint stateless bodies in this first slice: no nested
/// allocation/lambda body can contain another snapshot subtree. Unsupported
/// constructions keep attribution only and cannot mint a Ready lift.
pub(crate) fn scope_a_snapshot_shape(members:&[Member])->bool{
    members.iter().all(|m|{
        let Member::Method(method)=m else{return false};
        let Some(body)=&method.body else{return false};let mut nested=false;
        crate::semantic_analysis::walk_block_exprs(body,&mut |expr|{
            nested|=matches!(expr,Expr::New{..}|Expr::Lambda{..});
        });!nested
    })
}

pub(crate) fn retained_iterator_snapshot_shape(members: &[Member]) -> bool {
    retained_iterator::snapshot_shape(members)
}

/// Run on original parsed units before ordinary normalization/resolution. A
/// missing owned universe leaves existing narrow modeled adapters untouched.
pub(crate) fn lift_stateless_anonymous(program:&mut Program,context:Option<&VerifiedAnonymousClassContext>)->AnonymousLiftReport{
    let Some(context)=context else{return AnonymousLiftReport::default()};
    let universe=Arc::new(context.clone());let original=program.clone();let mut report=AnonymousLiftReport::default();
    let mut interfaces=Vec::new();all_types(&original.types,&mut interfaces);
    for ty in &mut program.types {lift_type(ty,&interfaces,&[],&universe,None,&mut report);}
    report
}
/// Cross-unit discovery is one atomic preparation step, not a reusable alias
/// index. The receipt proves the complete current post-bind trees and texts;
/// the independent anonymous universe proves the original constructor sites.
/// Summary units participate in freshness but cannot authorize a source trait.
pub(crate) fn lift_stateless_anonymous_units(units:&mut[(&mut Program,&str,crate::original_java_authority::OriginalTypeUnitRole)],receipt:&crate::original_string_type_binding::OriginalTypeCensusReceipt,context:Option<&VerifiedAnonymousClassContext>)->Result<AnonymousLiftReport,String>{crate::original_java_authority::lift_initializer_anonymous(units,receipt,context)}
pub(crate) fn lift_stateless_anonymous_units_implementation(
    units: &mut [(&mut Program, &str, crate::original_java_authority::OriginalTypeUnitRole)],
    receipt: &crate::original_string_type_binding::OriginalTypeCensusReceipt,
    context: Option<&VerifiedAnonymousClassContext>,
) -> Result<AnonymousLiftReport, String> {
    let Some(context) = context else { return Ok(AnonymousLiftReport::default()); };
    let current = units.iter().map(|(program, source, _)| (&**program, *source)).collect::<Vec<_>>();
    if !receipt.matches_current_bound_units(&current) {
        return Err("anonymous interface lookup requires the complete current bound-unit census".into());
    }
    context.validate_original_sources(&current.iter().map(|(_, source)| *source).collect::<Vec<_>>())?;
    let eligible = units.iter().map(|(program, _, role)| (&**program, *role)).collect::<Vec<_>>();
    let namespace = exact_interface_namespace(&eligible)?;
    // This catalogue is already flat. Recursing into cloned enclosing
    // interfaces would count an original nested declaration twice.
    let interfaces = namespace.types.iter().collect::<Vec<_>>();
    let universe = Arc::new(context.clone());
    let bound_units=units.iter().map(|(program,source,role)|(&**program,*source,*role)).collect::<Vec<_>>();
    let bound_root = BoundAnonymousLiftRoot::checked(&bound_units, receipt)?;
    let mut report = AnonymousLiftReport::default();
    // All snapshots/catalogue checks precede mutation, while the exclusive
    // whole-census borrow prevents replacement of another original peer.
    for (program, _, role) in units {
        if *role == crate::original_java_authority::OriginalTypeUnitRole::Summary { continue; }
        for ty in &mut program.types {
            lift_type(ty, &interfaces, &[], &universe, Some(&bound_root), &mut report);
        }
    }
    Ok(report)
}

fn exact_interface_namespace(
    units: &[(&Program, crate::original_java_authority::OriginalTypeUnitRole)],
) -> Result<Program, String> {
    use std::collections::BTreeMap;
    let mut owners = BTreeMap::new();
    let mut namespace = Program::default();
    for (unit, (program, role)) in units.iter().enumerate() {
        let mut types = Vec::new();
        all_types(&program.types, &mut types);
        for (position, ty) in types.into_iter().enumerate() {
            let names = ty.source_names.as_ref().ok_or("anonymous peer lacks original source names")?;
            let declaration = names.original_declaration.as_ref().ok_or("anonymous peer lacks original declaration identity")?;
            for owner in [&names.canonical, &names.binary] {
                if let Some(previous) = owners.insert(owner.clone(), (unit, position, declaration.clone())) {
                    if previous != (unit, position, declaration.clone()) {
                        return Err(format!("anonymous interface census has duplicate original owner: {owner}"));
                    }
                }
            }
            if *role != crate::original_java_authority::OriginalTypeUnitRole::Summary
                && ty.kind == TypeKind::Interface {
                // Keep the entire declaration. interface_for still checks the
                // selected SOURCE descriptor, arity, bases and method bodies.
                namespace.types.push(ty.clone());
            }
        }
    }
    Ok(namespace)
}
fn all_types<'a>(types:&'a [TypeDecl],out:&mut Vec<&'a TypeDecl>){for ty in types{out.push(ty);for m in &ty.members{if let Member::Type(child)=m{all_types(std::slice::from_ref(child),out);}}}}
fn interface_for<'a>(types:&[&'a TypeDecl],descriptor:&str)->Option<&'a TypeDecl>{
    let rest=descriptor.strip_prefix("DECLARED[")?;let(owner,tail)=rest.split_once(';')?;
    if tail!="module=;origin=SOURCE;args=[]]"{return None;}
    let mut matches=types.iter().copied().filter(|ty|ty.kind==TypeKind::Interface&&ty.source_names.as_ref().is_some_and(|n|n.canonical==owner||n.binary==owner));
    let ty=matches.next()?;if matches.next().is_some()||!ty.type_params.is_empty()||!ty.extends.is_none()||!ty.implements.is_empty(){return None;}
    ty.members.iter().all(|m|matches!(m,Member::Method(f)if f.body.is_none()&&f.type_params.is_empty())).then_some(ty)
}
fn stateless_members(members:&[Member],outer_bindings:&BTreeSet<String>,frames:&[&TypeDecl],verified:&VerifiedAnonymousClass)->Option<Vec<OriginalDeclarationId>>{
    let methods=members.iter().map(|m|if let Member::Method(f)=m{Some(f)}else{None}).collect::<Option<Vec<_>>>()?;
    let mut origins=Vec::new();
    for method in methods{
        if method.modifiers.contains(&Modifier::Static)||!method.type_params.is_empty()
            ||!matches!(method.return_type,JavaType::Primitive(_)|JavaType::Void){return None;}
        let origin=method.original_type_context.as_ref()?.named_declaration_at(method.span,"method_declaration")?.clone();
        let native_equals=matches!(verified.equals_dispatch(),Some(crate::original_java_authority::VerifiedObjectEqualsDispatch::Source{declaration})if declaration==&origin);
        if method.params.iter().any(|p|!matches!(p.ty,JavaType::Primitive(_)))&&!native_equals{return None;}
        let mut bound=method.params.iter().flat_map(|p|[(p.name.clone(),p.ty.clone()),(p.source_name.clone(),p.ty.clone())]).collect::<std::collections::BTreeMap<_,_>>();
        if !stateless_block(method.body.as_ref()?,&mut bound,outer_bindings,frames){return None;}
        origins.push(origin);
    }
    Some(origins)
}
fn static_lexical_field<'a>(name:&str,frames:&[&'a TypeDecl])->Option<(&'a TypeDecl,&'a FieldDecl)>{
    for ty in frames.iter().rev(){
        let fields=ty.members.iter().filter_map(|m|if let Member::Field(f)=m{Some(f)}else{None}).filter(|f|f.name==name).collect::<Vec<_>>();
        if !fields.is_empty(){return (fields.len()==1&&fields[0].modifiers.contains(&Modifier::Static)
            &&matches!(fields[0].ty,JavaType::Primitive(_))).then(||(*ty,fields[0]));}
        if ty.extends.is_some()||!ty.implements.is_empty(){return None;}
    }
    None
}
fn static_lexical_field_type(name:&str,frames:&[&TypeDecl])->Option<JavaType>{static_lexical_field(name,frames).map(|(_,field)|field.ty.clone())}

/// Close only the free primitive-static names already admitted by the body
/// checker. Lexical local/parameter/block bindings remain local; no enclosing
/// instance capture or unknown hierarchy is turned into a static reference.
fn collect_lexical_static_fields(members:&[Member],frames:&[&TypeDecl])->Option<Vec<AnonymousLexicalStaticField>>{
    use std::collections::{BTreeMap,BTreeSet};
    fn expr(value:&Expr,bound:&BTreeSet<String>,frames:&[&TypeDecl],fields:&mut BTreeMap<String,AnonymousLexicalStaticField>)->Option<()>{
        if let Expr::Var(name, _)=value {
            if !bound.contains(name) {
                let(owner,field)=static_lexical_field(name,frames)?;
                let names=owner.source_names.as_ref()?;
                let receipt=AnonymousLexicalStaticField{declaration:field.original_type_use.as_ref()?.declaration().clone(),owner_declaration:names.original_declaration.clone()?,owner:names.canonical.clone(),name:field.name.clone(),java_ty:field.ty.clone(),modifiers:field.modifiers.clone()};
                if fields.get(name).is_some_and(|old|old!=&receipt){return None;}
                fields.insert(name.clone(),receipt);
            }
            return Some(());
        }
        match value {
            Expr::Literal(_)=>Some(()),
            Expr::Unary{expr:value,..}=>expr(value,bound,frames,fields),
            Expr::Binary{left,right,..}=>{expr(left,bound,frames,fields)?;expr(right,bound,frames,fields)},
            Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{expr(condition,bound,frames,fields)?;expr(then_expr,bound,frames,fields)?;expr(else_expr,bound,frames,fields)},
            _=>None,
        }
    }
    fn block(value:&Block,bound:&mut BTreeSet<String>,frames:&[&TypeDecl],fields:&mut BTreeMap<String,AnonymousLexicalStaticField>)->Option<()>{
        for statement in &value.statements {match statement {
            Stmt::Return(value)=>if let Some(value)=value{expr(value,bound,frames,fields)?;},
            Stmt::Expr(value)=>expr(value,bound,frames,fields)?,
            Stmt::Assign{target,value}=>{expr(target,bound,frames,fields)?;expr(value,bound,frames,fields)?;},
            Stmt::VarDecl{name,source_name,initializer,..}=>{if let Some(value)=initializer{expr(value,bound,frames,fields)?;}bound.insert(name.clone());bound.insert(source_name.clone());},
            Stmt::Block(value)=>block(value,&mut bound.clone(),frames,fields)?,
            Stmt::If{condition,then_block,else_block}=>{expr(condition,bound,frames,fields)?;block(then_block,&mut bound.clone(),frames,fields)?;if let Some(value)=else_block{block(value,&mut bound.clone(),frames,fields)?;}},
            _=>return None,
        }}Some(())
    }
    let mut fields=BTreeMap::new();
    for member in members {
        let Member::Method(method)=member else{return None};
        let mut bound=method.params.iter().flat_map(|p|[p.name.clone(),p.source_name.clone()]).collect();
        block(method.body.as_ref()?,&mut bound,frames,&mut fields)?;
    }
    Some(fields.into_values().collect())
}
fn null_comparison(expr:&Expr)->bool{matches!(expr,Expr::Binary{op:BinaryOp::Eq|BinaryOp::Ne,left,right}
    if matches!(left.as_ref(),Expr::Literal(Literal::Null))||matches!(right.as_ref(),Expr::Literal(Literal::Null)))}
fn primitive_value(expr:&Expr,bound:&std::collections::BTreeMap<String,JavaType>,frames:&[&TypeDecl])->bool{
    match expr{
        Expr::Literal(Literal::Bool(_)|Literal::Int(_)|Literal::Long(_)|Literal::Float(_)|Literal::Double(_)|Literal::Char(_)|Literal::CharUtf16(_))=>true,
        Expr::Var(name, _)=>bound.get(name).cloned().or_else(||static_lexical_field_type(name,frames)).is_some_and(|t|matches!(t,JavaType::Primitive(_))),
        Expr::Unary{expr,..}=>primitive_value(expr,bound,frames),
        Expr::Binary{left,right,..}=>null_comparison(expr)||(primitive_value(left,bound,frames)&&primitive_value(right,bound,frames)),
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>[condition.as_ref(),then_expr.as_ref(),else_expr.as_ref()].into_iter().all(|e|primitive_value(e,bound,frames)),
        _=>false,
    }
}
fn stateless_expr(expr:&Expr,bound:&std::collections::BTreeMap<String,JavaType>,outer:&BTreeSet<String>,frames:&[&TypeDecl])->bool{
    match expr{
        Expr::Literal(_)=>true,
        Expr::Var(name, _)=>bound.contains_key(name)||(!outer.contains(name)&&static_lexical_field_type(name,frames).is_some()),
        Expr::Binary{left,right,..}=>stateless_expr(left,bound,outer,frames)&&stateless_expr(right,bound,outer,frames)
            &&(null_comparison(expr)||(primitive_value(left,bound,frames)&&primitive_value(right,bound,frames))),
        Expr::Unary{expr,..}=>stateless_expr(expr,bound,outer,frames)&&primitive_value(expr,bound,frames),
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>[condition.as_ref(),then_expr.as_ref(),else_expr.as_ref()].into_iter().all(|e|stateless_expr(e,bound,outer,frames)&&primitive_value(e,bound,frames)),
        // Reference casts, arbitrary receiver calls and reference copying need
        // their own operation/header receipts; no broad positive admission is
        // inferred merely from a primitive return or absence of captures.
        _=>false,
    }
}
fn stateless_block(block:&Block,bound:&mut std::collections::BTreeMap<String,JavaType>,outer:&BTreeSet<String>,frames:&[&TypeDecl])->bool{
    for stmt in &block.statements{
        let good=match stmt{
            Stmt::Return(value)=>value.as_ref().is_none_or(|e|stateless_expr(e,bound,outer,frames)&&primitive_value(e,bound,frames)),
            Stmt::Expr(expr)=>stateless_expr(expr,bound,outer,frames)&&primitive_value(expr,bound,frames),
            Stmt::Assign{target,value}=>stateless_expr(target,bound,outer,frames)&&stateless_expr(value,bound,outer,frames)&&primitive_value(target,bound,frames)&&primitive_value(value,bound,frames),
            Stmt::VarDecl{name,source_name,ty,initializer,..}=>{
                if !matches!(ty,JavaType::Primitive(_))||initializer.as_ref().is_some_and(|e|!stateless_expr(e,bound,outer,frames)||!primitive_value(e,bound,frames)){return false;}
                bound.insert(name.clone(),ty.clone());bound.insert(source_name.clone(),ty.clone());true
            },
            Stmt::Block(b)=>stateless_block(b,&mut bound.clone(),outer,frames),
            Stmt::If{condition,then_block,else_block}=>stateless_expr(condition,bound,outer,frames)&&primitive_value(condition,bound,frames)
                &&stateless_block(then_block,&mut bound.clone(),outer,frames)
                &&else_block.as_ref().is_none_or(|b|stateless_block(b,&mut bound.clone(),outer,frames)),
            _=>false,
        };if !good{return false;}
    }true
}
fn lift_expression(expr:&mut Expr,interfaces:&[&TypeDecl],frames:&[&TypeDecl],static_context:bool,outer:&BTreeSet<String>,universe:&Arc<VerifiedAnonymousClassContext>,lambda_frame:Option<&LambdaLiftFrame<'_,'_>>,out:&mut Vec<TypeDecl>,report:&mut AnonymousLiftReport){
    if matches!(expr,Expr::Lambda{..}) {
        // Only the checked whole-bound-unit entry can derive this child frame.
        // Snapshot before the first child rewrite; lambda does not introduce this.
        let Some(child)=lambda_frame.and_then(|frame|frame.enter_lambda(expr)) else{return;};
        let Expr::Lambda{params,body, ..}=expr else{unreachable!()};
        let mut names=outer.clone();
        for param in params {names.insert(param.name.clone());names.insert(param.source_name.clone());}
        match body {
            LambdaBody::Expr(value)=>lift_expression(value,interfaces,frames,static_context,&names,universe,Some(&child),out,report),
            LambdaBody::Block(body)=>{collect_bindings(body,&mut names);walk_block_exprs(body,&mut |expr|
                lift_expression(expr,interfaces,frames,static_context,&names,universe,Some(&child),out,report));},
        }
        return;
    }
    if let Expr::New{body:Some(_),..}=expr{
        let candidate=(||{
            if !static_context{return None;}
            let Expr::New{origin,qualifier,args,body:Some(members),..}= &*expr else{return None};
            if qualifier.is_some()||!args.is_empty()||!origin.matches_parsed_structure(expr){return None;}
            let verified=universe.class_for_new(expr)?.clone();
            let interface=if verified.base_descriptor()=="DECLARED[java.lang.Object;module=java.base;origin=CLASS;args=[]]"{None}else{Some(interface_for(interfaces,verified.base_descriptor())?)};
            let methods=stateless_members(members,outer,frames,&verified)?;
            let lexical_static_fields=collect_lexical_static_fields(members,frames)?;
            if let Some(interface)=interface{
                for member in &interface.members{let Member::Method(required)=member else{return None};
                    if !members.iter().any(|m|matches!(m,Member::Method(m)if m.name==required.name&&m.params.iter().map(|p|&p.ty).eq(required.params.iter().map(|p|&p.ty)))){return None;}
                }
            }
            let original=origin.anonymous_class()?.clone();
            if lambda_frame.is_some_and(|frame|!frame.permits_site(&original)){return None;}
            let(wire_owner,rust_owner)=wire_names(verified.binary_owner(),universe.reserved_rust_names());
            let lexical_owner=frames.last()?.source_names.as_ref()?.canonical.clone();let interface=interface.map(|i|i.source_names.as_ref().unwrap().canonical.clone());
            let original_members=origin.original_members()?;
            let origin=Arc::new(AnonymousTypeOrigin{original,verified,universe:universe.clone(),wire_owner:wire_owner.clone(),rust_owner,lexical_owner,methods,original_members,interface:interface.clone(),lexical_static_fields,retained_iterator:None});
            let mut lifted=TypeDecl{kind:TypeKind::Class,name:wire_owner.clone(),source_names:None,original_declaration:None,compiler_anonymous_origin:Some(origin.clone()),type_params:Vec::new(),type_param_bounds:Vec::new(),modifiers:vec![Modifier::Private,Modifier::Static,Modifier::Final],extends:None,implements:interface.into_iter().collect(),permits:Vec::new(),members:members.clone(),static_init_blocks:Vec::new(),span:crate::diagnostics::Span::default()};
            lifted.members.push(Member::Constructor(ConstructorDecl{original_type_context:None,name:wire_owner.clone(),rust_name:Some("new".into()),type_params:Vec::new(),type_param_bounds:Vec::new(),params:Vec::new(),throws:Vec::new(),modifiers:vec![Modifier::Private],body:Some(Block{statements:Vec::new()}),span:crate::diagnostics::Span::default()}));
            Some((origin,lifted,wire_owner))
        })();
        if let Some((origin,lifted,wire_owner))=candidate{
            let Expr::New{origin:site,ty,body,resolved,..}=expr else{unreachable!()};
            site.mark_lifted(origin);*ty=JavaType::Named{name:wire_owner,args:Vec::new()};*body=None;*resolved=None;out.push(lifted);report.lifted+=1;
        }else{report.pending+=1;}
        // Do not rewrite a pending anonymous body out from under an existing
        // complete-body modeled adapter. Arguments belong to the outer frame.
        if let Expr::New{qualifier,args,..}=expr{if let Some(q)=qualifier{lift_expression(q,interfaces,frames,static_context,outer,universe,lambda_frame,out,report);}for a in args{lift_expression(a,interfaces,frames,static_context,outer,universe,lambda_frame,out,report);}}
        return;
    }
    walk_expr_children(expr,&mut |e|lift_expression(e,interfaces,frames,static_context,outer,universe,lambda_frame,out,report));
}

fn lift_retained_iterator_return(
    owner: &TypeDecl,
    method: &mut MethodDecl,
    universe: &Arc<VerifiedAnonymousClassContext>,
) -> Option<TypeDecl> {
    let expression = retained_iterator::returned_allocation(method)?;
    let verified = universe.class_for_new(expression)?.clone();
    let retained = retained_iterator::RetainedIteratorReceipt::prepare(
        owner, method, expression, &verified,
    )?;
    let Expr::New { origin: source_site, .. } = expression else {
        return None;
    };
    let (wire_owner, rust_owner) = wire_names(verified.binary_owner(), universe.reserved_rust_names());
    let origin = Arc::new(AnonymousTypeOrigin {
        original: verified.original().clone(),
        verified,
        universe: universe.clone(),
        wire_owner: wire_owner.clone(),
        rust_owner,
        lexical_owner: owner.source_names.as_ref()?.canonical.clone(),
        methods: retained.methods().to_vec(),
        original_members: source_site.original_members()?,
        interface: None,
        lexical_static_fields: Vec::new(),
        retained_iterator: Some(retained),
    });
    let child = origin.retained_iterator.as_ref()?
        .build_lifted_type(&wire_owner, origin.clone());
    let allocation = match method.body.as_mut()?.statements.first_mut()? {
        Stmt::Return(Some(allocation)) | Stmt::VarDecl { initializer: Some(allocation), .. } => allocation,
        _ => return None,
    };
    let Expr::New { origin: site, ty, body, resolved, .. } = allocation
    else {
        return None;
    };
    site.mark_lifted(origin);
    *ty = JavaType::Named { name: wire_owner, args: Vec::new() };
    *body = None;
    *resolved = None;
    Some(child)
}

fn lift_type(ty:&mut TypeDecl,interfaces:&[&TypeDecl],outer_frames:&[&TypeDecl],universe:&Arc<VerifiedAnonymousClassContext>,bound_root:Option<&BoundAnonymousLiftRoot<'_>>,report:&mut AnonymousLiftReport){
    if ty.compiler_anonymous_origin.is_some(){return;}
    let original=ty.clone();let mut frames=outer_frames.to_vec();frames.push(&original);let mut generated=Vec::new();
    for member in &mut ty.members{
        let member_frame=bound_root.and_then(|root|root.member_frame(&original,member));
        match member{
        Member::Type(child)=>lift_type(child,interfaces,&frames,universe,bound_root,report),
        Member::Method(method)=> {
            if member_frame.is_some()
                && bound_root.is_some_and(|root| root.admits_retained_anonymous(universe))
                && let Some(child) = lift_retained_iterator_return(&original, method, universe)
            {
                generated.push(child);
                report.lifted += 1;
                continue;
            }
            if let Some(body)=&mut method.body{
            let mut names=method.params.iter().flat_map(|p|[p.name.clone(),p.source_name.clone()]).collect::<BTreeSet<_>>();collect_bindings(body,&mut names);
            walk_block_exprs(body,&mut |expr|lift_expression(expr,interfaces,&frames,method.modifiers.contains(&Modifier::Static)&&method.type_params.is_empty(),&names,universe,member_frame.as_ref(),&mut generated,report));
            }
        },
        Member::Field(field)=>if let Some(expr)=&mut field.initializer{lift_expression(expr,interfaces,&frames,field.modifiers.contains(&Modifier::Static),&BTreeSet::new(),universe,member_frame.as_ref(),&mut generated,report);},
        _=>{},
    }}
    ty.members.extend(generated.into_iter().map(Member::Type));
}

fn collect_bindings(block:&Block,out:&mut BTreeSet<String>){
    // This first stateless slice deliberately over-approximates callable
    // bindings. It may leave a valid no-capture body Pending, but cannot use
    // an enclosing static field in place of a shadowing captured declaration.
    crate::semantic_analysis::walk_block_exprs(block,&mut |expr|{
        if let Expr::InstanceOf{binding:Some(name),..}=expr{out.insert(name.clone());}
    });
    for stmt in &block.statements{match stmt{
        Stmt::VarDecl{name,source_name,..}=>{out.insert(name.clone());out.insert(source_name.clone());},
        Stmt::If{then_block,else_block,..}=>{collect_bindings(then_block,out);if let Some(b)=else_block{collect_bindings(b,out);}},
        Stmt::Block(b)|Stmt::While{body:b,..}|Stmt::DoWhile{body:b,..}|Stmt::LabeledBlock{body:b,..}=>collect_bindings(b,out),
        Stmt::For{init,body,..}=>{collect_bindings(&Block{statements:init.clone()},out);collect_bindings(body,out);},
        Stmt::EnhancedFor{var_name,source_var_name,body,..}=>{out.insert(var_name.clone());out.insert(source_var_name.clone());collect_bindings(body,out);},
        Stmt::Try{resources,body,catches,finally_block}=>{collect_bindings(&Block{statements:resources.clone()},out);collect_bindings(body,out);for c in catches{out.insert(c.name.clone());out.insert(c.source_name.clone());collect_bindings(&c.body,out);}if let Some(b)=finally_block{collect_bindings(b,out);}},
        Stmt::Switch{cases,..}=>for c in cases{collect_bindings(&Block{statements:c.statements.clone()},out);},
        _=>{},
    }}
}
fn walk_block_exprs(block:&mut Block,visit:&mut impl FnMut(&mut Expr)){for stmt in &mut block.statements{match stmt{
    Stmt::VarDecl{initializer,..}|Stmt::Return(initializer)=>if let Some(v)=initializer{visit(v)},
    Stmt::Expr(v)|Stmt::Throw(v)=>visit(v),Stmt::Assign{target,value}=>{visit(target);visit(value);},
    Stmt::If{condition,then_block,else_block}=>{visit(condition);walk_block_exprs(then_block,visit);if let Some(b)=else_block{walk_block_exprs(b,visit);}},
    Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{visit(condition);walk_block_exprs(body,visit);},
    Stmt::For{init,condition,update,body,..}=>{let mut initial=Block{statements:std::mem::take(init)};walk_block_exprs(&mut initial,visit);*init=initial.statements;if let Some(v)=condition{visit(v);}for v in update{visit(v);}walk_block_exprs(body,visit);},
    Stmt::EnhancedFor{iterable,body,..}=>{visit(iterable);walk_block_exprs(body,visit);},
    Stmt::Try{resources,body,catches,finally_block}=>{let mut initial=Block{statements:std::mem::take(resources)};walk_block_exprs(&mut initial,visit);*resources=initial.statements;walk_block_exprs(body,visit);for c in catches{walk_block_exprs(&mut c.body,visit);}if let Some(b)=finally_block{walk_block_exprs(b,visit);}},
    Stmt::Block(b)|Stmt::LabeledBlock{body:b,..}=>walk_block_exprs(b,visit),
    Stmt::Switch{selector,cases}=>{visit(selector);for c in cases{for label in &mut c.labels{if let SwitchLabel::Expr(v)=label{visit(v);}}let mut b=Block{statements:std::mem::take(&mut c.statements)};walk_block_exprs(&mut b,visit);c.statements=b.statements;}},
    Stmt::ConstructorInvocation{args,..}=>for v in args{visit(v);},
    Stmt::LocalType(_)|Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
}}}
fn walk_expr_children(expr:&mut Expr,visit:&mut impl FnMut(&mut Expr)){match expr{
    Expr::FieldAccess(v,_, _)|Expr::Unary{expr:v,..}|Expr::Cast{expr:v,..}|Expr::InstanceOf{expr:v,..}=>visit(v),
    Expr::Binary{left,right,..}|Expr::ArrayAccess(left,right)=>{visit(left);visit(right);},
    Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{visit(condition);visit(then_expr);visit(else_expr);},
    Expr::Call{receiver,args,..}|Expr::New{qualifier:receiver,args,body:None,..}=>{if let Some(r)=receiver{visit(r);}for a in args{visit(a);}},
    Expr::ArrayCreation{dimensions,initializer,..}=>{for d in dimensions{visit(d);}if let Some(a)=initializer{for e in a{visit(e);}}},
    Expr::ArrayInitializer(a)=>for e in a{visit(e);},
    Expr::Switch{selector,cases}=>{visit(selector);for c in cases{for l in &mut c.labels{if let SwitchLabel::Expr(e)=l{visit(e);}}visit(&mut c.value);}},
    // Lambdas/local/anonymous bodies retain their own original callable scope.
    _=>{},
}}

#[cfg(test)]mod anonymous_lift_contracts{
    use super::*;
    use crate::original_java_authority::{VerifiedOriginalEnvironment,OwnedOriginalAnalysisRequest,OriginalEncoding};
    fn owned(source:&str)->(std::path::PathBuf,Arc<VerifiedOriginalEnvironment>,crate::parser::ParsedProgram,VerifiedAnonymousClassContext){
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let root=std::env::temp_dir().join(format!("java2rust-anonymous-lift-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&root).unwrap();
        let file=root.join(format!("{}.java",parsed.program.types[0].name));std::fs::write(&file,source).unwrap();
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let context=environment.anonymous_class_context(&[(file,&parsed)]).unwrap();(root,environment,parsed,context)
    }
    fn lifted_types(program:&Program)->Vec<&TypeDecl>{let mut types=Vec::new();all_types(&program.types,&mut types);let lifted=types.into_iter().filter(|t|t.compiler_anonymous_origin.is_some()).collect::<Vec<_>>();assert!(lifted.iter().all(|t|t.original_declaration.is_none()),"compiler anonymous carrier must not acquire a parsed named/local declaration ID");lifted}
    #[test]fn anonymous_lift_original_two_have_compiler_owner_and_original_members(){
        for source in [include_str!("../tests/fixtures/AnonymousObjectEqualsProbe.java"),include_str!("../tests/fixtures/AnonymousInterfaceEqualsProbe.java")]{
            let(root,_env,mut parsed,context)=owned(source);let report=lift_stateless_anonymous(&mut parsed.program,Some(&context));assert_eq!(report.lifted,1,"{report:?}");
            let types=lifted_types(&parsed.program);let ty=types[0];let origin=ty.compiler_anonymous_origin.as_ref().unwrap();
            assert!(ty.source_names.is_none());assert_eq!(origin.canonical_name(),None);assert_eq!(origin.simple_name(),"");assert!(origin.binary_name().contains('$'));
            let methods=ty.members.iter().filter_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).collect::<Vec<_>>();assert_eq!(methods.len(),origin.methods.len());assert!(methods.iter().all(|m|origin.original_method(m)));
            assert!(origin.current_type_matches(ty));let mut changed=(*ty).clone();let method=changed.members.iter_mut().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();method.body=Some(Block{statements:Vec::new()});assert!(!origin.current_type_matches(&changed),"cloned origin cannot endorse a substituted current body");
            let mut changed=(*ty).clone();changed.modifiers.push(Modifier::Abstract);assert!(!origin.current_type_matches(&changed),"cloned origin cannot change allocation layout");
            let mut changed=(*ty).clone();let ctor=changed.members.iter_mut().find_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).unwrap();ctor.throws.push(JavaType::Named{name:"IOException".into(),args:Vec::new()});assert!(!origin.current_type_matches(&changed),"cloned origin cannot change constructor completion ABI");
            let aliases=crate::resolve::source_type_identity_aliases(&parsed.program);for forbidden in [origin.wire_owner(),origin.binary_name(),origin.rust_owner()]{assert!(!aliases.aliases.contains_key(forbidden),"no fake named Java alias {forbidden:?}");}
            let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&parsed.program);assert!(emission.contains_declaration(ty));assert_eq!(emission.rust_owner(origin.wire_owner()),Some(origin.rust_owner()));assert!(emission.rust_owner(origin.binary_name()).is_none());
            let mut count=0;crate::semantic_analysis::walk_program_exprs(&parsed.program,&mut |e|{if matches!(crate::call_plan::NewConstructionKind::for_expression(e),crate::call_plan::NewConstructionKind::Lifted{..}){count+=1;}});assert_eq!(count,1);
            let resolved=crate::resolve::resolve_program(&parsed.program,crate::diagnostics::DiagnosticBag::new());
            for current in lifted_types(&resolved.program){assert!(current.compiler_anonymous_origin.as_ref().unwrap().current_type_matches(current),"resolver metadata cannot change the derived method body: current={current:#?}, original={:#?}",current.compiler_anonymous_origin.as_ref().unwrap().original_members);}
            let definition=crate::rust_ir::RustItem::Raw(format!("pub struct {} {{}}",origin.rust_owner()));
            let good=crate::rust_ir::RustFile{items:vec![definition.clone()]};assert!(emitted_namespace_conflicts(&good,&parsed.program).is_empty());
            let collision=crate::rust_ir::RustFile{items:vec![definition.clone(),definition]};assert_eq!(emitted_namespace_conflicts(&collision,&parsed.program),vec![origin.rust_owner().to_owned()]);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]fn anonymous_lift_original_two_emit_actual_factory_and_companion(){
        for source in [include_str!("../tests/fixtures/AnonymousObjectEqualsProbe.java"),include_str!("../tests/fixtures/AnonymousInterfaceEqualsProbe.java")]{
            let(root,env,parsed,context)=owned(source);let file=root.join(format!("{}.java",parsed.program.types[0].name));
            let mut facts=crate::facts::FactSet::default();facts.java_string_identity_representation=true;
            facts.original_anonymous_class_context=Some(context);facts.original_object_equals_context=Some(env.object_equals_context(&[(file.clone(),&parsed)]).unwrap());facts.original_raw_collection_context=Some(env.raw_collection_context(&[(file,&parsed)]).unwrap());
            let output=crate::translate_source_with_facts(source,&facts);std::fs::write(root.join("generated.rs"),&output.rust).unwrap();
            assert!(!output.diagnostics.has_errors(),"evidence {}: {:?}",root.display(),output.diagnostics);
            assert!(output.rust.contains("impl JavaAnonymousOriginalReference for"),"actual emitted original-header factory missing; evidence {}",root.display());
            assert!(output.rust.contains("fn equals_with_outer("),"actual solved canonical companion missing; evidence {}",root.display());
            let carrier=lifted_types(&{
                let mut program=parsed.program.clone();lift_stateless_anonymous(&mut program,facts.original_anonymous_class_context.as_ref());program
            }).into_iter().map(|ty|ty.compiler_anonymous_origin.as_ref().unwrap().rust_owner().to_owned()).collect::<Vec<_>>();
            assert_eq!(carrier.len(),1);
            assert!(output.rust.contains(&format!("std::rc::Rc::new({}::new())",carrier[0])),"construction must create the solved owning header before erasure/upcast; evidence {}",root.display());
            if source.contains("interface Read") {assert!(output.rust.contains("Box::new(JavaAnonymousOriginalReference::java_anonymous_original_reference(self))"),"Read clone_any must retain the actual factory's full original header; evidence {}",root.display());}
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]fn anonymous_lift_original_site_alone_cannot_endorse_substituted_base_or_body(){
        let source="class A {static Object make(){return new Object(){public boolean equals(Object other){return other==null;}};}}";
        let(root,_env,parsed,context)=owned(source);
        for change_base in [true,false]{
            let mut program=parsed.program.clone();let Member::Method(method)=&mut program.types[0].members[0]else{panic!()};let Stmt::Return(Some(expr))=&mut method.body.as_mut().unwrap().statements[0]else{panic!()};
            assert!(context.class_for_new(expr).is_some());
            if change_base{let Expr::New{ty,..}=expr else{panic!()};*ty=JavaType::String;}else{let Expr::New{body:Some(body),..}=expr else{panic!()};let Member::Method(method)=&mut body[0]else{panic!()};method.body=Some(Block{statements:vec![Stmt::Return(Some(Expr::Literal(Literal::Bool(false))))]});}
            assert!(context.class_for_new(expr).is_some(),"site attribution deliberately remains independent");let report=lift_stateless_anonymous(&mut program,Some(&context));assert_eq!(report.lifted,0);assert_eq!(report.pending,1);assert!(lifted_types(&program).is_empty());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_fresh_symbol_avoids_real_source_type_and_preserves_sites(){
        let(_,collision)=wire_names("Collision$1",&BTreeSet::new());let source=format!("class Collision {{static Object first(){{return new Object(){{}};}}static Object second(){{return new Object(){{}};}}}}class {collision} {{}}");
        let(root,_env,mut parsed,context)=owned(&source);let report=lift_stateless_anonymous(&mut parsed.program,Some(&context));assert_eq!(report.lifted,2);let types=lifted_types(&parsed.program);let first=types[0].compiler_anonymous_origin.as_ref().unwrap();let second=types[1].compiler_anonymous_origin.as_ref().unwrap();assert_ne!(first.rust_owner(),collision);assert_ne!(first.rust_owner(),second.rust_owner());assert_ne!(first.binary_name(),second.binary_name());assert_ne!(first.original(),second.original());assert!(parsed.program.types.iter().any(|t|t.name==collision&&t.compiler_anonymous_origin.is_none()));std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_captures_state_source_super_and_generics_stay_pending(){
        let source="class A {static int x;static class Base{Base(int x){}}static Object capture(int x){return new Object(){int get(){return x;}};}static Object state(){return new Object(){int value;};}static Base parent(){return new Base(1){};}static <T> Object generic(){return new Object(){};}}";
        let(root,_env,mut parsed,context)=owned(source);let report=lift_stateless_anonymous(&mut parsed.program,Some(&context));assert_eq!(report.lifted,0);assert_eq!(report.pending,4);assert!(lifted_types(&parsed.program).is_empty());std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_reference_operations_do_not_gain_scalar_return_admission(){
        let source="class A {static Object callback(){return new Object(){public boolean equals(Object other){return other.equals(null);}};}static Object identity(){return new Object(){public boolean equals(Object other){return other==other;}};}static Object copied(){return new Object(){public boolean equals(Object other){Object copy=other;return copy==null;}};}}";
        let(root,_env,mut parsed,context)=owned(source);let report=lift_stateless_anonymous(&mut parsed.program,Some(&context));assert_eq!(report.lifted,0);assert_eq!(report.pending,3);std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_static_field_receipts_keep_nested_owner_type_and_shadow_scopes(){
        let source="class ScopeProbe {static class First {static int calls;static Object make(){return new Object(){public boolean equals(Object other){{int calls=40;calls++;}calls++;return other==null;}};}}static class Second {static long calls;static Object make(){return new Object(){public boolean equals(Object other){calls++;return other==null;}};}}}";
        let(root,_env,mut parsed,context)=owned(source);assert_eq!(lift_stateless_anonymous(&mut parsed.program,Some(&context)).lifted,2);
        let mut types=Vec::new();all_types(&parsed.program.types,&mut types);
        for ty in lifted_types(&parsed.program){
            let origin=ty.compiler_anonymous_origin.as_ref().unwrap();assert_eq!(origin.lexical_static_fields.len(),1);
            let receipt=&origin.lexical_static_fields[0];let parent=types.iter().copied().find(|ty|ty.source_names.as_ref().is_some_and(|names|names.canonical==receipt.owner)).unwrap();
            let field=parent.members.iter().find_map(|m|if let Member::Field(field)=m{Some(field)}else{None}).unwrap();assert!(receipt.matches_current_declaration(parent,field));
            let expected=if receipt.owner.ends_with("First"){PrimitiveType::Int}else{PrimitiveType::Long};assert_eq!(receipt.java_ty,JavaType::Primitive(expected));
            let mut changed=field.clone();changed.ty=JavaType::Primitive(PrimitiveType::Boolean);assert!(!receipt.matches_current_declaration(parent,&changed));
            let mut changed=field.clone();changed.modifiers.clear();assert!(!receipt.matches_current_declaration(parent,&changed));
            let mut changed=field.clone();changed.original_type_use=None;assert!(!receipt.matches_current_declaration(parent,&changed));
            let peer=types.iter().copied().find(|ty|ty.source_names.as_ref().is_some_and(|names|names.canonical.starts_with("ScopeProbe.")&&names.canonical!=receipt.owner)).unwrap();assert!(!receipt.matches_current_declaration(peer,field));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_nested_static_owner_bodies_use_the_receipted_declaration(){
        let source=include_str!("../tests/fixtures/AnonymousNestedGetterProbe.java");
        let(root,env,parsed,context)=owned(source);let file=root.join("AnonymousNestedGetterProbe.java");
        let mut program=parsed.program.clone();assert_eq!(lift_stateless_anonymous(&mut program,Some(&context)).lifted,2);
        let expected=lifted_types(&program).into_iter().map(|ty|{
            let origin=ty.compiler_anonymous_origin.as_ref().unwrap();let field=&origin.lexical_static_fields()[0];
            (origin.rust_owner().to_owned(),crate::java_naming::rust_name_for_java_named_type(field.owner()))
        }).collect::<Vec<_>>();
        let mut facts=crate::facts::FactSet::default();facts.java_string_identity_representation=true;
        facts.original_anonymous_class_context=Some(context);facts.original_object_equals_context=Some(env.object_equals_context(&[(file.clone(),&parsed)]).unwrap());facts.original_raw_collection_context=Some(env.raw_collection_context(&[(file,&parsed)]).unwrap());
        let output=crate::translate_source_with_facts(source,&facts);std::fs::write(root.join("generated.rs"),&output.rust).unwrap();assert!(!output.diagnostics.has_errors(),"{}: {:?}",root.display(),output.diagnostics);
        for (carrier,owner) in &expected {
            let body=output.rust.split_once(&format!("impl {carrier} {{")).unwrap().1.split_once("\n}\n").unwrap().0;
            assert!(body.contains(&format!("{owner}::__static_calls()")),"actual carrier {carrier} must access {owner}: evidence {}",root.display());
            for (_,other) in &expected{if other!=owner{assert!(!body.contains(&format!("{other}::__static_calls()")),"actual carrier {carrier} borrowed peer {other}");}}
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_java_static_field_alias_uses_a_shared_read_write_location(){
        let source=include_str!("../tests/fixtures/AnonymousStaticAliasMutationProbe.java");
        let(root,env,parsed,context)=owned(source);let file=root.join("AnonymousStaticAliasMutationProbe.java");
        let mut program=parsed.program.clone();assert_eq!(lift_stateless_anonymous(&mut program,Some(&context)).lifted,1);
        let carrier=lifted_types(&program)[0].compiler_anonymous_origin.as_ref().unwrap().rust_owner().to_owned();
        let mut facts=crate::facts::FactSet::default();facts.java_string_identity_representation=true;
        facts.original_anonymous_class_context=Some(context);facts.original_object_equals_context=Some(env.object_equals_context(&[(file.clone(),&parsed)]).unwrap());facts.original_raw_collection_context=Some(env.raw_collection_context(&[(file,&parsed)]).unwrap());
        let output=crate::translate_source_with_facts(source,&facts);std::fs::write(root.join("generated.rs"),&output.rust).unwrap();assert!(!output.diagnostics.has_errors(),"{}: {:?}",root.display(),output.diagnostics);
        let body=output.rust.split_once(&format!("impl {carrier} {{")).unwrap().1.split_once("\n}\n").unwrap().0;
        assert!(body.contains("MixedAliasOwner::__set_static_CallCount("),"every mutation must use actual field setter: evidence {}",root.display());
        assert!(!body.contains("MixedAliasOwner::__static_CallCount() ="),"getter is not an assignable place");
        assert!(body.contains("__java_value_CallCount.is_none()"),"the exact reference parameter must still shadow the field");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_lift_missing_context_preserves_existing_modeled_bodies(){
        let mut parsed=crate::parser::parse_java_source(include_str!("../tests/corpus/numbers/fraction-lowering/StatefulNativeSamProbe.java"));let before=parsed.program.clone();let report=lift_stateless_anonymous(&mut parsed.program,None);assert_eq!(report.lifted,0);assert_eq!(parsed.program,before);
    }
    #[test]fn anonymous_lift_independent_owned_analysis_cannot_mix_receipts(){
        let source="class A {static Object make(){return new Object(){};}}";let(root,env,parsed,context)=owned(source);let file=root.join("A.java");let second=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned-second")}).unwrap());let independent=second.anonymous_class_context(&[(file.clone(),&parsed)]).unwrap();assert!(!context.same_universe(&independent));
        let mut facts=crate::facts::FactSet::default();facts.original_anonymous_class_context=Some(independent);facts.original_object_equals_context=Some(env.object_equals_context(&[(file,&parsed)]).unwrap());assert!(facts.original_anonymous_class_context.as_ref().unwrap().validate_companion_contexts(&facts).is_err());let output=crate::translate_source_with_facts(source,&facts);assert!(output.rust.is_empty());assert!(output.diagnostics.has_errors());std::fs::remove_dir_all(root).unwrap();
    }
}

/// Check the actual emitted root type namespace, including raw runtime items.
/// No factory/type definition may silently shadow a compiler-owned carrier.
pub(crate) fn emitted_namespace_conflicts(file:&crate::rust_ir::RustFile,program:&Program)->Vec<String>{
    use crate::rust_ir::RustItem;
    let targets=lifted_type_rust_names(program);
    if targets.is_empty(){return Vec::new();}
    let mut counts=std::collections::BTreeMap::<String,usize>::new();
    let mut parser=tree_sitter::Parser::new();parser.set_language(&tree_sitter_rust::LANGUAGE.into()).expect("Rust type-namespace grammar");
    for item in &file.items{match item{
        RustItem::Struct(value)=>{
            let name = value.name.split('<').next().unwrap_or(&value.name);
            *counts.entry(name.into()).or_default()+=1;
        },
        RustItem::Raw(text)=>if let Some(tree)=parser.parse(text,None){let root=tree.root_node();let mut cursor=root.walk();for node in root.named_children(&mut cursor){
            if matches!(node.kind(),"struct_item"|"enum_item"|"union_item"|"trait_item"|"type_item"|"mod_item")
                &&let Some(name)=node.child_by_field_name("name")
                &&let Some(name)=text.get(name.byte_range()){*counts.entry(name.into()).or_default()+=1;}
        }},_=>{},
    }}
    targets.into_iter().filter(|name|counts.get(name).copied()!=Some(1)).collect()
}
fn lifted_type_rust_names(program:&Program)->BTreeSet<String>{
    let mut types=Vec::new();all_types(&program.types,&mut types);
    types.into_iter().filter_map(|t|t.compiler_anonymous_origin.as_ref().map(|o|o.rust_owner.clone())).collect()
}

#[cfg(test)]
mod cross_unit_anonymous_census_contracts {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole as Role, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::OriginalTypeCensusReceipt;

    pub(super) fn owned_units(inputs: &[(&str, &str)]) -> (std::path::PathBuf, Vec<Program>, VerifiedAnonymousClassContext) {
        let root = std::env::temp_dir().join(format!("java2rust-anonymous-census-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let parsed = inputs.iter().map(|(_, text)| {
            let unit = crate::parser::parse_java_source(text);
            assert!(!unit.diagnostics.has_errors(), "{:?}", unit.diagnostics);
            unit
        }).collect::<Vec<_>>();
        let paths = inputs.iter().map(|(name, text)| {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }).collect::<Vec<_>>();
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: paths.clone(),
            encoding: OriginalEncoding::Utf8, workspace: root.join("owned"),
        }).unwrap());
        let units = paths.into_iter().zip(&parsed).collect::<Vec<_>>();
        let context = environment.anonymous_class_context(&units).unwrap();
        (root, parsed.into_iter().map(|unit| unit.program).collect(), context)
    }
    pub(super) fn bind(programs: &mut [Program], texts: &[&str]) -> OriginalTypeCensusReceipt {
        let mut units = programs.iter_mut().zip(texts).map(|(p, source)| (p, *source)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut units).unwrap()
    }
    pub(super) fn lift(programs: &mut [Program], texts: &[&str], roles: &[Role], receipt: &OriginalTypeCensusReceipt, context: Option<&VerifiedAnonymousClassContext>) -> Result<AnonymousLiftReport, String> {
        assert_eq!(programs.len(), texts.len()); assert_eq!(texts.len(), roles.len());
        let mut units = programs.iter_mut().zip(texts).zip(roles).map(|((p, source), role)| (p, *source, *role)).collect::<Vec<_>>();
        lift_stateless_anonymous_units(&mut units, receipt, context)
    }
    pub(super) fn lifted(programs: &[Program]) -> Vec<&TypeDecl> {
        let mut types = Vec::new();
        for program in programs { all_types(&program.types, &mut types); }
        types.into_iter().filter(|ty| ty.compiler_anonymous_origin.is_some()).collect()
    }

    #[test]
    fn exact_owned_cross_unit_marker_keeps_source_shadow_summary_and_stateless_limits() {
        let inputs = [
            ("p/Marker.java", "package p; public interface Marker {}"),
            ("p/Outer.java", "package p; public interface Outer { interface Inner {} }"),
            ("p/Extras.java", "package p; interface Generic<T> {} interface WithDefault { default int value(){return 1;} } interface Parent {} interface Child extends Parent {} interface IntMarker { int value(); }"),
            ("p/Client.java", "package p; class Client { static Marker marker(){return new Marker(){};} static Object nested(){return new Outer.Inner(){};} static Object outer(){return new Outer(){};} static Object generic(){return new Generic<Integer>(){};} static Object defaults(){return new WithDefault(){};} static Object inherited(){return new Child(){};} static Object captured(int x){return new IntMarker(){public int value(){return x;}};} } class Shadow { static class Marker {} static Object make(){return new Marker(){};} }"),
            ("q/Marker.java", "package q; public interface Marker {}"),
        ];
        let texts = inputs.iter().map(|(_, text)| *text).collect::<Vec<_>>();
        let (root, mut programs, context) = owned_units(&inputs);
        let receipt = bind(&mut programs, &texts);
        let original = programs.clone();
        let roles = [Role::Context, Role::Context, Role::Context, Role::Primary, Role::Primary];
        assert_eq!(lift(&mut programs, &texts, &roles, &receipt, None).unwrap().lifted, 0, "TYPE completion alone grants no anonymous authority");
        assert_eq!(programs, original);
        let mut summary_only = programs.clone();
        let summary_roles = [Role::Summary, Role::Summary, Role::Context, Role::Primary, Role::Primary];
        let report = lift(&mut summary_only, &texts, &summary_roles, &receipt, Some(&context)).unwrap();
        assert_eq!(report.lifted, 0, "q.Marker cannot stand in for selected p.Marker, and summaries grant no trait permission");
        assert!(lifted(&summary_only).is_empty());
        let report = lift(&mut programs, &texts, &roles, &receipt, Some(&context)).unwrap();
        assert_eq!(report.lifted, 2, "{report:?}");
        assert_eq!(report.pending, 6, "enclosing interface with nested declaration, generic, default, inherited, capturing and source-class-shadow constructions remain pending");
        let ready = lifted(&programs); assert_eq!(ready.len(), 2);
        assert_eq!(ready.iter().map(|ty| ty.implements.clone()).collect::<Vec<_>>(), vec![vec!["p.Marker".to_owned()], vec!["p.Outer.Inner".to_owned()]]);
        for ty in &ready {
            let origin = ty.compiler_anonymous_origin.as_ref().unwrap();
            assert!(origin.current_type_matches(ty));
            assert!(origin.original_members.is_empty());
        }
        assert!(ready[1].compiler_anonymous_origin.as_ref().unwrap().verified.base_descriptor().contains("origin=SOURCE;args=[]"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn current_full_anonymous_census_rejects_duplicate_stale_substituted_and_reordered_peers() {
        let inputs = [("p/Marker.java", "package p; public interface Marker {}"), ("p/Client.java", "package p; class Client { static Marker make(){return new Marker(){};} }")];
        let texts = inputs.iter().map(|(_, text)| *text).collect::<Vec<_>>();
        let (root, mut programs, context) = owned_units(&inputs);
        let receipt = bind(&mut programs, &texts);
        let original = programs.clone(); let roles = [Role::Context, Role::Primary];
        assert!(exact_interface_namespace(&[(&original[0], Role::Context), (&original[0], Role::Primary)]).is_err(), "even a duplicated exact declaration cannot become two original unit owners");
        let mut substituted = original.clone(); substituted[0].types[0].kind = TypeKind::Class;
        let before = substituted.clone();
        assert!(lift(&mut substituted, &texts, &roles, &receipt, Some(&context)).is_err());
        assert_eq!(substituted, before, "all census validation precedes mutation");
        let mut changed = original.clone(); changed[0].types[0].type_params.push("T".into());
        let before = changed.clone();
        assert!(lift(&mut changed, &texts, &roles, &receipt, Some(&context)).is_err()); assert_eq!(changed, before);
        let mut reordered = vec![original[1].clone(), original[0].clone()];
        assert!(lift(&mut reordered, &[texts[1], texts[0]], &[Role::Primary, Role::Context], &receipt, Some(&context)).is_err());
        let mut changed_text = original.clone();
        assert!(lift(&mut changed_text, &["package p; public interface Marker { }", texts[1]], &roles, &receipt, Some(&context)).is_err());
        let mut omitted = vec![original[1].clone()];
        assert!(lift(&mut omitted, &[texts[1]], &[Role::Primary], &receipt, Some(&context)).is_err());
        std::fs::write(root.join(inputs[0].0), "package p; public interface Changed {}").unwrap();
        let mut stale = original.clone();
        assert!(lift(&mut stale, &texts, &roles, &receipt, Some(&context)).is_err(), "an unchanged receipt cannot bypass live owned-environment source freshness");
        assert_eq!(stale, original);
        std::fs::remove_dir_all(root).unwrap();
    }
}
