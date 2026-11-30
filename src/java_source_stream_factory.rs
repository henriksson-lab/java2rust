//! Original syntax receipts for a bounded, closed source-factory producer.
//!
//! These records prove only the selected original expression and type scope.
//! They do NOT authorize a runtime adapter: final constructor selection,
//! source protocol/body/copy/Item/Action and current representation checks are
//! separate obligations before an executable factory can be emitted.
mod inherited;
pub(crate) use inherited::{select_body_for_emission, effective_methods_for_metadata};
use crate::original_string_type_binding::PreparedOriginalTypeReplay;
use crate::{
    instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType},
    java_ir::{Expr, JavaType, Literal, Member, MethodDecl, Program, Stmt, TypeDecl},
    java_signature::JavaCallableKey,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KnownSourceFactorySite {
    pub callable: JavaCallableKey,
    native_stream_item: Option<BoundType>,
    original_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    caller_start: usize,
    caller_end: usize,
    static_receiver: String,
    constructor_start: usize,
    constructor_end: usize,
    replay_arguments: Option<Vec<StableArgument>>,
    pub factory_method: String,
    pub provider_owner: String,
    pub new_start: usize,
    pub new_end: usize,
    pub constructor_arity: usize,
}

impl KnownSourceFactorySite {
    /// The item is captured from the original declared primitive Stream
    /// result, not inferred from the spelling of the factory invocation.
    pub(crate) fn declared_primitive_stream_item(&self) -> Option<crate::java_ir::PrimitiveType> {
        use crate::java_ir::PrimitiveType;
        let expected = match self.factory_method.as_str() {
            "intStream" => PrimitiveType::Int,
            "longStream" => PrimitiveType::Long,
            "doubleStream" => PrimitiveType::Double,
            _ => return None,
        };
        matches!(self.native_stream_item.as_ref(), Some(BoundType::Atom(JavaType::Primitive(actual))) if *actual == expected)
            .then_some(expected)
    }
    pub(crate) fn declared_stream_item_owner(&self)->Option<&str>{
        match self.native_stream_item.as_ref()? {
            BoundType::Named{owner:BoundOwner::Source(owner),args} if args.is_empty()=>Some(owner),
            _=>None,
        }
    }
}

/// Backend vetoes only; original factory/return ownership and the current
/// source protocol are independently replayed at each executable use.
pub(crate) fn primitive_factory_default_backend(
    primitive: crate::java_ir::PrimitiveType, facts: &crate::facts::FactSet,
) -> bool {
    use crate::java_ir::PrimitiveType;
    let (stream, action, facet, factory) = match primitive {
        PrimitiveType::Int => ("IntStream", "IntConsumer", "OfInt", "intStream"),
        PrimitiveType::Long => ("LongStream", "LongConsumer", "OfLong", "longStream"),
        PrimitiveType::Double => ("DoubleStream", "DoubleConsumer", "OfDouble", "doubleStream"),
        _ => return false,
    };
    let owners = [
        "StreamSupport".to_owned(), "java.util.stream.StreamSupport".to_owned(),
        stream.to_owned(), format!("java.util.stream.{stream}"),
        action.to_owned(), format!("java.util.function.{action}"),
        "Spliterator".to_owned(), "java.util.Spliterator".to_owned(),
        "Spliterator.OfPrimitive".to_owned(), "java.util.Spliterator.OfPrimitive".to_owned(),
        format!("Spliterator.{facet}"), format!("java.util.Spliterator.{facet}"),
    ];
    owners.iter().all(|owner|crate::native_operation_backend::default_owner(owner,facts))
        && ["StreamSupport", "java.util.stream.StreamSupport"].into_iter().all(|owner|
            crate::native_operation_backend::default_member(owner,factory,2,&[],facts))
        && [action.to_owned(),format!("java.util.function.{action}")].iter().all(|owner|
            crate::native_operation_backend::default_member(owner,"accept",1,&[JavaType::Primitive(primitive)],facts))
        && ["Spliterator".to_owned(),"java.util.Spliterator".to_owned(),
            "Spliterator.OfPrimitive".to_owned(),"java.util.Spliterator.OfPrimitive".to_owned(),
            format!("Spliterator.{facet}"),format!("java.util.Spliterator.{facet}")].iter().all(|owner|
            [("tryAdvance",1),("forEachRemaining",1),("trySplit",0),("estimateSize",0),
             ("characteristics",0),("getExactSizeIfKnown",0),("hasCharacteristics",1),("getComparator",0)].into_iter()
                .all(|(method,arity)|crate::native_operation_backend::default_member(owner,method,arity,&[],facts)))
}

/// Replay the entire selected primitive protocol, including closed original
/// Action uses. The source provider is the immutable header/census anchor;
/// primitive Item authority comes separately from its native facet descriptor.
pub(crate) fn primitive_factory_protocol_is_current(
    primitive: crate::java_ir::PrimitiveType,
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    program: &Program, facts: &crate::facts::FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    use crate::java_spliterator_plan::SpliteratorOperation as Op;
    use crate::java_spliterator_shape::NativeSpliteratorKind as Kind;
    use crate::java_ir::PrimitiveType;
    let expected = match primitive { PrimitiveType::Int=>Kind::Int, PrimitiveType::Long=>Kind::Long,
        PrimitiveType::Double=>Kind::Double,_=>return false };
    if prepared.is_none() || !primitive_factory_default_backend(primitive,facts)
        || plan.native_split.as_ref().and_then(Kind::for_java_type)!=Some(expected)
        || plan.native_item.as_ref()!=Some(&JavaType::Primitive(primitive)) {return false;}
    let Some(keys)=[Op::Advance,Op::Bulk,Op::Split].iter().map(|op|
        plan.selected_operation(*op).map(|selected|selected.declaration.clone())).collect::<Option<Vec<_>>>() else{return false;};
    selected_original_bodies_match_with_original_types(&keys,&plan.ancestry.original_owner,program,facts,prepared)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum StableArgument {
    This,
    Variable(String),
    Int(i32),
    Long(i64),
    Bool(bool),
    Null,
    /// Syntax identity only. The independently reconstructed complete caller
    /// body and selected constructor are still replayed before use; callback
    /// target, capture and physical ABI authority belong to callback lowering.
    Functional(crate::original_java_authority::OriginalFunctionalSiteId),
}
fn stable_argument(expr: &Expr, context: Option<&crate::original_java_authority::OriginalSyntaxIndex>,
    constructor_span: crate::diagnostics::Span) -> Option<StableArgument> {
    Some(match expr {
        Expr::This => StableArgument::This,
        Expr::Var(name, _) => StableArgument::Variable(name.clone()),
        Expr::Literal(Literal::Int(value)) => StableArgument::Int(*value),
        Expr::Literal(Literal::Long(value)) => StableArgument::Long(*value),
        Expr::Literal(Literal::Bool(value)) => StableArgument::Bool(*value),
        Expr::Literal(Literal::Null) => StableArgument::Null,
        Expr::Lambda { origin, .. } | Expr::MethodReference { origin, .. } => {
            let kind=if matches!(expr,Expr::Lambda{..}) {
                crate::original_java_authority::FunctionalSiteKind::Lambda
            }else{crate::original_java_authority::FunctionalSiteKind::MethodReference};
            if !origin.matches_syntax(context?){return None;}
            let site=origin.original_site()?;
            let span=site.source_span();
            if site.kind()!=kind || span.start()<constructor_span.start() || span.end()>constructor_span.end(){return None;}
            StableArgument::Functional(site.clone())
        }
        _ => return None,
    })
}

// A conservative collision veto, never a name-binding certificate. Parser
// normalization must not turn a Java value shadow into platform type evidence.
fn collision_key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}
fn all_types<'a>(unit: &'a Program) -> Vec<(&'a TypeDecl, String)> {
    fn visit<'a>(ty: &'a TypeDecl, parent: &str, out: &mut Vec<(&'a TypeDecl, String)>) {
        let key = ty
            .source_names
            .as_ref()
            .map(|n| n.canonical.clone())
            .unwrap_or_else(|| {
                if parent.is_empty() {
                    ty.name.clone()
                } else {
                    format!("{parent}.{}", ty.name)
                }
            });
        out.push((ty, key.clone()));
        for member in &ty.members {
            if let Member::Type(child) = member {
                visit(child, &key, out)
            }
        }
    }
    let mut out = Vec::new();
    for ty in &unit.types {
        visit(ty, unit.package.as_deref().unwrap_or(""), &mut out)
    }
    out
}

pub(crate) fn collect_for_owner(
    units: &[&Program],
    unit: &Program,
    owner: &TypeDecl,
    original_owner: &str,
    hierarchy: &mut BoundHierarchy,
) -> Vec<KnownSourceFactorySite> {
    // Avoid rebuilding a declaration inventory for unrelated source classes.
    if !owner.members.iter().any(|member|matches!(member,Member::Method(method)
        if method.body.as_ref().and_then(|body|body.statements.last()).is_some_and(|stmt|
            matches!(stmt,Stmt::Return(Some(Expr::Call{name,..})) if matches!(name.as_str(),"stream"|"intStream"|"longStream"|"doubleStream"))))) {return vec![];}
    if unit
        .imports
        .iter()
        .any(|import| import.is_static && import.is_wildcard)
        || !hierarchy.original_member_type_scope_complete(unit, original_owner)
    {
        return vec![];
    }
    let declarations: Vec<_> = units.iter().flat_map(|unit| all_types(unit)).collect();
    owner
        .members
        .iter()
        .filter_map(|member| {
            let Member::Method(method) = member else {
                return None;
            };
            collect_method(
                unit,
                owner,
                original_owner,
                method,
                hierarchy,
                &declarations,
            )
        })
        .collect()
}

fn collect_method(
    unit: &Program,
    owner: &TypeDecl,
    original_owner: &str,
    method: &MethodDecl,
    hierarchy: &mut BoundHierarchy,
    declarations: &[(&TypeDecl, String)],
) -> Option<KnownSourceFactorySite> {
    let body = method.body.as_ref()?;
    let (last, prefix) = body.statements.split_last()?;
    // A simple terminal return has no intervening declaration scope. More
    // complex control flow must supply an exact original expression origin.
    if !prefix.iter().all(|stmt| matches!(stmt, Stmt::Expr(_))) {
        return None;
    }
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        type_args,
        ..
    })) = last
    else {
        return None;
    };
    if !matches!(
        name.as_str(),
        "stream" | "intStream" | "longStream" | "doubleStream"
    ) || args.len() != 2
        || !type_args.is_empty()
        || args[1] != Expr::Literal(Literal::Bool(false))
    {
        return None;
    }
    let Expr::Var(written, _) = receiver.as_ref() else {
        return None;
    };
    let key = collision_key(written);
    if method
        .params
        .iter()
        .any(|p| collision_key(&p.source_name) == key)
        || declarations.iter().any(|(ty, _)| {
            ty.members.iter().any(
                |member| matches!(member,Member::Field(field) if collision_key(&field.name)==key),
            )
        })
    {
        return None;
    }
    let platform = hierarchy
        .bind_original_method_type(
            unit,
            original_owner,
            method,
            &JavaType::Named {
                name: written.clone(),
                args: vec![],
            },
        )
        .ok()?;
    if platform
        != (BoundType::Named {
            owner: BoundOwner::External("java.util.stream.StreamSupport".into()),
            args: vec![],
        })
    {
        return None;
    }
    let Expr::New {
        origin,
        ty,
        args: constructor_args,
        body: None,
        qualifier: None,
        infer_type_arguments: false,
        ..
    } = &args[0]
    else {
        return None;
    };
    let span = origin.source_span()?;
    let BoundType::Named {
        owner: BoundOwner::Source(provider_owner),
        args: provider_args,
    } = hierarchy
        .bind_original_method_type(unit, original_owner, method, ty)
        .ok()?
    else {
        return None;
    };
    if !provider_args.is_empty() {
        return None;
    }
    let mut providers = declarations
        .iter()
        .filter(|(_, key)| key == &provider_owner);
    let (provider, _) = providers.next()?;
    if providers.next().is_some() || !provider.type_params.is_empty() {
        return None;
    }
    let mut constructors = provider.members.iter().filter_map(|member| match member {
        Member::Constructor(ctor) if ctor.params.len() == constructor_args.len() => Some(ctor),
        _ => None,
    });
    let ctor = constructors.next()?;
    if constructors.next().is_some()
        || ctor.params.iter().any(|p| p.is_varargs)
        || !ctor.type_params.is_empty()
    {
        return None;
    }
    Some(KnownSourceFactorySite {
        native_stream_item: match hierarchy.bind_original_method_type(unit, original_owner, method, &method.return_type).ok() {
            Some(BoundType::Named { owner: BoundOwner::External(owner), mut args })
                if owner=="java.util.stream.Stream" && args.len()==1 => Some(args.remove(0)),
            Some(BoundType::Named { owner: BoundOwner::External(owner), args }) if args.is_empty() => {
                use crate::java_ir::PrimitiveType;
                match (name.as_str(), owner.as_str()) {
                    ("intStream", "java.util.stream.IntStream") => Some(BoundType::Atom(JavaType::Primitive(PrimitiveType::Int))),
                    ("longStream", "java.util.stream.LongStream") => Some(BoundType::Atom(JavaType::Primitive(PrimitiveType::Long))),
                    ("doubleStream", "java.util.stream.DoubleStream") => Some(BoundType::Atom(JavaType::Primitive(PrimitiveType::Double))),
                    _ => None,
                }
            }
            _=>None,
        },
        callable: JavaCallableKey::source_method_in_program(unit, owner, method),
        original_context: method.original_type_context.clone(),
        caller_start: method.span.start(),
        caller_end: method.span.end(),
        static_receiver: written.clone(),
        constructor_start: ctor.span.start(),
        constructor_end: ctor.span.end(),
        replay_arguments: constructor_args.iter().map(|arg|
            stable_argument(arg,method.original_type_context.as_deref(),span)).collect(),
        factory_method: name.clone(),
        provider_owner,
        new_start: span.start(),
        new_end: span.end(),
        constructor_arity: constructor_args.len(),
    })
}

/// Closed direct uses of the selected source Action. This is deliberately a
/// WRITE-transport proof, not a claim that arbitrary aliases/forwarders retain
/// the same schema. Those paths need their own graph receipts.
pub(crate) fn closed_action_uses(
    units: &[&Program],
    unit: &Program,
    owner: &str,
    method: &MethodDecl,
    hierarchy: &mut BoundHierarchy,
) -> bool {
    let Some(action) = method.params.first() else {
        return false;
    };
    let Some(body) = &method.body else {
        return false;
    };
    if method.params.len() != 1
        || unit.imports.iter().any(|i| i.is_static && i.is_wildcard)
        || !hierarchy.original_member_type_scope_complete(unit, owner)
    {
        return false;
    }
    let Ok(BoundType::Named {
        owner: BoundOwner::External(native),
        args,
    }) = hierarchy.bind_original_method_type(unit, owner, method, &action.ty)
    else {
        return false;
    };
    if !((native == "java.util.function.Consumer" && args.len() == 1)
        || (matches!(native.as_str(), "java.util.function.IntConsumer" | "java.util.function.LongConsumer" | "java.util.function.DoubleConsumer") && args.is_empty())) {
        return false;
    }
    let all: Vec<_> = units.iter().flat_map(|unit| all_types(unit)).collect();
    let mut local_names = std::collections::HashSet::new();
    let mut discarded_expressions = std::collections::HashSet::new();
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| match stmt {
        Stmt::Expr(expr) => {
            discarded_expressions.insert(expr as *const Expr);
        }
        Stmt::VarDecl { source_name, .. } => {
            local_names.insert(collision_key(source_name));
        }
        Stmt::EnhancedFor {
            source_var_name, ..
        } => {
            local_names.insert(collision_key(source_var_name));
        }
        Stmt::Try { catches, .. } => {
            for catch in catches {
                local_names.insert(collision_key(&catch.source_name));
            }
        }
        _ => {}
    });
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if let Expr::InstanceOf {
            binding: Some(name),
            ..
        } = expr
        {
            local_names.insert(collision_key(name));
        }
    });
    let mut allowed = std::collections::HashSet::new();
    let mut unsupported = false;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| match expr {
        Expr::Lambda { .. } | Expr::New { body: Some(_), .. }
        | Expr::Raw(_) | Expr::Unsupported { .. } => unsupported = true,
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } => {
            if matches!(receiver.as_ref(),Expr::Var(name, _)if name==&action.name)
                && name == "accept"
                && args.len() == 1
            {
                allowed.insert(receiver.as_ref() as *const Expr);
            }
            if name == "requireNonNull"
                // A checked value used by an assignment/argument/condition
                // introduces an alias whose later uses are not proved here.
                && discarded_expressions.contains(&(expr as *const Expr))
                && !args.is_empty()
                && args.len() <= 2
                && matches!(&args[0],Expr::Var(name, _)if name==&action.name)
            {
                if let Expr::Var(written, _) = receiver.as_ref() {
                    let collision = collision_key(written);
                    let hidden=local_names.contains(&collision)||method.params.iter().any(|p|collision_key(&p.source_name)==collision)
                        ||all.iter().any(|(ty,_)|ty.members.iter().any(|m|matches!(m,Member::Field(f)if collision_key(&f.name)==collision)));
                    if !hidden
                        && hierarchy
                            .bind_original_method_type(
                                unit,
                                owner,
                                method,
                                &JavaType::Named {
                                    name: written.clone(),
                                    args: vec![],
                                },
                            )
                            .ok()
                            == Some(BoundType::Named {
                                owner: BoundOwner::External("java.util.Objects".into()),
                                args: vec![],
                            })
                    {
                        allowed.insert(&args[0] as *const Expr);
                    }
                }
            }
        }
        _ => {}
    });
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
        if matches!(stmt, Stmt::LocalType(_) | Stmt::Unsupported(_)) {
            unsupported = true;
        }
    });
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if matches!(expr,Expr::Var(name, _)if name==&action.name)
            && !allowed.contains(&(expr as *const Expr))
        {
            unsupported = true;
        }
    });
    !unsupported
}

/// A recursive Split cannot silently introduce a sibling provider with a
/// different operation/header ABI. The emitted constructor is checked again.
pub(crate) fn closed_split_births(
    unit: &Program,
    owner: &str,
    method: &MethodDecl,
    hierarchy: &mut BoundHierarchy,
) -> bool {
    let Some(body) = &method.body else {
        return false;
    };
    if !method.params.is_empty() || !hierarchy.original_member_type_scope_complete(unit, owner) {
        return false;
    }
    let mut valid = true;
    let mut returns = 0;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if matches!(expr, Expr::Lambda { .. } | Expr::New { body: Some(_), .. }) {
            valid = false;
        }
    });
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| match stmt {
        Stmt::LocalType(_) => valid = false,
        Stmt::Return(value) => {
            returns += 1;
            match value {
                Some(Expr::Literal(Literal::Null)) => {}
                Some(Expr::New {
                    origin,
                    ty,
                    qualifier: None,
                    body: None,
                    infer_type_arguments: false,
                    ..
                }) if origin.source_span().is_some() => {
                    if hierarchy
                        .bind_original_method_type(unit, owner, method, ty)
                        .ok()
                        != Some(BoundType::Named {
                            owner: BoundOwner::Source(owner.into()),
                            args: vec![],
                        })
                    {
                        valid = false;
                    }
                }
                _ => valid = false,
            }
        }
        _ => {}
    });
    valid && returns > 0
}

fn source_header_rows(ty: &TypeDecl) -> Vec<String> {
    let mut rows = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(format!(
                "field:{:?}:{:?}:{:?}:{:?}:{:?}",
                field.span, field.name, field.ty, field.modifiers, field.original_type_use
            )),
            Member::Method(method) => Some(format!(
                "method:{:?}:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
                method.span,
                method.name,
                method
                    .params
                    .iter()
                    .map(|p| (&p.source_name, &p.ty, p.is_varargs))
                    .collect::<Vec<_>>(),
                method.return_type,
                method.modifiers,
                method.type_params,
                method.type_param_bounds,
                method.throws
            )),
            Member::Constructor(ctor) => Some(format!(
                "constructor:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
                ctor.span,
                ctor.params
                    .iter()
                    .map(|p| (&p.source_name, &p.ty, p.is_varargs))
                    .collect::<Vec<_>>(),
                ctor.modifiers,
                ctor.type_params,
                ctor.type_param_bounds,
                ctor.throws
            )),
            Member::Type(child) => Some(format!(
                "type:{:?}:{:?}:{:?}",
                child.span,
                child.kind,
                child
                    .source_names
                    .as_ref()
                    .map(|n| (&n.canonical, &n.binary))
            )),
            Member::InstanceInitializer(init) => Some(format!("instance-initializer:{:?}:{:?}", init.span(), init.body())),
            Member::Unsupported { reason, span } => Some(format!("unsupported:{span:?}:{reason}")),
        })
        .collect::<Vec<_>>();
    rows.sort();
    rows
}
fn same_source_header(actual: &TypeDecl, expected: &TypeDecl) -> bool {
    actual.span == expected.span
        && actual.kind == expected.kind
        && actual.modifiers == expected.modifiers
        && actual.type_params == expected.type_params
        && actual.type_param_bounds == expected.type_param_bounds
        && actual.extends == expected.extends
        && actual.implements == expected.implements
        && actual.permits == expected.permits
        && source_header_rows(actual) == source_header_rows(expected)
}

// Owned original source ancestry for the bounded header replay fallback.
// This data is derived while the original units still have distinct imports.
struct OriginalHeaderContext {
    program: Program,
    source_parents: std::collections::BTreeMap<String, Option<Vec<String>>>,
}

fn same_header_core(a:&TypeDecl,b:&TypeDecl)->bool {
    let mut a=a.clone();let mut b=b.clone();a.members.clear();b.members.clear();
    same_source_header(&a,&b)
}
fn derived_method_header_eq(a:&MethodDecl,b:&MethodDecl)->bool {
    a.name==b.name && a.span==b.span && a.return_type==b.return_type
        &&a.modifiers==b.modifiers &&a.type_params==b.type_params
        &&a.type_param_bounds==b.type_param_bounds &&a.throws==b.throws
        &&a.params.len()==b.params.len()
        &&a.params.iter().zip(&b.params).all(|(a,b)|a.source_name==b.source_name&&a.ty==b.ty&&a.is_varargs==b.is_varargs)
        &&a.body.is_none() &&b.body.is_none()
        &&a.original_type_context==b.original_type_context
}

/// This fallback validates source-derived abstract contract products, not a
/// flag-based exemption from declaration checking. Exact headers keep their
/// established path and need no new source/native parent proof.
fn same_source_header_with_owned_derivation(
    actual:&TypeDecl,expected:&TypeDecl,current:&Program,
    owned:&OriginalHeaderContext,facts:&crate::facts::FactSet,
)->bool {
    if [actual,expected].iter().any(|ty|ty.members.iter().any(|member|matches!(member,Member::Method(method)
        if method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)&&method.body.is_some()))){return false;}
    if same_source_header(actual,expected){
        let derived=|ty:&TypeDecl|ty.members.iter().filter_map(|member|match member{Member::Method(method)if method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)=>Some(method.clone()),_=>None}).collect::<Vec<_>>();
        let actual=derived(actual);let expected=derived(expected);
        if actual.len()!=expected.len()||actual.iter().any(|method|expected.iter().filter(|other|derived_method_header_eq(method,other)).count()!=1){return false;}
        // The independently reconstructed ORIGINAL rows retain their source
        // declaration context through source derivation. Those rows must
        // replay their parent even when a cached leaf header is unchanged.
        // Context-free native-generated products keep the established exact
        // header path; this branch grants no new native binding permission.
        if expected.iter().all(|method|method.original_type_context.is_none()){return true;}
    }
    let Some(identity)=actual.source_names.as_ref()else{return false;};
    if identity.original_declaration.is_none()||actual.source_names!=expected.source_names
        ||actual.kind!=crate::java_ir::TypeKind::Interface{return false;}
    let imports=|program:&Program|{let mut v=program.imports.iter().map(|i|(i.path.clone(),i.is_static,i.is_wildcard)).collect::<Vec<_>>();v.sort();v};
    if imports(current)!=imports(&owned.program){return false;}
    let current_types=all_types(current);let original_types=all_types(&owned.program);
    fn unique<'a>(types:&[(&'a TypeDecl,String)],name:&str)->Option<&'a TypeDecl>{
        let mut found=types.iter().filter(|(ty,_)|ty.source_names.as_ref().is_some_and(|n|n.canonical==name));
        let first=found.next().map(|(ty,_)|*ty);if found.next().is_some(){None}else{first}
    }
    let mut closure=std::collections::BTreeSet::new();let mut todo=vec![identity.canonical.clone()];
    while let Some(owner)=todo.pop(){
        if !closure.insert(owner.clone()){continue;}
        if facts.source_spliterator_ancestry.blocked_owners.contains(&owner)
            ||facts.source_spliterator_ancestry.blocked_original_owners.contains(&owner){return false;}
        let Some(Some(parents))=owned.source_parents.get(&owner)else{return false;};
        todo.extend(parents.iter().cloned());
    }
    // A receipt carries the real original parent callable. The existing
    // resolver contract selector supplies hierarchy/default/override priority.
    let recipes=|program:&Program,ty:&TypeDecl|->Option<Vec<(JavaCallableKey,MethodDecl)>>{
        let mut out=vec![];
        for contract in crate::representation_lowering::specialized_interface_abstract_contracts(program,ty){
            if contract.owner.source_names==ty.source_names {continue;}
            let parent=contract.owner.source_names.as_ref()?;
            if !closure.contains(&parent.canonical)||parent.original_declaration.is_none()
                ||!contract.owner.type_params.is_empty()||!contract.method.type_params.is_empty()
                ||!contract.owner_substitutions.is_empty()||contract.method.body.is_some()
                ||contract.method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)
                ||contract.method.original_type_context.is_none(){return None;}
            let mut method=crate::representation_lowering::specialized_interface_contract_method(&contract);
            method.rust_name=None;
            if !method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract){method.modifiers.push(crate::java_ir::Modifier::InheritedContract);}
            out.push((JavaCallableKey::source_method_for_type(contract.owner,contract.method),method));
        }
        Some(out)
    };
    for owner in &closure {
        let Some(original)=unique(&original_types,owner)else{return false;};
        let actual=if owner==&identity.canonical{actual}else{let Some(ty)=unique(&current_types,owner)else{return false;};ty};
        if actual.source_names!=original.source_names||!same_header_core(actual,original)
            ||!actual.type_params.is_empty(){return false;}
        let Some(expected_recipes)=recipes(&owned.program,original)else{return false;};
        let Some(actual_recipes)=recipes(current,actual)else{return false;};
        if expected_recipes.len()!=actual_recipes.len()||expected_recipes.iter().any(|(key,method)|
            actual_recipes.iter().filter(|(other,derived)|other==key&&derived_method_header_eq(method,derived)).count()!=1){return false;}
        let declared=|ty:&TypeDecl|->Option<TypeDecl>{
            let mut result=ty.clone();result.members.clear();
            let mut consumed=std::collections::BTreeSet::new();
            for member in &ty.members {
                if let Member::Method(method)=member
                    &&method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract) {
                    let mut matches=expected_recipes.iter().enumerate().filter(|(_,(_,recipe))|derived_method_header_eq(method,recipe));
                    let(index,_)=matches.next()?;
                    if matches.next().is_some()||!consumed.insert(index){return None;}
                }else{result.members.push(member.clone());}
            }
            Some(result)
        };
        let(Some(actual_declared),Some(original_declared))=(declared(actual),declared(original))else{return false;};
        if !same_source_header(&actual_declared,&original_declared){return false;}
        // Parent bodies and override availability cannot be laundered by an
        // inherited signature. The current leaf body is replayed separately.
        if owner!=&identity.canonical {
            for member in &original_declared.members {
                if let Member::Method(method)=member {
                    let key=JavaCallableKey::source_method_for_type(original,method);
                    let mut found=actual_declared.members.iter().filter_map(|m|match m{Member::Method(m)if JavaCallableKey::source_method_for_type(actual,m)==key=>Some(m),_=>None});
                    let Some(current)=found.next()else{return false;};
                    if found.next().is_some()||current.body!=method.body||current.original_type_context!=method.original_type_context{return false;}
                }
            }
        }
    }
    true
}

/// A per-file emission may omit abstract source contracts materialized in the
/// complete support namespace. Validate both views against independent owned
/// inputs; neither current view is authority for the other one's extra rows.
fn source_emission_owner_views_match(
    emitted: &TypeDecl, current: &TypeDecl, program: &Program,
    facts: &crate::facts::FactSet, prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    if same_source_header(emitted, current) { return true; }
    source_emission_owner_views_have_owned_derivation(emitted,current,program,facts,prepared)
}
fn source_emission_owner_views_have_owned_derivation(
    emitted: &TypeDecl, current: &TypeDecl, program: &Program,
    facts: &crate::facts::FactSet, prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    let Some(names) = emitted.source_names.as_ref() else { return false; };
    let Some(id) = names.original_declaration.as_ref() else { return false; };
    if current.source_names.as_ref() != Some(names) { return false; }
    let Some(prepared) = prepared else { return false; };
    if !prepared.matches_current_declaration_census(program) { return false; }
    let current_types = all_types(program);
    if current_types.iter().filter(|(ty,_)| ty.source_names.as_ref()
        .and_then(|n|n.original_declaration.as_ref()) == Some(id)).count() != 1 { return false; }
    let Some(owned) = derive_original_header_context_with_original_types(facts,true,Some(prepared)) else { return false; };
    let types = all_types(&owned.program);
    let mut matching = types.iter().filter(|(ty,_)|ty.source_names.as_ref()
        .is_some_and(|n|n.canonical==names.canonical));
    let Some((original,_)) = matching.next() else { return false; };
    if matching.next().is_some() || original.source_names.as_ref()!=Some(names)
        || types.iter().filter(|(ty,_)|ty.source_names.as_ref()
            .and_then(|n|n.original_declaration.as_ref())==Some(id)).count()!=1 { return false; }
    same_source_header_with_owned_derivation(emitted,original,program,&owned,facts)
        && same_source_header_with_owned_derivation(current,original,program,&owned,facts)
}

#[cfg(test)]
fn derive_original_unit(
    context: &crate::original_java_authority::OriginalSyntaxIndex,
    program: &Program,
    facts: &crate::facts::FactSet,
) -> Option<Program> {
    let source = context.original_source_text();
    let mut parsed = crate::parser::parse_java_source(source);
    if parsed.diagnostics.has_errors() {
        return None;
    }
    crate::java_naming::record_source_type_names(
        parsed.program.package.as_deref(),
        &mut parsed.program.types,
    );
    crate::prepare_program_after_parse(&mut parsed.program, source);
    let resolved = crate::resolve::resolve_program_with_source_program_and_facts(
        &parsed.program,
        parsed.diagnostics,
        program,
        facts,
    );
    (!resolved.diagnostics.has_errors()).then_some(resolved.program)
}

/// Rebuild the owned ORIGINAL source context through the same canonical
/// preparation boundary. Symbols come from those original units, never the
/// changed current declaration graph being checked against them.
fn derive_original_context(facts: &crate::facts::FactSet) -> Option<Program> {
    derive_original_header_context(facts,false).map(|owned|owned.program)
}
fn derive_original_header_context(facts: &crate::facts::FactSet,want_headers:bool)->Option<OriginalHeaderContext> {
    derive_original_header_context_with_original_types(facts,want_headers,None)
}
fn derive_original_header_context_with_original_types(
    facts: &crate::facts::FactSet, want_headers: bool,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Option<OriginalHeaderContext> {
    // A sealed baseline is already bound/prepared/alpha-normalized. Replaying
    // the legacy binder would discard genuine TYPE evidence; preparing twice
    // would change declaration identities. Keep every saved input instead.
    let units = if let Some(prepared) = prepared {
        prepared.units().to_vec()
    } else {
    let mut seen = std::collections::BTreeSet::new();
    let mut parsed = Vec::new();
    let mut original_sources=Vec::new();
    for declaration in facts.source_spliterator_ancestry.declarations.values() {
        let source = declaration.original_unit_source.as_ref()?;
        if seen.insert(source.to_string()) {
            let mut unit = crate::parser::parse_java_source(source);
            if unit.diagnostics.has_errors() {
                return None;
            }
            original_sources.push(source.to_string());
            parsed.push(unit);
        }
    }
    // Replay the same complete ORIGINAL TYPE interpretation before taking
    // prepared header/body snapshots. The original bytes and Callable IDs
    // remain unchanged; a Pending name binding cannot certify replay.
    {
        let mut units=parsed.iter_mut().zip(&original_sources).map(|(unit,source)|(&mut unit.program,source.as_str())).collect::<Vec<_>>();
        let errors=crate::original_string_type_binding::bind_raw_units(&mut units);
        if !errors.is_empty(){
            #[cfg(test)] eprintln!("ORIGINAL_HEADER_CONTEXT_DECLINE original_binding: {errors:?}");
            return None;
        }
    }
    for (unit,source) in parsed.iter_mut().zip(&original_sources) {
        crate::prepare_program_after_parse(&mut unit.program,source);
    }
    {
        let mut programs = parsed
            .iter_mut()
            .map(|p| &mut p.program)
            .collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut programs);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {
            binders.normalize(program);
        }
        crate::resolve::normalize_native_optional_units(&mut programs);
    }
        parsed.into_iter().map(|unit|unit.program).collect::<Vec<_>>()
    };
    let mut source_parents=std::collections::BTreeMap::new();
    if want_headers {
        let refs=units.iter().collect::<Vec<_>>();
        let owner_scope=prepared.and_then(|saved|saved.hierarchy_owner_scope());
        let(hierarchy,_)=BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,owner_scope.as_ref());
        for unit in &units {for(ty,owner)in all_types(unit){
            let parents=if ty.kind==crate::java_ir::TypeKind::Interface&&ty.type_params.is_empty()
                &&hierarchy.original_member_type_scope_complete(unit,&owner){
                ty.extends.iter().chain(&ty.implements).enumerate().map(|(position,_)|match hierarchy.original_parent_binding(unit,&owner,position).ok()?{
                    BoundType::Named{owner:BoundOwner::Source(parent),args}if args.is_empty()=>Some(parent),_=>None,
                }).collect::<Option<Vec<_>>>()
            }else{None};source_parents.insert(owner,parents);
        }}
    }
    let original = if let Some(prepared) = prepared {
        prepared.namespace().clone()
    } else {
        let mut original = Program::default();
        for unit in units { crate::merge_program_context(&mut original, unit); }
        original
    };
    let symbols = if let Some(prepared) = prepared {
        match crate::resolve::source_symbols_from_prepared_original_types(
            &original, std::sync::Arc::clone(prepared),
        ) {
            Ok(symbols)=>symbols,
            Err(error)=>{
                #[cfg(test)] eprintln!("ORIGINAL_HEADER_CONTEXT_DECLINE prepared_symbols: {error:?}");
                return None;
            }
        }
    } else { crate::resolve::source_symbols_from_canonical_program(&original) };
    let resolved = if prepared.is_some() {
        crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &original,Default::default(),&symbols,facts,
        )
    } else {
        crate::resolve::resolve_program_with_source_symbols_and_facts(
            &original,Default::default(),&symbols,facts,
        )
    };
    if resolved.diagnostics.has_errors() {
        #[cfg(test)] eprintln!("ORIGINAL_HEADER_CONTEXT_DECLINE resolution: {:?}",resolved.diagnostics);
        return None;
    }
    Some(OriginalHeaderContext{program:crate::program_with_synthetic_local_capture_types(
        resolved.program,&resolved.facts,
    ),source_parents})
}
#[cfg(test)]
pub(crate) fn unit_only_header_delta(
    item_owner: &str,
    program: &Program,
    facts: &crate::facts::FactSet,
) -> Option<Vec<String>> {
    let declaration = facts
        .source_spliterator_ancestry
        .declarations
        .get(item_owner)?;
    let expected = derive_original_unit(declaration.original_context.as_ref()?, program, facts)?;
    let actual = all_types(program);
    let expected = all_types(&expected);
    let actual = actual
        .iter()
        .find(|(ty, _)| {
            ty.source_names
                .as_ref()
                .is_some_and(|n| n.canonical == item_owner)
        })?
        .0;
    let expected = expected
        .iter()
        .find(|(ty, _)| {
            ty.source_names
                .as_ref()
                .is_some_and(|n| n.canonical == item_owner)
        })?
        .0;
    let actual = source_header_rows(actual)
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let expected = source_header_rows(expected)
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    Some(
        actual
            .difference(&expected)
            .map(|row| format!("only-current:{row}"))
            .chain(
                expected
                    .difference(&actual)
                    .map(|row| format!("only-unit:{row}")),
            )
            .collect(),
    )
}

/// Derive expected current method bodies from parser-owned original bytes,
/// using the actual current canonical symbol universe. This is intentionally
/// frame-local, not a persisted span/context or stale body-summary cache.
pub(crate) fn selected_bodies_match_original(
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    program: &Program,
    facts: &crate::facts::FactSet,
) -> bool {
    selected_bodies_match_original_with_original_types(plan,program,facts,None)
}
pub(crate) fn selected_bodies_match_original_with_original_types(
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    program: &Program,
    facts: &crate::facts::FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    use crate::java_spliterator_plan::SpliteratorOperation as Op;
    let Some(BoundType::Named {
        owner: BoundOwner::Source(item_owner),
        args,
    }) = plan
        .ancestry
        .native_parents
        .iter()
        .find(|parent| parent.facet == crate::instantiated_native_ancestry::NativeFacet::Object)
        .and_then(|parent| parent.item.as_ref())
    else {
        return false;
    };
    if !args.is_empty() {
        return false;
    }
    let Some(keys) = [Op::Advance, Op::Bulk, Op::Split]
        .iter()
        .map(|op| {
            plan.selected_operation(*op)
                .map(|operation| operation.declaration.clone())
        })
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    selected_original_bodies_match_with_original_types(&keys, item_owner, program, facts, prepared)
}
fn original_unit_imports_are_closed(program: &Program) -> bool {
    !program.imports.iter().any(|import| {
        import.is_wildcard
            || import
                .path
                .rsplit('.')
                .next()
                .is_some_and(|head| match head {
                    "Objects" => import.path != "java.util.Objects",
                    "Consumer" => import.path != "java.util.function.Consumer",
                    "StreamSupport" => import.path != "java.util.stream.StreamSupport",
                    _ => false,
                })
    })
}
fn selected_method_unit_imports_are_closed(
    owner: &TypeDecl, method: &MethodDecl, current: &Program,
    prepared: &PreparedOriginalTypeReplay,
    expected_owner: &TypeDecl, expected_method: &MethodDecl,
) -> bool {
    let Some(context)=method.original_type_context.as_ref()else{return false;};
    let Some(id)=context.named_declaration_at(method.span,"method_declaration")else{return false;};
    let Some(selected)=prepared.selected_original_method(id)else{return false;};
    if selected.method.original_type_context!=method.original_type_context {return false;}
    // The expected method comes from independent original-header resolution,
    // never the current emitted body or a spelling-compatible substitute.
    if expected_method.original_type_context!=method.original_type_context
        ||expected_method.original_type_context.as_ref().and_then(|context|
            context.named_declaration_at(expected_method.span,"method_declaration"))!=Some(id){return false;}
    let Some(expected_names)=expected_owner.source_names.as_ref()else{return false;};
    // The current caller must still be the complete namespace that owns this
    // saved source interpretation. A copied ID is not a namespace capability.
    if current.package!=prepared.namespace().package
        ||current.imports!=prepared.namespace().imports
        ||!prepared.matches_current_declaration_census(current){return false;}
    let (Some(saved_names),Some(current_names))=
        (selected.owner.source_names.as_ref(),owner.source_names.as_ref())else{return false;};
    let (Some(saved_owner),Some(current_owner))=
        (saved_names.original_declaration.as_ref(),current_names.original_declaration.as_ref())else{return false;};
    if saved_owner!=current_owner||saved_names.canonical!=current_names.canonical
        ||saved_names.binary!=current_names.binary
        ||expected_names.original_declaration.as_ref()!=Some(saved_owner)
        ||expected_names.canonical!=saved_names.canonical
        ||expected_names.binary!=saved_names.binary{return false;}
    // Resolve both signatures in the independently certified source universe.
    // Raw source parameters can use short names before type resolution.
    let saved_key=JavaCallableKey::source_method_for_owner(
        crate::java_signature::JavaOwnerKey::resolved_source(expected_names.canonical.clone()),expected_method);
    let current_key=JavaCallableKey::source_method_for_owner(
        crate::java_signature::JavaOwnerKey::resolved_source(current_names.canonical.clone()),method);
    saved_key==current_key&&original_unit_imports_are_closed(selected.unit)
}

/// A same-call raw protocol proof. This never lends the merged current or
/// physical receiver's type namespace to the original declaring method.
struct OriginalProtocolScope<'a> {
    units: Vec<&'a Program>,
    hierarchy: BoundHierarchy,
    rejected_owners: std::collections::BTreeSet<String>,
}
impl<'a> OriginalProtocolScope<'a> {
    fn bind(prepared: &'a PreparedOriginalTypeReplay) -> Option<Self> {
        let units = prepared.units().iter().collect::<Vec<_>>();
        if units.is_empty() { return None; }
        let owners = prepared.hierarchy_owner_scope();
        let (hierarchy, rejected) =
            BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, owners.as_ref());
        Some(Self {
            units,
            hierarchy,
            rejected_owners: rejected.into_iter().map(|(owner, _)| owner).collect(),
        })
    }

    fn decline(method: &MethodDecl, stage: &str) -> bool {
        #[cfg(test)]
        eprintln!("ORIGINAL_PROTOCOL_SCOPE_DECLINE:{}:{stage}", method.name);
        #[cfg(not(test))]
        let _ = (method, stage);
        false
    }

    fn revalidate(
        &mut self,
        original: crate::original_string_type_binding::PreparedOriginalMethod<'_>,
        record: &crate::java_spliterator_plan::SourceSpliteratorMethodTypes,
    ) -> bool {
        let Some(names) = original.owner.source_names.as_ref() else {
            return Self::decline(original.method, "missing_original_owner_identity");
        };
        let owner = names.canonical.as_str();
        if self.rejected_owners.contains(owner) {
            return Self::decline(original.method, "rejected_original_owner");
        }
        if record.original_context.is_none()
            || record.original_context != original.method.original_type_context {
            return Self::decline(original.method, "original_context_changed");
        }
        if !original_unit_imports_are_closed(original.unit) {
            return Self::decline(original.method, "original_import_scope_incomplete");
        }
        if !self.hierarchy.original_member_type_scope_complete(original.unit, owner) {
            return Self::decline(original.method, "original_member_type_scope_incomplete");
        }
        // Bind the saved declaration again, not its normalized resolved clone.
        // An unknown bound tree never equals a stored unknown by accident.
        let mut params = Vec::new();
        for param in &original.method.params {
            let Ok(bound) = self.hierarchy.bind_original_method_type(
                original.unit, owner, original.method, &param.ty,
            ) else { return Self::decline(original.method, "original_parameter_bind"); };
            params.push(Some(bound));
        }
        let Ok(result) = self.hierarchy.bind_original_method_type(
            original.unit, owner, original.method, &original.method.return_type,
        ) else { return Self::decline(original.method, "original_return_bind"); };
        if params != record.params || Some(result) != record.return_type {
            return Self::decline(original.method, "original_parameter_or_return_changed");
        }
        let accepted = match original.method.name.as_str() {
            "tryAdvance" | "forEachRemaining" => closed_action_uses(
                &self.units, original.unit, owner, original.method, &mut self.hierarchy,
            ),
            "trySplit" => closed_split_births(
                original.unit, owner, original.method, &mut self.hierarchy,
            ),
            _ => return Self::decline(original.method, "unsupported_protocol_role"),
        };
        if !accepted {
            return Self::decline(original.method, "original_closed_action_or_split_body");
        }
        true
    }
}

/// Current body/header replay only. Callers must separately retain the opaque
/// original native/source owner authority; strings/keys do not mint that proof.
pub(crate) fn selected_original_bodies_match(
    keys: &[JavaCallableKey],
    item_owner: &str,
    program: &Program,
    facts: &crate::facts::FactSet,
) -> bool {
    selected_original_bodies_match_with_original_types(keys,item_owner,program,facts,None)
}
pub(crate) fn selected_original_bodies_match_with_original_types(
    keys: &[JavaCallableKey],
    item_owner: &str,
    program: &Program,
    facts: &crate::facts::FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    macro_rules! decline {
        () => {{
            #[cfg(test)]
            eprintln!("BODY_REPLAY_DECLINE:{}", line!());
            return false;
        }};
    }
    if prepared.is_some_and(|saved|program.package!=saved.namespace().package || program.imports!=saved.namespace().imports || !saved.matches_current_declaration_census(program)) { decline!(); }
    if prepared.is_none() && !original_unit_imports_are_closed(program) { decline!(); }
    let current = all_types(program);
    let ancestry = &facts.source_spliterator_ancestry;
    // Do not let re-resolution in a changed current symbol universe replace
    // the independent original binding proof. This first slice declines
    // namespace changes rather than guessing whether a new shadow is benign.
    let mut seen = std::collections::BTreeSet::new();
    let mut seen_anonymous = std::collections::BTreeSet::new();
    for (ty, _) in &current {
        let Some(names) = ty.source_names.as_ref() else {
            // A compiler-lifted anonymous declaration has no Java named-owner
            // alias. Only the exact saved, independently certified original
            // type may be transparent to this named-provider census.
            if prepared.is_some_and(|saved|saved.contains_current_anonymous_type(ty))
                && seen_anonymous.insert(ty.name.clone()) { continue; }
            decline!();
        };
        if !seen.insert(names.canonical.clone())
            || !ancestry.declarations.contains_key(&names.canonical)
            || ancestry.blocked_owners.contains(&names.canonical)
            || ancestry.blocked_original_owners.contains(&names.canonical)
            || (prepared.is_none() && matches!(
                ty.name.rsplit('.').next(),
                Some("Objects" | "StreamSupport" | "Consumer")
            ))
        {
            decline!();
        }
        if ty.members.iter().any(|member| {
            matches!(member,Member::Field(field)
            if matches!(collision_key(&field.name).as_str(),"objects"|"streamsupport"))
        }) {
            decline!();
        }
        let mut fields = std::collections::BTreeSet::new();
        if ty.members.iter().any(|member|matches!(member,Member::Field(field)if !fields.insert(collision_key(&field.name)))){decline!();}
    }
    // Item identity/header is independently tied to its original source
    // declaration, not inferred from re-resolution or a rendered Rust name.
    let mut items = current.iter().filter(|(ty, _)| {
        ty.source_names
            .as_ref()
            .is_some_and(|n| n.canonical == *item_owner)
    });
    let Some((item, _)) = items.next() else {
        decline!();
    };
    if items.next().is_some() {
        decline!();
    }
    let Some(expected_context) = derive_original_header_context_with_original_types(facts,false,prepared).map(|owned|owned.program) else {
        decline!();
    };
    let expected_items = all_types(&expected_context);
    let mut expected_items = expected_items.iter().filter(|(ty, _)| {
        ty.source_names
            .as_ref()
            .is_some_and(|n| n.canonical == *item_owner)
    });
    let Some((expected_item, _)) = expected_items.next() else {
        decline!();
    };
    if expected_items.next().is_some() || !same_source_header(item, expected_item) {
        decline!();
    }
    // Prepared TYPE authority permits no blanket name exception. Every
    // selected protocol body must additionally pass its saved lexical proof.
    let mut original_protocol = match prepared {
        Some(saved) => match OriginalProtocolScope::bind(saved) {
            Some(scope) => Some(scope),
            None => { decline!(); }
        },
        None => None,
    };
    let mut protocol_roles = 0_u8;
    for candidate in keys {
        let mut methods = current.iter().flat_map(|(owner, _)| {
            owner.members.iter().filter_map(move |member| match member {
                Member::Method(method)
                    if JavaCallableKey::source_method_for_type(owner, method) == *candidate =>
                {
                    Some((*owner, method))
                }
                _ => None,
            })
        });
        let Some((owner, method)) = methods.next() else {
            decline!();
        };
        if methods.next().is_some() {
            decline!();
        }
        let Some(names) = owner.source_names.as_ref() else {
            decline!();
        };
        let Some(declaration) = facts
            .source_spliterator_ancestry
            .declarations
            .get(&names.canonical)
        else {
            decline!();
        };
        let mut records = declaration.method_types.iter().filter(|record| {
            record.declaration.slot() == candidate.slot()
                && record.start == method.span.start()
                && record.end == method.span.end()
        });
        let Some(record) = records.next() else {
            decline!();
        };
        if records.next().is_some()
            || record.original_context.is_none()
            || record.original_context != method.original_type_context
        {
            decline!();
        }
        let expected = all_types(&expected_context);
        let mut expected_owner = expected.iter().filter(|(expected, _)| {
            expected
                .source_names
                .as_ref()
                .is_some_and(|n| n.canonical == names.canonical)
        });
        let Some((expected_type, _)) = expected_owner.next() else {
            decline!();
        };
        if expected_owner.next().is_some() || !same_source_header(owner, expected_type) {
            decline!();
        }
        let mut expected = expected
            .iter()
            .filter(|(owner, _)| {
                owner
                    .source_names
                    .as_ref()
                    .is_some_and(|n| n.canonical == names.canonical)
            })
            .flat_map(|(owner, _)| {
                owner.members.iter().filter_map(|member| match member {
                    Member::Method(expected) if expected.span == method.span => Some(expected),
                    _ => None,
                })
            });
        let Some(expected_method) = expected.next() else {
            decline!();
        };
        if prepared.is_some_and(|prepared|!selected_method_unit_imports_are_closed(owner,method,program,prepared,expected_type,expected_method)){decline!();}
        if expected.next().is_some()
            || expected_method.body != method.body
            || expected_method.params != method.params
            || expected_method.return_type != method.return_type
        {
            decline!();
        }
        if let Some(scope) = &mut original_protocol {
            let role = match method.name.as_str() {
                "tryAdvance" => 1,
                "forEachRemaining" => 2,
                "trySplit" => 4,
                _ => { decline!(); }
            };
            if protocol_roles & role != 0 { decline!(); }
            protocol_roles |= role;
            let Some(id) = method.original_type_context.as_ref().and_then(|context|
                context.named_declaration_at(method.span, "method_declaration"))
            else { decline!(); };
            let Some(saved) = prepared.and_then(|p| p.selected_original_method(id))
            else { decline!(); };
            if !scope.revalidate(saved, record) { decline!(); }
        }
    }
    // This exception belongs only to the complete selected source protocol;
    // empty keys or a factory body cannot acquire native helper permission.
    if original_protocol.is_some() && protocol_roles != 7 { decline!(); }
    true
}

/// A current selected constructor receipt. It is still not an Item/Action or
/// body/copy certificate: lowering must obtain those independently in the same
/// final immutable frame before constructing a Managed provider.
pub(crate) struct ReplayedKnownFactory<'a> {
    pub provider: &'a TypeDecl,
    pub constructor: &'a crate::java_ir::ConstructorDecl,
    pub construction: &'a Expr,
    pub site: &'a KnownSourceFactorySite,
}
impl KnownSourceFactorySite {
    pub(crate) fn replay<'a>(
        &'a self,
        expression: &'a Expr,
        current_owner: &TypeDecl,
        method: &MethodDecl,
        program: &'a Program,
        facts: &crate::facts::FactSet,
    ) -> Option<ReplayedKnownFactory<'a>> {
        self.replay_with_original_types(expression,current_owner,method,program,facts,None)
    }
    pub(crate) fn replay_with_original_types<'a>(
        &'a self,
        expression: &'a Expr,
        current_owner: &TypeDecl,
        method: &MethodDecl,
        program: &'a Program,
        facts: &crate::facts::FactSet,
            prepared: Option<&PreparedOriginalTypeReplay>,
) -> Option<ReplayedKnownFactory<'a>> {
        if prepared.is_some_and(|saved|program.package!=saved.namespace().package || program.imports!=saved.namespace().imports || !saved.matches_current_declaration_census(program)){return None;}
        let caller = &current_owner.source_names.as_ref()?.canonical;
        let ancestry = &facts.source_spliterator_ancestry;
        if ancestry.blocked_owners.contains(caller)
            || ancestry.blocked_original_owners.contains(caller)
            || ancestry.blocked_owners.contains(&self.provider_owner)
            || ancestry
                .blocked_original_owners
                .contains(&self.provider_owner)
        {
            return None;
        }
        let declaration = ancestry.declarations.get(caller)?;
        if declaration
            .known_factory_sites
            .iter()
            .filter(|site| *site == self)
            .count()
            != 1
            || self.original_context.is_none()
            || self.original_context != method.original_type_context
            || self.caller_start != method.span.start()
            || self.caller_end != method.span.end()
        {
            return None;
        }
        // A copied span/context cannot authorize a changed caller scope.
        let owned_context=derive_original_header_context_with_original_types(facts,true,prepared)?;
        let expected_context=&owned_context.program;
        let expected_owners = all_types(&expected_context);
        let mut expected_owners = expected_owners.iter().filter(|(owner, _)| {
            owner
                .source_names
                .as_ref()
                .is_some_and(|names| &names.canonical == caller)
        });
        let (expected_owner, _) = expected_owners.next()?;
        if expected_owners.next().is_some() || !same_source_header_with_owned_derivation(current_owner, expected_owner,program,&owned_context,facts) {
            return None;
        }
        let mut expected_methods =
            expected_owner
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(expected) if expected.span == method.span => Some(expected),
                    _ => None,
                });
        let expected = expected_methods.next()?;
        if prepared.is_some_and(|saved|!selected_method_unit_imports_are_closed(current_owner,method,program,saved,expected_owner,expected)){return None;}
        if expected_methods.next().is_some()
            || expected.body != method.body
            || expected.params != method.params
            || expected.return_type != method.return_type
            || expected.type_params != method.type_params
            || expected.type_param_bounds != method.type_param_bounds
            || expected.modifiers != method.modifiers
            || expected.throws != method.throws
        {
            return None;
        }
        // Syntax identity alone cannot authorize a detached edited argument
        // tree passed beside the unchanged MethodDecl. Join this exact use
        // back to the complete current body already replayed above.
        let Stmt::Return(Some(current_return))=method.body.as_ref()?.statements.last()? else{return None;};
        if current_return!=expression{return None;}
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            type_args,
            ..
        } = expression
        else {
            return None;
        };
        if !matches!(receiver.as_ref(), Expr::Var(name, _) if name == &self.static_receiver)
            || name != &self.factory_method
            || !type_args.is_empty()
            || args.len() != 2
            || args[1] != Expr::Literal(Literal::Bool(false))
        {
            return None;
        }
        let Expr::New {
            origin,
            args: actual_args,
            body: None,
            qualifier: None,
            infer_type_arguments: false,
            resolved: Some(selected),
            ..
        } = &args[0]
        else {
            return None;
        };
        let span = origin.source_span()?;
        if (span.start(), span.end()) != (self.new_start, self.new_end)
            || actual_args
                .iter()
                .map(|arg|stable_argument(arg,method.original_type_context.as_deref(),span))
                .collect::<Option<Vec<_>>>()
                .as_ref()
                != Some(self.replay_arguments.as_ref()?)
        {
            return None;
        }
        let types = all_types(program);
        let mut candidates = types.iter().filter(|(ty, canonical)| {
            ty.source_names
                .as_ref()
                .is_some_and(|names| names.canonical == self.provider_owner)
                && canonical == &self.provider_owner
        });
        let (provider, _) = candidates.next()?;
        if candidates.next().is_some()
            || selected.declaring_type != provider.name
            || selected.params.len() != self.constructor_arity
        {
            return None;
        }
        let JavaType::Named {
            name,
            args: applied,
        } = &selected.constructed_type
        else {
            return None;
        };
        if name != &provider.name || !applied.is_empty() {
            return None;
        }
        let mut constructors = provider.members.iter().filter_map(|member| match member {
            Member::Constructor(ctor)
                if ctor.span.start() == self.constructor_start
                    && ctor.span.end() == self.constructor_end =>
            {
                Some(ctor)
            }
            _ => None,
        });
        let constructor = constructors.next()?;
        if constructors.next().is_some()
            || constructor.params.len() != self.constructor_arity
            || crate::java_signature::source_constructor_rust_name(provider, constructor)
                != selected.rust_name
        {
            return None;
        }
        let expected_providers = all_types(&expected_context);
        let mut expected_providers = expected_providers.iter().filter(|(owner, _)| {
            owner
                .source_names
                .as_ref()
                .is_some_and(|names| names.canonical == self.provider_owner)
        });
        let (expected_provider, _) = expected_providers.next()?;
        if expected_providers.next().is_some() || !same_source_header(provider, expected_provider) {
            return None;
        }
        let mut expected_ctors =
            expected_provider
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Constructor(expected) if expected.span == constructor.span => {
                        Some(expected)
                    }
                    _ => None,
                });
        let expected_ctor = expected_ctors.next()?;
        if expected_ctors.next().is_some()
            || expected_ctor.body != constructor.body
            || expected_ctor.params != constructor.params
            || constructor.original_type_context.is_none()
            || expected_ctor.original_type_context != constructor.original_type_context
        {
            return None;
        }
        Some(ReplayedKnownFactory {
            provider,
            constructor,
            construction: &args[0],
            site: self,
        })
    }
}

/// Implicit eager calls of the *two-argument* native stream birth. This is
/// semantic exception-graph metadata, never permission to emit a factory.
/// Supplier overloads, ordinary public ingress and pending WRITE frames do
/// not appear. Revalidate the current original/body and final Item receipt.
pub(crate) fn install_eager_birth_effects(
    program:&Program,facts:&crate::facts::FactSet,signatures:&crate::signature::SignaturePlan,
    representations:&crate::representation::RepresentationPlan,graph:&mut crate::usage::CallGraph,
){
    install_eager_birth_effects_with_original_types(program,facts,signatures,representations,graph,None)
}
pub(crate) fn install_eager_birth_effects_with_original_types(
    program:&Program,facts:&crate::facts::FactSet,signatures:&crate::signature::SignaturePlan,
    representations:&crate::representation::RepresentationPlan,graph:&mut crate::usage::CallGraph,
    prepared: Option<&PreparedOriginalTypeReplay>,
){
    use crate::java_spliterator_plan::SpliteratorOperation as Op;
    let declarations=all_types(program);
    let sites=facts.source_spliterator_ancestry.declarations.values()
        .flat_map(|decl|decl.known_factory_sites.iter()).filter(|site|site.factory_method=="stream"
            ||site.declared_primitive_stream_item().is_some()).collect::<Vec<_>>();
    for (owner,method) in effective_methods_for_metadata(program,&sites) {
            let Some(body)=select_body_for_emission(owner,&method,program,&[program],facts,prepared)else{continue;};
            let Some(Stmt::Return(Some(expr)))=method.body.as_ref().and_then(|body|body.statements.last())else{continue;};
            let mut selected=sites.iter().filter_map(|site|body.replay_factory(site,expr,program,facts,prepared,&[program]));
            let Some(birth)=selected.next()else{continue;};if selected.next().is_some(){continue;}
            let mut plans=signatures.native_contract_inventory().source_spliterator_plans.iter().filter(|plan|plan.owner==birth.provider.name);
            let Some(plan)=plans.next()else{continue;};if plans.next().is_some(){continue;}
            let primitive=birth.site.declared_primitive_stream_item();
            if primitive.is_some_and(|primitive|!primitive_factory_protocol_is_current(primitive,plan,program,facts,prepared)){continue;}
            let Some(split)=plan.selected_operation(Op::Split)else{continue;};
            let mut split_methods=declarations.iter().flat_map(|(ty,_)|ty.members.iter().filter_map(move|member|match member{
                Member::Method(method) if JavaCallableKey::source_method_for_type(ty,method)==split.declaration=>Some((*ty,method)),_=>None,
            }));
            let Some((split_owner,split_method))=split_methods.next()else{continue;};if split_methods.next().is_some(){continue;}
            let Some(split_slot)=signatures.method_signature(split_owner,split_method).and_then(|signature|signature.return_shape())else{continue;};
            if primitive.is_none() && !crate::java_consumer_write::source_view_matches_selected_provider_with_original_types(split_slot,plan,program,facts,prepared){continue;}
            let Some(item)=plan.native_item_slot.as_ref()else{continue;};
            let kind=match primitive {
                Some(crate::java_ir::PrimitiveType::Int)=>crate::java_spliterator_shape::NativeSpliteratorKind::Int,
                Some(crate::java_ir::PrimitiveType::Long)=>crate::java_spliterator_shape::NativeSpliteratorKind::Long,
                Some(crate::java_ir::PrimitiveType::Double)=>crate::java_spliterator_shape::NativeSpliteratorKind::Double,
                Some(_)=>continue,
                None=>crate::java_spliterator_shape::NativeSpliteratorKind::Object,
            };
            let Some(shapes)=crate::java_spliterator_shape::native_view_protocol_shapes_for_source_split(
                kind,item,split_slot,facts,representations,
            )else{continue;};
            if primitive.is_none() && crate::java_consumer_write::checked_input_contract(&shapes.action,facts,representations).is_none(){continue;}
            let Some(characteristics)=plan.selected_operation(Op::Characteristics)else{continue;};
            let mut methods=declarations.iter().flat_map(|(ty,_)|ty.members.iter().filter_map(move|member|match member{
                Member::Method(method) if JavaCallableKey::source_method_for_type(ty,method)==characteristics.declaration=>Some((*ty,method)),_=>None,
            }));
            let Some((declaring,characteristics))=methods.next()else{continue;};if methods.next().is_some(){continue;}
            graph.record_native_stream_birth(
                crate::usage::CallableKey::source_method_for_type(owner,&method),
                crate::usage::CallableKey::source_method_for_type(declaring,characteristics),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sites(source: &str) -> Vec<KnownSourceFactorySite> {
        let unit = crate::parser::parse_java_source(source).program;
        let facts = crate::java_spliterator_plan::collect_original_units(&[&unit]);
        facts
            .declarations
            .values()
            .flat_map(|d| d.known_factory_sites.clone())
            .collect()
    }
    fn primitive_factory_source(stream: &str, action: &str, facet: &str, scalar: &str, factory: &str) -> String {
        format!(r#"
import java.util.Objects;
import java.util.Spliterator;
import java.util.function.{action};
import java.util.stream.{stream};
import java.util.stream.StreamSupport;
class CursorState {{
    long position;
    final long end;
    CursorState(long end) {{ this.end=end; }}
}}
class Cursor extends CursorState implements Spliterator.{facet} {{
    Cursor(long end) {{ super(end); }}
    public boolean tryAdvance({action} action) {{
        Objects.requireNonNull(action);
        if(position>=end) return false;
        long value=position++;
        action.accept(({scalar})value);
        return true;
    }}
    public void forEachRemaining({action} action) {{
        Objects.requireNonNull(action);
        long value=position;
        position=end;
        while(value<end) {{ action.accept(({scalar})value); value++; }}
    }}
    public Spliterator.{facet} trySplit() {{ return null; }}
    public long estimateSize() {{ return end-position; }}
    public int characteristics() {{
        Api.flags++;
        if(end<0) throw new IllegalStateException("flags");
        return Spliterator.SIZED|Spliterator.SUBSIZED|Spliterator.NONNULL;
    }}
}}
class Api {{
    static int flags;
    static {stream} make(long n) {{ return StreamSupport.{factory}(new Cursor(n),false); }}
}}
"#)
    }

    pub(super) fn primitive_poly_factory_source(stream: &str, action: &str, facet: &str,
        scalar: &str, factory: &str, function: &str, operation: &str) -> String {
        format!(r#"
import java.util.Objects;
import java.util.Spliterator;
import java.util.function.{action};
import java.util.function.{function};
import java.util.stream.{stream};
import java.util.stream.StreamSupport;
interface BaseProvider {{
    {scalar} {operation}();
    {scalar} {operation}({scalar} origin, {scalar} bound);
}}
interface Provider extends BaseProvider {{
    default {stream} make(long n) {{
        return StreamSupport.{factory}(new Cursor(0,n,this,BaseProvider::{operation}),false);
    }}
    default {stream} bounded(long n, {scalar} origin, {scalar} bound) {{
        return StreamSupport.{factory}(new Cursor(0,n,this,rng -> rng.{operation}(origin,bound)),false);
    }}
}}
class CursorState {{
    long position;
    final long end;
    CursorState(long start,long end) {{ position=start;this.end=end; }}
}}
class Cursor extends CursorState implements Spliterator.{facet} {{
    final Provider source;
    final {function}<Provider> gen;
    Cursor(long start,long end,Provider source,{function}<Provider> gen) {{
        super(start,end);this.source=source;this.gen=gen;
    }}
    public boolean tryAdvance({action} action) {{
        Objects.requireNonNull(action);
        if(position>=end) return false;
        position++;
        action.accept(gen.{operation}(source));
        return true;
    }}
    public void forEachRemaining({action} action) {{
        Objects.requireNonNull(action);
        long p=position;position=end;
        while(p<end) {{ action.accept(gen.{operation}(source)); p++; }}
    }}
    public Spliterator.{facet} trySplit() {{return null;}}
    public long estimateSize() {{return end-position;}}
    public int characteristics() {{return Spliterator.SIZED|Spliterator.NONNULL;}}
}}
"#).replace(&format!("gen.{operation}("),&format!("gen.{}(",match scalar{"int"=>"applyAsInt","long"=>"applyAsLong",_=>"applyAsDouble"}))
    }

    fn assert_primitive_provider_certificate(source:&str,context_owner:&str,method:&str) {
        let (program,_,facts,_,_,_)=crate::lower::publication_test_context(
            vec![("PrimitiveFactory.java",source)],context_owner,method);
        let cursor=crate::flattened_state_base::exact_declaration(program,"Cursor").expect("actual prepared SOURCE Cursor");
        let certificate=crate::flattened_state_base::flattened_state_base_certificate(cursor,program,facts)
            .expect("pure constructor and actual primitive state base must certify owning provider publication");
        assert_eq!(certificate.ancestors,vec!["CursorState".to_string()]);
        assert!(facts.storage_placement_for(&cursor.name).shared(),"actual joint solve must retain the provider header");
        // Absence of inheritance and an observable constructor callback do not
        // borrow the certified demand merely because the facet is primitive.
        let mut no_base=cursor.clone();no_base.extends=None;
        assert!(crate::flattened_state_base::flattened_state_base_certificate(&no_base,program,facts).is_none());
        let mut impure=cursor.clone();
        let constructor=impure.members.iter_mut().find_map(|member|match member {
            Member::Constructor(ctor)=>Some(ctor),_=>None,
        }).expect("actual selected constructor");
        let parsed=crate::parser::parse_java_source("class Impure { Impure(){touch();} void touch(){} }");
        assert!(!parsed.diagnostics.has_errors());
        let callback=parsed.program.types[0].members.iter().find_map(|member|match member {
            Member::Constructor(ctor)=>ctor.body.as_ref().and_then(|body|body.statements.last()).cloned(),_=>None,
        }).expect("real Java constructor callback statement");
        constructor.body.as_mut().unwrap().statements.push(callback);
        assert!(crate::flattened_state_base::flattened_state_base_certificate(&impure,program,facts).is_none());
    }

    #[test]
    fn primitive_source_default_factories_replay_original_poly_arguments() {
        for (stream,action,facet,scalar,factory,function,operation) in [
            ("IntStream","IntConsumer","OfInt","int","intStream","ToIntFunction","nextInt"),
            ("LongStream","LongConsumer","OfLong","long","longStream","ToLongFunction","nextLong"),
            ("DoubleStream","DoubleConsumer","OfDouble","double","doubleStream","ToDoubleFunction","nextDouble"),
        ] {
            let source=primitive_poly_factory_source(stream,action,facet,scalar,factory,function,operation);
            let saved=sites(&source);assert_eq!(saved.len(),2);
            assert!(saved.iter().all(|site|site.replay_arguments.as_ref().is_some_and(|args|
                args.len()==4&&matches!(args.last(),Some(StableArgument::Functional(_))))),"real four-argument constructor poly sites must be captured: {saved:?}");
            if scalar=="int" { assert_primitive_provider_certificate(&source,"Provider","make"); }
            let emitted=crate::lower::publication_test_lower_owner(vec![("Provider.java",source.as_str())],"Provider","make","Provider");
            let start=emitted.find("pub trait Provider").expect("actual SOURCE Provider trait");
            let owner=&emitted[start..];
            for name in ["make","bounded"] {
                let method=owner.split(&format!("fn {name}(")).nth(1).expect("actual SOURCE default body").split("\n    fn ").next().unwrap();
                assert!(method.contains("::from_write_source")&&method.contains("into_owned_traversal_result"),"{stream}/{name}: {method}");
                assert_eq!(method.matches("let __java_primitive_source_owner =").count(),1,"{method}");
                assert_eq!(method.matches("Cursor::new(").count(),1,"{method}");
                assert!(method.contains("clone_box(self)")&&method.contains("from_shared_fallible_fn"),"retain the SOURCE this header and actual typed generator: {method}");
                assert!(!method.contains("StreamSupport::")&&!method.contains("compile_error!"),"{method}");
            }
        }
    }

    #[test]
    fn primitive_source_factories_emit_owned_scalar_traversals_and_eager_effects() {
        use crate::java_ir::PrimitiveType;
        for (stream,action,facet,scalar,factory,primitive) in [
            ("IntStream","IntConsumer","OfInt","int","intStream",PrimitiveType::Int),
            ("LongStream","LongConsumer","OfLong","long","longStream",PrimitiveType::Long),
            ("DoubleStream","DoubleConsumer","OfDouble","double","doubleStream",PrimitiveType::Double),
        ] {
            let source=primitive_factory_source(stream,action,facet,scalar,factory);
            let selected=sites(&source);assert_eq!(selected.len(),1);
            assert_eq!(selected[0].declared_primitive_stream_item(),Some(primitive));
            // This helper performs the genuine owned original analysis and
            // complete joint solve, then lowers the actual SOURCE Api owner.
            if scalar=="int" { assert_primitive_provider_certificate(&source,"Api","make"); }
            let emitted=crate::lower::publication_test_lower_owner(vec![("Api.java",source.as_str())],"Api","make","Api");
            let owner=emitted.split("impl Api {").nth(1).expect("SOURCE Api implementation");
            let method=owner.split("pub fn make(").nth(1).expect("actual SOURCE make").split("\n    pub fn ").next().unwrap();
            assert!(method.contains("Result<JavaStream<"),"throwing eager characteristics must reach the factory signature: {method}");
            assert!(method.contains("::from_write_source")&&method.contains("JavaLocalManagedSpliterator<"),"{method}");
            assert!(method.contains("JavaLocalSpliterator<"),"ordinary primitive Split ABI must remain: {method}");
            assert_eq!(method.matches("let __java_primitive_source_owner =").count(),1,"{method}");
            assert_eq!(method.matches("Cursor::new(").count(),1,"constructor must run once before characteristics: {method}");
            assert_eq!(method.matches("into_owned_traversal_result()").count(),1,"{method}");
            assert!(method.contains("into_owned_traversal_result()?"),"eager source failure must complete once: {method}");
            assert!(!method.contains("StreamSupport::")&&!method.contains("compile_error!")&&!method.contains("uncaught Java exception"),"{method}");
        }
    }

    #[test]
    fn primitive_source_factory_return_and_action_scope_are_not_name_proofs() {
        let source=primitive_factory_source("IntStream","IntConsumer","OfInt","int","intStream");
        assert_eq!(sites(&source)[0].declared_primitive_stream_item(),Some(crate::java_ir::PrimitiveType::Int));
        let wrong_return=source.replace("static IntStream make", "static Object make");
        assert_eq!(sites(&wrong_return)[0].declared_primitive_stream_item(),None,"factory spelling cannot prove its declared result");
        let source_factory=source.replace("import java.util.stream.StreamSupport;", "class StreamSupport {static IntStream intStream(Cursor c,boolean parallel){return null;}}");
        assert!(sites(&source_factory).is_empty(),"SOURCE static factory cannot borrow a native descriptor");
        let foreign=source.replace("import java.util.function.IntConsumer;", "import foreign.IntConsumer;");
        let escaped=source.replace("long value=position++;", "Object escaped=action;long value=position++;");
        for text in [foreign,escaped.clone()] {
            let parsed=crate::parser::parse_java_source(&text);
            let evidence=crate::java_spliterator_plan::collect_original_units(&[&parsed.program]);
            let cursor=evidence.declarations.get("Cursor").expect("actual original cursor declaration");
            let advance=cursor.method_types.iter().find(|method|method.declaration.java_name()=="tryAdvance");
            // A foreign type may decline the whole selected descriptor; an
            // escaped native action must retain a row with a negative proof.
            assert!(advance.is_none_or(|method|!method.closed_action_uses),"{advance:?}");
        }
        let emitted=crate::lower::publication_test_lower_owner(vec![("Api.java",escaped.as_str())],"Api","make","Api");
        let owner=emitted.split("impl Api {").nth(1).expect("SOURCE Api implementation");
        let method=owner.split("pub fn make(").nth(1).expect("actual SOURCE make").split("\n    pub fn ").next().unwrap();
        assert!(method.contains("selected native primitive SOURCE stream factory requires current closed Action"),"selected but unproved transport must be explicitly refused: {method}");
        assert!(!method.contains("::from_write_source")&&!method.contains("StreamSupport::"),"{method}");
    }

    #[test]
    fn primitive_source_factory_backend_replacements_cannot_reuse_builtin_transport() {
        use crate::facts::{FactProvenance,ExternalCrateTypeMappingFact,ExternalCrateConstructorMappingFact,ExternalRustResultFact};
        use crate::java_ir::PrimitiveType;
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        for primitive in [PrimitiveType::Int,PrimitiveType::Long,PrimitiveType::Double] {
            assert!(primitive_factory_default_backend(primitive,&facts));
            for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
                for owner in ["java.util.stream.StreamSupport","java.util.Spliterator.OfPrimitive","java.util.function.IntConsumer"] {
                    let mut replaced=facts.clone();
                    replaced.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact{type_name:owner.into(),rust_type_name:owner.rsplit('.').next().unwrap().into(),reference_identity_method:None,provenance});
                    if owner!="java.util.function.IntConsumer"||primitive==PrimitiveType::Int {
                        assert!(!primitive_factory_default_backend(primitive,&replaced),"{owner}/{primitive:?}/{provenance:?}");
                    }
                }
                let mut replaced=facts.clone();replaced.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact{
                    pack_name:None,type_name:"java.util.stream.StreamSupport".into(),arg_count:0,rust_type_name:Some("StreamSupport".into()),rust_name:"new".into(),provenance});
                assert!(!primitive_factory_default_backend(primitive,&replaced));
                let mut replaced=facts.clone();replaced.external_rust_result_facts.push(ExternalRustResultFact{
                    receiver_type:Some("java.util.Spliterator.OfPrimitive".into()),method_name:"tryAdvance".into(),arg_count:Some(1),returns_result:false,provenance});
                assert!(!primitive_factory_default_backend(primitive,&replaced));
                let factory=match primitive {PrimitiveType::Int=>"intStream",PrimitiveType::Long=>"longStream",_=>"doubleStream"};
                let mut replaced=facts.clone();replaced.external_rust_result_facts.push(ExternalRustResultFact{
                    receiver_type:Some("java.util.stream.StreamSupport".into()),method_name:factory.into(),arg_count:Some(2),returns_result:false,provenance});
                assert!(!primitive_factory_default_backend(primitive,&replaced));
            }
        }
    }
    #[test]
    fn known_source_factory_result_schema_requires_original_native_stream_item(){
        let body="interface Item {} class Api { RESULT make(){return StreamSupport.stream(new Cursor(1),false);} }";
        let native_prefix=PREFIX.replacen("import java.util.stream.StreamSupport;", "import java.util.stream.StreamSupport; import java.util.stream.Stream;",1);
        let source=format!("{native_prefix} {}",body.replace("RESULT","Stream<Item>"));
        let selected=sites(&source);assert_eq!(selected.len(),1);
        assert_eq!(selected[0].declared_stream_item_owner(),Some("Item"));
        for source in [format!("{PREFIX} {}",body.replace("RESULT","Object")),
            format!("{} {}",PREFIX.replacen("import java.util.stream.StreamSupport;", "import java.util.stream.StreamSupport; import q.Stream;",1),body.replace("RESULT","Stream<Item>"))] {
            let selected=sites(&source);assert_eq!(selected.len(),1);
            assert_eq!(selected[0].declared_stream_item_owner(),None);
        }
    }
    fn inherited_header_fixture(base_extra:bool)->(OriginalHeaderContext,crate::facts::FactSet,TypeDecl){
        let base=include_str!("../tests/fixtures/inherited_factory_header/Base.java");
        let base=if base_extra{base.replace("long nextLong();","long nextLong(); default long stable(){return 1;}")}else{base.into()};
        let mut units=[base,include_str!("../tests/fixtures/inherited_factory_header/Item.java").into(),include_str!("../tests/fixtures/inherited_factory_header/Support.java").into()].iter().map(|source|{
            let mut parsed=crate::parser::parse_java_source(source);crate::prepare_program_after_parse(&mut parsed.program,source);parsed.program
        }).collect::<Vec<_>>();
        let mut facts=crate::facts::FactSet::default();facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&units.iter().collect::<Vec<_>>());
        let owned=derive_original_header_context(&facts,true).unwrap();
        let symbols=crate::resolve::source_symbols_from_canonical_program(&owned.program);
        let parsed=units.remove(1);let resolved=crate::resolve::resolve_program_with_source_symbols_and_facts(&parsed,Default::default(),&symbols,&facts);
        assert!(!resolved.diagnostics.has_errors());let actual=resolved.program.types.into_iter().find(|ty|ty.name=="Item").unwrap();
        (owned,facts,actual)
    }
    fn header_item(owned:&OriginalHeaderContext)->&TypeDecl{all_types(&owned.program).into_iter().find(|(_,owner)|owner=="p.Item").unwrap().0}
    #[test]
    fn known_source_inherited_header_accepts_only_owned_source_derivation(){
        let(owned,facts,actual)=inherited_header_fixture(false);let expected=header_item(&owned);
        assert!(!same_source_header(&actual,expected),"real per-file header omits a global derived row");
        assert!(same_source_header_with_owned_derivation(&actual,expected,&owned.program,&owned,&facts));
        let mut missing=actual.clone();missing.source_names.as_mut().unwrap().original_declaration=None;
        assert!(!same_source_header_with_owned_derivation(&missing,expected,&owned.program,&owned,&facts));
        let mut forged=actual.clone();let method=forged.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="stream"=>Some(m),_=>None}).unwrap();method.modifiers.push(crate::java_ir::Modifier::InheritedContract);
        assert!(!same_source_header_with_owned_derivation(&forged,expected,&owned.program,&owned,&facts));
        let mut altered=expected.clone();let method=altered.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)=>Some(m),_=>None}).unwrap();method.return_type=JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        assert!(!same_source_header_with_owned_derivation(&altered,expected,&owned.program,&owned,&facts));
        let mut forged_abstract=actual.clone();let own=forged_abstract.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="split"=>Some(m),_=>None}).unwrap();own.modifiers.push(crate::java_ir::Modifier::InheritedContract);
        assert!(!same_source_header_with_owned_derivation(&forged_abstract,expected,&owned.program,&owned,&facts),"bodyless own declaration is not a derived parent contract");
        let mut wrong_parent_context=expected.clone();let inherited=wrong_parent_context.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)=>Some(m),_=>None}).unwrap();inherited.original_type_context=actual.members.iter().find_map(|member|match member{Member::Method(m)=>m.original_type_context.clone(),_=>None});
        assert!(!same_source_header_with_owned_derivation(&wrong_parent_context,expected,&owned.program,&owned,&facts));
        let inherited=expected.members.iter().find_map(|member|match member{Member::Method(method)if method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)=>Some(method.clone()),_=>None}).unwrap();
        let mut duplicate=actual.clone();duplicate.members.push(Member::Method(inherited.clone()));duplicate.members.push(Member::Method(inherited));
        assert!(!same_source_header_with_owned_derivation(&duplicate,expected,&owned.program,&owned,&facts),"each valid derived callable may appear only once");
        let mut blocked=facts.clone();blocked.source_spliterator_ancestry.blocked_original_owners.insert("p.Base".into());
        assert!(!same_source_header_with_owned_derivation(&actual,expected,&owned.program,&owned,&blocked));
    }
    #[test]
    fn known_source_inherited_header_rejects_parent_body_edge_and_origin_changes(){
        let(owned,facts,actual)=inherited_header_fixture(true);let expected=header_item(&owned);
        assert!(same_source_header_with_owned_derivation(&actual,expected,&owned.program,&owned,&facts));
        assert!(same_source_header_with_owned_derivation(expected,expected,&owned.program,&owned,&facts),"unchanged full source header still validates its parent derivation");
        for mode in 0..4 {
            let mut changed=owned.program.clone();let parent=changed.types.iter_mut().find(|ty|ty.name=="Base").unwrap();
            match mode {
                0=>{let method=parent.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="stable"=>Some(m),_=>None}).unwrap();method.body.as_mut().unwrap().statements.clear();},
                1=>parent.extends=Some("Foreign".into()),
                2=>parent.source_names.as_mut().unwrap().original_declaration=None,
                _=>{let body=parent.members.iter().find_map(|member|match member{Member::Method(m)if m.name=="stable"=>m.body.clone(),_=>None}).unwrap();let method=parent.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="nextLong"=>Some(m),_=>None}).unwrap();method.modifiers.retain(|m|m!=&crate::java_ir::Modifier::Abstract);method.body=Some(body);},
            }
            assert!(!same_source_header_with_owned_derivation(&actual,expected,&changed,&owned,&facts),"parent mutation {mode}");
            assert!(!same_source_header_with_owned_derivation(expected,expected,&changed,&owned,&facts),"cached full leaf must replay parent mutation {mode}");
        }
    }
    #[test]
    fn known_source_inherited_header_keeps_exact_native_only_contract_path(){
        let source="interface Task extends Runnable {}";
        let mut parsed=crate::parser::parse_java_source(source);crate::prepare_program_after_parse(&mut parsed.program,source);
        let mut facts=crate::facts::FactSet::default();facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&[&parsed.program]);
        let owned=derive_original_header_context(&facts,true).unwrap();let task=&owned.program.types[0];
        let derived=task.members.iter().filter_map(|member|match member{Member::Method(method)if method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract)=>Some(method),_=>None}).collect::<Vec<_>>();
        assert_eq!(derived.len(),1);assert!(derived[0].original_type_context.is_none());
        assert!(same_source_header_with_owned_derivation(task,task,&owned.program,&owned,&facts),"exact native product does not require an owned JDK source parent");
    }
    const PREFIX: &str =
        "import java.util.stream.StreamSupport; class Cursor { Cursor(long n) {} } ";
    #[test]
    fn known_source_factory_site_records_exact_original_birth() {
        let source = format!(
            "{PREFIX} class Api {{ Object make(long n) {{ return StreamSupport.stream(new Cursor(n), false); }} }}"
        );
        let found = sites(&source);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].provider_owner, "Cursor");
        assert_eq!(
            &source[found[0].new_start..found[0].new_end],
            "new Cursor(n)"
        );
        assert_eq!(found[0].factory_method, "stream");
    }
    #[test]
    fn known_source_factory_site_rejects_foreign_source_and_value_owners() {
        for source in [
            "import foreign.StreamSupport; class Cursor {Cursor(long n){}} class Api {Object f(long n){return StreamSupport.stream(new Cursor(n),false);}}".to_string(),
            format!("{PREFIX} class Api {{static class StreamSupport {{}} Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"),
            format!("{PREFIX} class Api {{Object f(Object StreamSupport,long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"),
            format!("{PREFIX} class Api {{Object stream_support; Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"),
            format!("{PREFIX} class Api<StreamSupport> {{Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"),
        ] {assert!(sites(&source).is_empty(),"{source}");}
    }
    #[test]
    fn known_source_factory_site_rejects_unknown_inherited_scope_and_method_binder() {
        for owner in ["class Api extends foreign.Parent", "class Api"] {
            let binder = if owner == "class Api" {
                "<StreamSupport> "
            } else {
                ""
            };
            let source = format!(
                "{PREFIX}{owner} {{{binder}Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"
            );
            assert!(sites(&source).is_empty());
        }
    }
    #[test]
    fn known_source_factory_site_keeps_unknown_producer_parallel_and_overloads_closed() {
        for source in [
            format!("{PREFIX}class Api {{Object f(Cursor c){{return StreamSupport.stream(c,false);}}}}"),
            format!("{PREFIX}class Api {{Object f(long n){{return StreamSupport.stream(new Cursor(n),true);}}}}"),
            format!("{PREFIX}class Api {{Object f(long n,boolean p){{return StreamSupport.stream(new Cursor(n),p);}}}}"),
            "import java.util.stream.StreamSupport; class Cursor {Cursor(long n){} Cursor(int n){}} class Api {Object f(long n){return StreamSupport.stream(new Cursor(n),false);}}".to_string(),
        ] {assert!(sites(&source).is_empty(),"{source}");}
    }
    #[test]
    fn known_source_factory_site_never_replays_synthetic_new_or_changed_declaration() {
        let source = format!(
            "{PREFIX}class Api {{Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"
        );
        let mut unit = crate::parser::parse_java_source(&source).program;
        let original = crate::java_spliterator_plan::collect_original_units(&[&unit]);
        let Member::Method(method) = &mut unit.types[1].members[0] else {
            panic!()
        };
        let Stmt::Return(Some(Expr::Call { args, .. })) =
            &mut method.body.as_mut().unwrap().statements[0]
        else {
            panic!()
        };
        let Expr::New { origin, .. } = &mut args[0] else {
            panic!()
        };
        *origin = Default::default();
        let changed = crate::java_spliterator_plan::collect_original_units(&[&unit]);
        assert!(changed.declarations["Api"].known_factory_sites.is_empty());
        let mut merged = original;
        merged.extend_from(changed);
        assert!(merged.blocked_owners.contains("Api"));
    }
    #[test]
    fn known_source_factory_site_replays_current_selected_constructor_and_arguments() {
        let source = format!(
            "{PREFIX} class Api {{Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}"
        );
        let mut parsed = crate::parser::parse_java_source(&source);
        crate::java_naming::record_source_type_names(
            parsed.program.package.as_deref(),
            &mut parsed.program.types,
        );
        let ancestry = crate::java_spliterator_plan::collect_original_units(&[&parsed.program]);
        let mut facts = crate::facts::FactSet::default();
        facts.source_spliterator_ancestry = ancestry;
        let current = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics).program;
        let owner = &current.types[1];
        let Member::Method(method) = &owner.members[0] else {
            panic!()
        };
        let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!()
        };
        let site = &facts.source_spliterator_ancestry.declarations["Api"].known_factory_sites[0];
        assert!(site.replay(call, owner, method, &current, &facts).is_some());
        let mut changed = call.clone();
        let Expr::Call { args, .. } = &mut changed else {
            panic!()
        };
        let Expr::New { args, .. } = &mut args[0] else {
            panic!()
        };
        args[0] = Expr::Literal(Literal::Long(9));
        assert!(
            site.replay(&changed, owner, method, &current, &facts)
                .is_none(),
            "same source span cannot authorize changed arguments"
        );
        let mut missing = method.clone();
        missing.original_type_context = None;
        assert!(
            site.replay(call, owner, &missing, &current, &facts)
                .is_none()
        );
        let mut blocked = facts.clone();
        blocked
            .source_spliterator_ancestry
            .blocked_original_owners
            .insert("Cursor".into());
        assert!(
            site.replay(call, owner, method, &current, &blocked)
                .is_none()
        );
        let mut wrong = call.clone();
        let Expr::Call { args, .. } = &mut wrong else {
            panic!()
        };
        let Expr::New {
            resolved: Some(selected),
            ..
        } = &mut args[0]
        else {
            panic!()
        };
        selected.declaring_type = "Other".into();
        assert!(
            site.replay(&wrong, owner, method, &current, &facts)
                .is_none()
        );
    }

    /// Private entry diagnostic: the environment points at the separately
    /// hash-guarded untouched client-api source root. Never silently skip it.
    #[test]
    #[ignore = "requires separately verified pinned RNG client-api source root"]
    fn known_source_factory_site_pinned_rng_capture() {
        let root = std::path::PathBuf::from(
            std::env::var("RNG_FACTORY_DIAGNOSTIC_SOURCE_ROOT")
                .expect("explicit pinned source root"),
        );
        let mut paths = Vec::new();
        fn walk(dir: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, paths)
                } else if path.extension().is_some_and(|e| e == "java") {
                    paths.push(path)
                }
            }
        }
        walk(&root, &mut paths);
        paths.sort();
        assert_eq!(paths.len(), 8);
        let parsed: Vec<_> = paths
            .iter()
            .map(|p| crate::parser::parse_java_source(&std::fs::read_to_string(p).unwrap()))
            .collect();
        let units: Vec<_> = parsed.iter().map(|p| &p.program).collect();
        let facts = crate::java_spliterator_plan::collect_original_units(&units);
        let mut found: Vec<_> = facts
            .declarations
            .values()
            .flat_map(|d| d.known_factory_sites.iter())
            .collect();
        found.sort_by_key(|s| (&s.factory_method, s.new_start));
        for site in &found {
            eprintln!(
                "FACTORY {} {} {}..{}",
                site.factory_method, site.provider_owner, site.new_start, site.new_end
            );
        }
        let provider = &facts.declarations["org.apache.commons.rng.UniformRandomProviderSupport.ProviderSplitsSpliterator"];
        for method in provider.method_types.iter().filter(|m| m.params.len() == 1) {
            if method.params.first().and_then(Option::as_ref).is_some_and(|bound|matches!(bound,BoundType::Named{owner:BoundOwner::External(owner),..}if owner=="java.util.function.Consumer")) {
                assert!(method.closed_action_uses,"actual selected object callback has closed WRITE transport: {method:?}");
            }
        }
        assert!(provider.method_types.iter().any(|m| m.closed_split_births));
        assert_eq!(found.len(), 7);
        assert_eq!(
            found
                .iter()
                .filter(|s| s.factory_method == "stream")
                .count(),
            1
        );
        assert_eq!(
            found
                .iter()
                .filter(|s| s.factory_method == "intStream")
                .count(),
            2
        );
        assert_eq!(
            found
                .iter()
                .filter(|s| s.factory_method == "longStream")
                .count(),
            2
        );
        assert_eq!(
            found
                .iter()
                .filter(|s| s.factory_method == "doubleStream")
                .count(),
            2
        );
    }
    /// Re-resolve the complete owned original namespace without running the
    /// joint storage/signature solver or lowering any owner. Diagnostic only.
    #[test]
    #[ignore = "requires separately hash-guarded pinned RNG sources and optional observer"]
    fn pinned_rng_original_header_context_capture() {
        use crate::original_java_authority::{OriginalEncoding,OriginalTypeUnitRole,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
        use crate::original_string_type_binding::{OriginalTypeContextBinding,PreparedNamespaceMerge};
        let root=std::path::PathBuf::from(std::env::var("RNG_FACTORY_DIAGNOSTIC_SOURCE_ROOT").expect("explicit pinned SOURCE root"));
        let mut paths=Vec::new();
        fn walk(dir:&std::path::Path,paths:&mut Vec<std::path::PathBuf>){
            for entry in std::fs::read_dir(dir).unwrap(){let path=entry.unwrap().path();if path.is_dir(){walk(&path,paths);}else if path.extension().is_some_and(|ext|ext=="java"){paths.push(path);}}
        }
        walk(&root,&mut paths);paths.sort();assert_eq!(paths.len(),8);
        if let Ok(observer)=std::env::var("RNG_FACTORY_DIAGNOSTIC_OBSERVER"){paths.push(observer.into());}
        let sources=paths.iter().map(|path|std::fs::read_to_string(path).unwrap()).collect::<Vec<_>>();
        let mut units=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        assert!(units.iter().all(|unit|!unit.diagnostics.has_errors()));
        let workspace=std::env::temp_dir().join(format!("rng-original-header-capture-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&workspace).unwrap();
        let original=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:paths.clone(),encoding:OriginalEncoding::Utf8,workspace:workspace.join("analysis"),
        }).expect("independent owned original TYPE analysis"));
        let selected=paths.iter().zip(&units).map(|(path,unit)|(path.clone(),OriginalTypeUnitRole::Primary,unit)).collect::<Vec<_>>();
        let context=original.type_selection_context(&selected).unwrap();
        let identities=paths.iter().map(|path|(Some(path.as_path()),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let receipt={let mut raw=units.iter_mut().zip(&sources).map(|(unit,source)|(&mut unit.program,source.as_str())).collect::<Vec<_>>();
            crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut raw,Some(OriginalTypeContextBinding{context:&context,units:&identities})).unwrap()};
        let scopes=crate::scoped_type_parameters::original_scopes_for_programs(&units.iter().map(|unit|&unit.program).collect::<Vec<_>>());
        let mut reserved=std::collections::BTreeSet::new();if let Ok(scopes)=&scopes{scopes.reserve_identifiers(&mut reserved);}
        for(unit,source)in units.iter_mut().zip(&sources){assert!(crate::prepare_program_after_parse_with_scopes(&mut unit.program,source,&scopes,&mut reserved).is_empty());}
        {let mut programs=units.iter_mut().map(|unit|&mut unit.program).collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut programs);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);for program in &mut programs{assert!(binders.normalize(program).is_empty());}crate::resolve::normalize_native_optional_units(&mut programs);}
        let programs=units.iter().map(|unit|&unit.program).collect::<Vec<_>>();
        let owner_inputs=programs.iter().zip(&sources).map(|(program,source)|(*program,source.as_str(),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let owner_scope=receipt.hierarchy_owner_scope(&owner_inputs);
        let ancestry=crate::java_spliterator_plan::collect_original_units_with_owner_scope(&programs,owner_scope.as_ref());
        let mut namespace=Program::default();for program in &programs{crate::merge_program_context(&mut namespace,(**program).clone());}
        let prepared=receipt.seal_prepared(&namespace,&programs,PreparedNamespaceMerge::Empty).unwrap();
        let mut base=crate::facts::FactSet::default();base.java_string_identity_representation=true;
        let original_rows=paths.iter().zip(&units).map(|(path,unit)|(path.clone(),unit)).collect::<Vec<_>>();
        base.original_object_equals_context=Some(original.object_equals_context(&original_rows).unwrap());
        base.original_object_hash_context=Some(original.object_hash_context(&original_rows).unwrap());
        base.original_raw_collection_context=Some(original.raw_collection_context(&original_rows).unwrap());
        let mut facts=crate::effective_external_facts_with_stdlib(&base,None);facts.source_spliterator_ancestry=ancestry;
        eprintln!("ORIGINAL_HEADER_CONTEXT_CAPTURE inputs={} prepared_owners={}",paths.len(),all_types(prepared.namespace()).len());
        let owned=derive_original_header_context_with_original_types(&facts,false,Some(&prepared))
            .expect("complete owned original header replay refused; see exact cfg decline above");
        let resolved_owners=all_types(&owned.program);
        for (saved,_) in all_types(prepared.namespace()) {
            let matches=resolved_owners.iter().filter(|(current,_)|
                saved.source_names.is_some() && current.source_names==saved.source_names
                    && saved.original_declaration.is_some()
                    && current.original_declaration==saved.original_declaration).collect::<Vec<_>>();
            let [(current,_)]=matches.as_slice() else {
                eprintln!("ORIGINAL_HEADER_OWNER_DIFF saved={} names={:?} exact_matches={}",saved.name,saved.source_names,matches.len());
                continue;
            };
            eprintln!("ORIGINAL_HEADER_OWNER_DIFF saved={} resolved={} name_equal={} extends_saved={:?} resolved={:?} implements_saved={:?} resolved={:?} modifiers_saved={:?} resolved={:?} kind_saved={:?} resolved={:?} type_params_saved={:?} resolved={:?} bounds_saved={:?} resolved={:?} permits_equal={}",
                saved.name,current.name,saved.name==current.name,saved.extends,current.extends,
                saved.implements,current.implements,saved.modifiers,current.modifiers,saved.kind,current.kind,
                saved.type_params,current.type_params,saved.type_param_bounds,current.type_param_bounds,
                saved.permits==current.permits);
            for (phase,owner) in [("sealed",saved),("resolved",*current)] {
                for member in &owner.members {
                    if let Member::Constructor(ctor)=member {
                        eprintln!("ORIGINAL_HEADER_CTOR phase={} owner={} name={} rust_name={:?} params={:?} modifiers={:?} original_id_present={}",
                            phase,owner.name,ctor.name,ctor.rust_name,ctor.params,ctor.modifiers,
                            ctor.original_type_context.as_ref().and_then(|context|context.named_declaration_at(ctor.span,"constructor_declaration")).is_some());
                    }
                    let body=match member {Member::Method(method)=>method.body.as_ref(),Member::Constructor(ctor)=>ctor.body.as_ref(),_=>None};
                    if let Some(body)=body {
                        crate::semantic_analysis::walk_block_exprs(body,&mut |expr| {
                            if let Expr::New{ty,resolved,origin,..}=expr {
                                if let Some(call)=resolved {
                                    eprintln!("ORIGINAL_HEADER_NEW phase={} frame_owner={} type={:?} declaring={} constructed={:?} rust_name={} params={:?} consistent={} selected_invocation={} original_span={:?}",
                                        phase,owner.name,ty,call.declaring_type,call.constructed_type,call.rust_name,call.params,
                                        call.invocation_is_consistent(),call.invocation.is_some(),origin.source_span());
                                }
                            }
                        });
                    }
                }
            }
        }
        std::fs::remove_dir_all(&workspace).unwrap();
    }

    #[test]
    fn known_source_factory_site_action_transport_rejects_escape_raw_and_static_value_scope() {
        let prefix =
            "import java.util.function.Consumer; import java.util.Objects; interface Item {} ";
        let collect = |source: &str| {
            let unit = crate::parser::parse_java_source(source).program;
            let facts = crate::java_spliterator_plan::collect_original_units(&[&unit]);
            facts.declarations["Cursor"]
                .method_types
                .iter()
                .find(|m| m.params.len() == 1)
                .unwrap()
                .closed_action_uses
        };
        assert!(collect(&format!(
            "{prefix}class Cursor {{public boolean tryAdvance(Consumer<? super Item> action){{Objects.requireNonNull(action);action.accept(null);return true;}}}}"
        )));
        for body in [
            "saved=action;return false;",
            "forward(action);return false;",
            r#"((Consumer)action).accept("wrong");return true;"#,
        ] {
            assert!(!collect(&format!(
                "{prefix}class Cursor {{Consumer<? super Item> saved; public boolean tryAdvance(Consumer<? super Item> action){{{body}}}}}"
            )));
        }
        assert!(sites(&format!("import static foreign.Values.*; {PREFIX}class Api {{Object f(long n){{return StreamSupport.stream(new Cursor(n),false);}}}}")).is_empty());
    }
    #[test]
    fn known_source_factory_site_null_check_result_cannot_escape_action() {
        let recorded_closed = |body: &str| {
            let source = format!(
                "import java.util.function.Consumer; import java.util.Objects; interface Item {{}} \
                 class Cursor {{ Consumer<? super Item> saved; \
                 void retain(Consumer<? super Item> value) {{ saved=value; }} \
                 public boolean tryAdvance(Consumer<? super Item> action) {{ {body} }} }}"
            );
            let mut parsed=crate::parser::parse_java_source(&source);
            assert!(!parsed.diagnostics.has_errors(),"{body}");
            crate::prepare_program_after_parse(&mut parsed.program,&source);
            let facts=crate::java_spliterator_plan::collect_original_units(&[&parsed.program]);
            let mut records=facts.declarations["Cursor"].method_types.iter()
                .filter(|record|record.declaration.java_name()=="tryAdvance");
            let record=records.next().unwrap();assert!(records.next().is_none());
            assert!(record.original_context.is_some());
            record.closed_action_uses
        };
        for body in [
            "Objects.requireNonNull(action);action.accept(null);return true;",
            "{Objects.requireNonNull(action,\"action\");}action.accept(null);return true;",
            "if(true){Objects.requireNonNull(action);}action.accept(null);return true;",
        ] {assert!(recorded_closed(body),"discarded check remains closed: {body}");}
        for body in [
            "saved=Objects.requireNonNull(action);return false;",
            "Consumer<? super Item> alias=Objects.requireNonNull(action);alias.accept(null);return true;",
            "retain(Objects.requireNonNull(action));return false;",
            "if(Objects.requireNonNull(action)!=null){return true;}return false;",
            "saved=(Consumer<? super Item>)Objects.requireNonNull(action);return false;",
            "Objects.requireNonNull(action).accept(null);return true;",
        ] {assert!(!recorded_closed(body),"used check result is not a closed action proof: {body}");}
    }
    #[test]
    fn known_source_factory_site_original_valid_local_Objects_is_an_action_escape() {
        let source = include_str!("../tests/fixtures/NativeUtilityLocalShadowProbe.java");
        let unit = crate::parser::parse_java_source(source).program;
        let facts = crate::java_spliterator_plan::collect_original_units(&[&unit]);
        let cursor = &facts.declarations["NativeUtilityLocalShadowProbe.Cursor"];
        let advance = cursor
            .method_types
            .iter()
            .find(|m| {
                m.params.len() == 1
                    && m.return_type
                        == Some(BoundType::Atom(JavaType::Primitive(
                            crate::java_ir::PrimitiveType::Boolean,
                        )))
            })
            .expect("actual source tryAdvance descriptor");
        assert!(
            !advance.closed_action_uses,
            "a local value Objects invokes Fake.requireNonNull which retains Action"
        );
    }
}

#[cfg(test)]
fn resolved_selected_unit_imports_are_closed(
    owner:&TypeDecl, method:&MethodDecl, current:&Program,
    saved:&PreparedOriginalTypeReplay, facts:&crate::facts::FactSet,
)->bool {
    let Some(id)=method.original_type_context.as_ref().and_then(|context|
        context.named_declaration_at(method.span,"method_declaration"))else{return false;};
    let Some(raw)=saved.selected_original_method(id)else{return false;};
    let Some(raw_owner)=raw.owner.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())else{return false;};
    let Some(owned)=derive_original_header_context_with_original_types(facts,true,Some(saved))else{return false;};
    let types=all_types(&owned.program);
    let mut owners=types.iter().filter(|(ty,_)|ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())==Some(raw_owner));
    let Some((expected_owner,_))=owners.next()else{return false;};
    if owners.next().is_some(){return false;}
    let mut methods=expected_owner.members.iter().filter_map(|member|match member {
        Member::Method(expected)if expected.original_type_context.as_ref().and_then(|context|
            context.named_declaration_at(expected.span,"method_declaration"))==Some(id)=>Some(expected),
        _=>None,
    });
    let Some(expected_method)=methods.next()else{return false;};
    if methods.next().is_some(){return false;}
    selected_method_unit_imports_are_closed(owner,method,current,saved,expected_owner,expected_method)
}

#[cfg(test)]
mod prepared_original_unit_replay_contracts {
    use super::*;
    use crate::original_java_authority::{OwnedOriginalAnalysisRequest,OriginalEncoding,OriginalTypeUnitRole as Role,VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::{OriginalTypeContextBinding,PreparedNamespaceMerge};
    use std::{path::PathBuf,sync::Arc};

    #[test]
    fn prepared_replay_uses_selected_unit_scope_and_retains_full_typed_census() {
        let library = r#"package replay;
import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
interface Item {}
class Cursor implements Spliterator<Item> {
    Cursor(long n) {}
    public boolean tryAdvance(Consumer<? super Item> action){return false;}
    public void forEachRemaining(Consumer<? super Item> action){}
    public Spliterator<Item> trySplit(){return null;}
    public long estimateSize(){return 0;}
    public int characteristics(){return 0;}
}
class Api { Stream<Item> make(long n){return StreamSupport.stream(new Cursor(n),false);} }
"#;
        let client = "package replay; import java.util.*; import java.util.stream.*; import java.util.random.*; class Client { String label; static Item marker(){return new Item(){};} }";
        let summary = "package replay; import java.util.*; class SummaryPeer { String label; }";
        let sources=[library,client,summary];
        let roles=[Role::Context,Role::Primary,Role::Summary];
        let root=std::env::temp_dir().join(format!("java2rust-prepared-original-replay-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let paths=[root.join("Library.java"),root.join("Client.java"),root.join("SummaryPeer.java")];
        for(path,source)in paths.iter().zip(&sources){std::fs::write(path,source).unwrap();}
        let parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|unit|!unit.diagnostics.has_errors()));
        let mut legacy=parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let mut legacy_units=legacy.iter_mut().zip(&sources).map(|(unit,text)|(unit,*text)).collect::<Vec<_>>();
        assert!(crate::original_string_type_binding::bind_raw_units_with_receipt(&mut legacy_units).is_err(),"the real wildcard client requires genuine owned TYPE interpretation");
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:paths.to_vec(),encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
        }).unwrap());
        let typed_units=paths.iter().cloned().zip(&roles).zip(&parsed).map(|((path,role),unit)|(path,*role,unit)).collect::<Vec<_>>();
        let typed=environment.type_selection_context(&typed_units).unwrap();
        let anonymous_units=paths.iter().cloned().zip(&parsed).collect::<Vec<_>>();
        let anonymous=environment.anonymous_class_context(&anonymous_units).unwrap();
        let mut programs=parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        let identities=paths.iter().zip(&roles).map(|(path,role)|(Some(path.as_path()),*role)).collect::<Vec<_>>();
        let receipt={
            let mut units=programs.iter_mut().zip(&sources).map(|(unit,text)|(unit,*text)).collect::<Vec<_>>();
            crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut units,Some(OriginalTypeContextBinding{context:&typed,units:&identities})).unwrap()
        };
        {
            let mut units=programs.iter_mut().zip(&sources).zip(&roles).map(|((unit,text),role)|(unit,*text,*role)).collect::<Vec<_>>();
            let report=crate::anonymous_lifting::lift_stateless_anonymous_units(&mut units,&receipt,Some(&anonymous)).unwrap();
            assert_eq!(report.lifted,1,"independently certified marker is present in the same complete namespace");
        }
        for(unit,text)in programs.iter_mut().zip(&sources){crate::prepare_program_after_parse(unit,text);}
        {
            let mut units=programs.iter_mut().collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);for unit in &mut units{binders.normalize(unit);}crate::resolve::normalize_native_optional_units(&mut units);
        }
        facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&programs.iter().collect::<Vec<_>>());
        let mut namespace=Program::default();for unit in &programs{crate::merge_program_context(&mut namespace,unit.clone());}
        let prepared=receipt.seal_prepared(&namespace,&programs.iter().collect::<Vec<_>>(),PreparedNamespaceMerge::Empty).unwrap();
        assert_eq!(prepared.units().len(),3,"including the summary and wildcard client, never only the selected library");
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared.clone()).unwrap();
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,Default::default(),&symbols,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let current=crate::program_with_synthetic_local_capture_types(resolved.program,&resolved.facts);
        assert_eq!(current.imports,prepared.namespace().imports);
        assert!(!original_unit_imports_are_closed(&current),"the unrelated client wildcard is actually present");
        let owners=all_types(&current);
        let owner=owners.iter().find(|(ty,_)|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Api")).unwrap().0;
        let method=owner.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="make"=>Some(method),_=>None}).unwrap();
        let factory_key=JavaCallableKey::source_method_in_program(&current,owner,method);
        let physical_factory_key=JavaCallableKey::source_method_for_type(owner,method);
        assert_eq!(factory_key.owner(),"replay.Api","the original factory receipt retains its compilation-unit owner");
        assert_eq!(physical_factory_key.owner(),owner.name);
        assert_ne!(factory_key,physical_factory_key,"the packaged noncolliding fixture distinguishes canonical and compatibility owner keys");
        assert_eq!(factory_key.slot(),physical_factory_key.slot(),"owner choice does not change the actual method signature slot");
        assert!(resolved_selected_unit_imports_are_closed(owner,method,&current,&prepared,&facts));
        // The body consumer replays the protocol's action/split methods, while
        // the factory consumer has its separate known_factory_sites receipt.
        let cursor=owners.iter().find(|(ty,_)|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Cursor")).unwrap().0;
        let protocol_methods=["tryAdvance","forEachRemaining","trySplit"].map(|name|{
            let mut methods=cursor.members.iter().filter_map(|member|match member{Member::Method(method)if method.name==name=>Some(method),_=>None});
            let selected=methods.next().expect("actual current protocol method");assert!(methods.next().is_none());selected
        });
        let protocol_keys=protocol_methods.iter().map(|method|JavaCallableKey::source_method_for_type(cursor,method)).collect::<Vec<_>>();
        let protocol_declaration=&facts.source_spliterator_ancestry.declarations["replay.Cursor"];
        for(method,key)in protocol_methods.iter().zip(&protocol_keys){
            let mut records=protocol_declaration.method_types.iter().filter(|record|record.declaration.slot()==key.slot()&&record.start==method.span.start()&&record.end==method.span.end());
            let record=records.next().expect("actual protocol body record selected by the production consumer");assert!(records.next().is_none());
            assert!(record.original_context.is_some());assert_eq!(record.original_context,method.original_type_context);
            assert!(resolved_selected_unit_imports_are_closed(cursor,method,&current,&prepared,&facts));
        }
        assert!(!facts.source_spliterator_ancestry.declarations["replay.Api"].method_types.iter().any(|record|record.declaration.slot()==factory_key.slot()),"a factory callable must not be granted a protocol body record");
        assert!(!selected_original_bodies_match(&protocol_keys,"replay.Item",&current,&facts));
        assert!(selected_original_bodies_match_with_original_types(&protocol_keys,"replay.Item",&current,&facts,Some(&prepared)),"same full current namespace with a valid derived marker must retain the selected original library body proof");
        let expected=derive_original_header_context_with_original_types(&facts,true,Some(&prepared)).expect("prepared baseline bypasses legacy Pending without reparsing/rebinding");
        assert!(all_types(&expected.program).iter().any(|(ty,_)|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.SummaryPeer")));
        assert!(derive_original_header_context(&facts,true).is_none(),"legacy no-capability replay remains declined; raw wildcard Pending was independently asserted above");
        let sites=&facts.source_spliterator_ancestry.declarations.get("replay.Api").unwrap().known_factory_sites;
        assert_eq!(sites.len(),1,"the separate original factory site is nonvacuous and unique");
        let site=&sites[0];assert_eq!(site.callable,factory_key);assert_eq!(site.constructor_arity,1);assert_eq!(site.provider_owner,"replay.Cursor");
        let Some(Stmt::Return(Some(call)))=method.body.as_ref().and_then(|body|body.statements.last())else{panic!("actual returned source factory");};
        assert!(site.replay_with_original_types(call,owner,method,&current,&facts,Some(&prepared)).is_some());
        assert!(site.replay(call,owner,method,&current,&facts).is_none());
        let id=method.original_type_context.as_ref().unwrap().named_declaration_at(method.span,"method_declaration").unwrap();
        let lease=prepared.selected_original_method(id).unwrap();assert!(original_unit_imports_are_closed(lease.unit));
        let client=owners.iter().find(|(ty,_)|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Client")).unwrap().0;
        let marker=client.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="marker"=>Some(method),_=>None}).unwrap();
        assert!(!resolved_selected_unit_imports_are_closed(client,marker,&current,&prepared,&facts),"a selected wildcard unit gains no new native helper permission");
        let derived=owners.iter().find(|(ty,_)|ty.compiler_anonymous_origin.is_some()).unwrap().0;
        assert!(prepared.contains_current_anonymous_type(derived));
        let mut changed_derived=derived.clone();changed_derived.members.clear();assert!(!prepared.contains_current_anonymous_type(&changed_derived));
        assert!(prepared.matches_current_declaration_census(&current));
        let mut omitted=current.clone();omitted.types.retain(|ty|!ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.SummaryPeer"));
        assert_eq!(omitted.imports,current.imports);
        assert!(!prepared.matches_current_declaration_census(&omitted));
        assert!(!selected_original_bodies_match_with_original_types(&protocol_keys,"replay.Item",&omitted,&facts,Some(&prepared)),"an omitted unrelated original peer cannot reuse a complete baseline");
        assert!(site.replay_with_original_types(call,owner,method,&omitted,&facts,Some(&prepared)).is_none());
        let mut changed=current.clone();changed.imports.clear();assert!(!selected_original_bodies_match_with_original_types(&protocol_keys,"replay.Item",&changed,&facts,Some(&prepared)));
        let mut changed=current.clone();
        let changed_cursor=changed.types.iter_mut().find(|ty|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Cursor")).unwrap();
        let advance=changed_cursor.members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="tryAdvance"=>Some(method),_=>None}).unwrap();advance.body.as_mut().unwrap().statements.clear();
        assert!(!selected_original_bodies_match_with_original_types(&protocol_keys,"replay.Item",&changed,&facts,Some(&prepared)),"copied original context cannot certify a changed selected protocol body");
        let mut changed=current.clone();
        {
            let api=changed.types.iter_mut().find(|ty|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Api")).unwrap();
            let make=api.members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="make"=>Some(method),_=>None}).unwrap();make.body.as_mut().unwrap().statements.clear();
        }
        let changed_api=changed.types.iter().find(|ty|ty.source_names.as_ref().is_some_and(|name|name.canonical=="replay.Api")).unwrap();
        let changed_make=changed_api.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="make"=>Some(method),_=>None}).unwrap();
        assert!(site.replay_with_original_types(call,changed_api,changed_make,&changed,&facts,Some(&prepared)).is_none(),"the original call and copied context cannot certify the actual changed factory caller body");
        let mut duplicate=current.clone();duplicate.types.push(derived.clone());
        assert!(!selected_original_bodies_match_with_original_types(&protocol_keys,"replay.Item",&duplicate,&facts,Some(&prepared)),"duplicate current valid wire owners must decline rather than be skipped twice");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod original_declaring_owner_key_contracts {
    use super::*;
    const LIBRARY:&str=r#"package ownerproof;
import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
interface Item {}
class Holder {
 static final class Cursor implements Spliterator<Item> {
  Cursor(long n){}
  public boolean tryAdvance(Consumer<? super Item> action){return false;}
  public void forEachRemaining(Consumer<? super Item> action){}
  public Spliterator<Item> trySplit(){return null;}
  public long estimateSize(){return 0;}
  public int characteristics(){return 0;}
 }
}
class Api { Stream<Item> make(long n){return StreamSupport.stream(new Holder.Cursor(n),false);} }
"#;
    const PEER:&str="package ownerproof; import java.util.*; class Peer {int state;}";
    const OTHER:&str="package ownerproof; class Other {static class Cursor {boolean tryAdvance(java.util.function.Consumer<? super Item> action){return false;}}}";
    fn prepared(sources:&[&str])->(Program,crate::facts::FactSet,PreparedOriginalTypeReplay){
        let parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|p|!p.diagnostics.has_errors()));
        let mut programs=parsed.into_iter().map(|p|p.program).collect::<Vec<_>>();
        let receipt={let mut units=programs.iter_mut().zip(sources).map(|(p,s)|(p,*s)).collect::<Vec<_>>();
            crate::original_string_type_binding::bind_raw_units_with_receipt(&mut units).expect("complete JVM-free original headers")};
        for(p,s)in programs.iter_mut().zip(sources){crate::prepare_program_after_parse(p,s);}
        {let mut units=programs.iter_mut().collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);for p in &mut units{binders.normalize(p);}crate::resolve::normalize_native_optional_units(&mut units);}
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&programs.iter().collect::<Vec<_>>());
        let mut namespace=Program::default();for p in &programs{crate::merge_program_context(&mut namespace,p.clone());}
        let saved=receipt.seal_prepared(&namespace,&programs.iter().collect::<Vec<_>>(),crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,saved.clone()).unwrap();
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,Default::default(),&symbols,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let current=crate::program_with_synthetic_local_capture_types(resolved.program,&resolved.facts);
        (current,facts,saved)
    }
    fn owner<'a>(program:&'a Program,name:&str)->&'a TypeDecl{
        let owners=all_types(program);let mut found=owners.into_iter().filter(|(t,_)|t.source_names.as_ref().is_some_and(|n|n.canonical==name));
        let selected=found.next().expect("actual current named source owner").0;assert!(found.next().is_none());selected
    }
    fn method<'a>(owner:&'a TypeDecl,name:&str)->&'a MethodDecl{
        let mut found=owner.members.iter().filter_map(|m|match m{Member::Method(m)if m.name==name=>Some(m),_=>None});let selected=found.next().unwrap();assert!(found.next().is_none());selected
    }
    #[test]
    fn real_nested_declaring_owner_replays_in_complete_resolved_namespace(){
        let(current,facts,saved)=prepared(&[LIBRARY,PEER]);
        assert!(saved.matches_current_declaration_census(&current));assert!(!original_unit_imports_are_closed(&current),"unrelated peer wildcard is genuinely present");
        let cursor=owner(&current,"ownerproof.Holder.Cursor");let advance=method(cursor,"tryAdvance");
        let id=advance.original_type_context.as_ref().unwrap().named_declaration_at(advance.span,"method_declaration").unwrap();
        let selected=saved.selected_original_method(id).unwrap();
        assert_eq!(selected.owner.name,"Cursor");assert_eq!(cursor.name,"Holder.Cursor","actual resolver supplies the merged lexical owner");
        assert_ne!(JavaCallableKey::source_method_for_type(selected.owner,selected.method),JavaCallableKey::source_method_for_type(cursor,advance),"actual former failed predicate");
        assert_ne!(JavaCallableKey::source_method_in_program(selected.unit,selected.owner,selected.method),JavaCallableKey::source_method_in_program(&current,cursor,advance),"generic dotted-name API is intentionally not changed");
        assert!(resolved_selected_unit_imports_are_closed(cursor,advance,&current,&saved,&facts));
        let keys=["tryAdvance","forEachRemaining","trySplit"].map(|name|JavaCallableKey::source_method_for_type(cursor,method(cursor,name)));
        assert!(selected_original_bodies_match_with_original_types(&keys,"ownerproof.Item",&current,&facts,Some(&saved)),"full body/header/census and original selected-unit import proof retained");
        let api=owner(&current,"ownerproof.Api");let make=method(api,"make");
        let sites=&facts.source_spliterator_ancestry.declarations["ownerproof.Api"].known_factory_sites;
        assert_eq!(sites.len(),1);let site=&sites[0];assert_eq!(site.provider_owner,"ownerproof.Holder.Cursor");
        let Some(Stmt::Return(Some(call)))=make.body.as_ref().and_then(|b|b.statements.last())else{panic!("original real source factory")};
        assert!(site.replay_with_original_types(call,api,make,&current,&facts,Some(&saved)).is_some(),"separate factory lease still checks the actual constructor and caller");
    }
    #[test]
    fn same_leaf_copied_context_stale_namespace_and_imports_never_mint_owner_identity(){
        let(current,facts,saved)=prepared(&[LIBRARY,PEER,OTHER]);let cursor=owner(&current,"ownerproof.Holder.Cursor");let advance=method(cursor,"tryAdvance");
        let other=owner(&current,"ownerproof.Other.Cursor");
        assert!(!resolved_selected_unit_imports_are_closed(other,advance,&current,&saved,&facts),"copied base method context cannot authorize another declaring type");
        let mut no_id=cursor.clone();no_id.source_names.as_mut().unwrap().original_declaration=None;
        assert!(!resolved_selected_unit_imports_are_closed(&no_id,advance,&current,&saved,&facts));
        let mut alias=cursor.clone();alias.source_names.as_mut().unwrap().binary.push_str("Stale");
        assert!(!resolved_selected_unit_imports_are_closed(&alias,advance,&current,&saved,&facts));
        let mut changed_method=advance.clone();changed_method.modifiers.push(crate::java_ir::Modifier::Static);
        assert!(!resolved_selected_unit_imports_are_closed(cursor,&changed_method,&current,&saved,&facts),"method staticness remains in the exact key");
        changed_method=advance.clone();changed_method.params.clear();
        assert!(!resolved_selected_unit_imports_are_closed(cursor,&changed_method,&current,&saved,&facts),"arity and erased parameter slot remain exact");
        let mut changed=current.clone();changed.types.retain(|t|!t.source_names.as_ref().is_some_and(|n|n.canonical=="ownerproof.Peer"));
        assert!(!resolved_selected_unit_imports_are_closed(cursor,advance,&changed,&saved,&facts),"an unrelated omitted peer invalidates the complete namespace");
        let mut changed=current.clone();changed.imports.clear();assert!(!resolved_selected_unit_imports_are_closed(cursor,advance,&changed,&saved,&facts));
        let mut duplicate=current.clone();duplicate.types.push(cursor.clone());assert!(!resolved_selected_unit_imports_are_closed(cursor,advance,&duplicate,&saved,&facts));
        let keys=["tryAdvance","forEachRemaining","trySplit"].map(|name|JavaCallableKey::source_method_for_type(cursor,method(cursor,name)));
        let mut changed=current.clone();
        fn mutate(types:&mut[TypeDecl]){for t in types{if t.source_names.as_ref().is_some_and(|n|n.canonical=="ownerproof.Holder.Cursor"){
            for m in &mut t.members{if let Member::Method(m)=m{if m.name=="tryAdvance"{m.body.as_mut().unwrap().statements.clear();}}}
        }for m in &mut t.members{if let Member::Type(t)=m{mutate(std::slice::from_mut(t));}}}}
        mutate(&mut changed.types);
        assert!(!selected_original_bodies_match_with_original_types(&keys,"ownerproof.Item",&changed,&facts,Some(&saved)),"canonical owner does not certify changed current body");
        let mut header=current.clone();
        fn change_header(types:&mut[TypeDecl]){for t in types{if t.source_names.as_ref().is_some_and(|n|n.canonical=="ownerproof.Holder.Cursor"){t.implements.clear();}for m in &mut t.members{if let Member::Type(t)=m{change_header(std::slice::from_mut(t));}}}}
        change_header(&mut header.types);
        assert!(!selected_original_bodies_match_with_original_types(&keys,"ownerproof.Item",&header,&facts,Some(&saved)),"canonical owner does not certify a changed source hierarchy/header");

        let(wild,wild_facts,wild_saved)=prepared(&[&LIBRARY.replace("import java.util.Objects;","import java.util.*;")]);
        let wild_cursor=owner(&wild,"ownerproof.Holder.Cursor");assert!(!resolved_selected_unit_imports_are_closed(wild_cursor,method(wild_cursor,"tryAdvance"),&wild,&wild_saved,&wild_facts),"the selected original wildcard unit remains explicitly declined");
        let(_,_,foreign)=prepared(&[&LIBRARY.replace("Cursor(long n){}","Cursor(long n){long unused=n;}")]);
        assert!(!resolved_selected_unit_imports_are_closed(cursor,advance,&current,&foreign,&facts),"a same-spelled but different original universe cannot certify this source");
    }

    fn scoped_action_source() -> String {
        LIBRARY
            .replace("public boolean tryAdvance(Consumer<? super Item> action){return false;}",
                "public boolean tryAdvance(Consumer<? super Item> action){Objects.requireNonNull(action);return false;}")
            .replace("public void forEachRemaining(Consumer<? super Item> action){}",
                "public void forEachRemaining(Consumer<? super Item> action){Objects.requireNonNull(action);}")
    }
    fn protocol_keys(program: &Program) -> [JavaCallableKey; 3] {
        let cursor = owner(program, "ownerproof.Holder.Cursor");
        ["tryAdvance", "forEachRemaining", "trySplit"].map(|name|
            JavaCallableKey::source_method_for_type(cursor, method(cursor, name)))
    }
    #[test]
    fn saved_provider_scope_admits_only_unrelated_helper_type_shadows() {
        let source = scoped_action_source().replace("class Holder {", r#"class Holder {
            static class Peer {
                static class Objects {}
                static class StreamSupport {}
                static class Consumer<T> {}
            }
        "#);
        let (current, facts, saved) = prepared(&[&source]);
        let keys = protocol_keys(&current);
        assert!(!selected_original_bodies_match(&keys, "ownerproof.Item", &current, &facts),
            "legacy TYPE-leaf veto remains unchanged");
        assert!(selected_original_bodies_match_with_original_types(
            &keys, "ownerproof.Item", &current, &facts, Some(&saved)),
            "saved Cursor imports and whole Action bodies, not Peer helper leaves, determine native scope");
        assert!(!selected_original_bodies_match_with_original_types(
            &[], "ownerproof.Item", &current, &facts, Some(&saved)),
            "no vacuous prepared capability");
        assert!(!selected_original_bodies_match_with_original_types(
            &keys[..1], "ownerproof.Item", &current, &facts, Some(&saved)),
            "deferred TYPE permission requires the complete selected protocol");
    }
    #[test]
    fn saved_provider_scope_keeps_lexical_helper_and_value_shadows_rejected() {
        let source = scoped_action_source();
        let cases = [
            ("lexical source Objects", source.replace("class Holder {", r#"class Holder {
                static class Objects {
                    static <T> T requireNonNull(T value) { return value; }
                }
            "#)),
            ("lexical source Consumer", source.replace("class Holder {", r#"class Holder {
                static class Consumer<T> { void accept(T value) {} }
            "#)),
            ("method Consumer binder", source.replace(
                "public boolean tryAdvance(Consumer<? super Item> action)",
                "public <Consumer> boolean tryAdvance(Consumer action)")),
            ("local VALUE Objects", source.replace("Objects.requireNonNull(action);", r#"
                LocalObjects Objects = new LocalObjects();
                Objects.requireNonNull(action);
            "#) + r#"class LocalObjects { <T> T requireNonNull(T value) { return value; } }"#),
            ("unrelated global FIELD Objects", source.clone() + "class FieldPeer { int Objects; }"),
        ];
        for (label, source) in cases {
            let (current, facts, saved) = prepared(&[&source]);
            assert!(!selected_original_bodies_match_with_original_types(
                &protocol_keys(&current), "ownerproof.Item", &current, &facts, Some(&saved)),
                "{label} must not acquire native Action scope from an original ID");
        }
    }
    #[test]
    fn saved_provider_scope_rebinds_types_instead_of_trusting_recorded_flags() {
        let (current, facts, saved) = prepared(&[&scoped_action_source()]);
        let keys = protocol_keys(&current);
        assert!(selected_original_bodies_match_with_original_types(
            &keys, "ownerproof.Item", &current, &facts, Some(&saved)));
        for method_name in ["tryAdvance", "trySplit"] {
            let mut changed = facts.clone();
            let declaration = changed.source_spliterator_ancestry.declarations
                .get_mut("ownerproof.Holder.Cursor").unwrap();
            let current_method = method(owner(&current, "ownerproof.Holder.Cursor"), method_name);
            let record = declaration.method_types.iter_mut().find(|record|
                record.start == current_method.span.start()
                    && record.end == current_method.span.end()).unwrap();
            if method_name == "tryAdvance" {
                assert!(record.closed_action_uses);
                record.params[0] = Some(BoundType::Named {
                    owner: BoundOwner::External("other.Consumer".into()), args: vec![],
                });
            } else {
                assert!(record.closed_split_births);
                record.return_type = None;
            }
            assert!(!selected_original_bodies_match_with_original_types(
                &keys, "ownerproof.Item", &current, &changed, Some(&saved)),
                "copied closed flags must not replace fresh saved {method_name} type binding");
        }
        let mut blocked = facts.clone();
        blocked.source_spliterator_ancestry.blocked_original_owners
            .insert("ownerproof.Api".into());
        assert!(!selected_original_bodies_match_with_original_types(
            &keys, "ownerproof.Item", &current, &blocked, Some(&saved)),
            "unrelated blocked original owner remains a global gate");
    }

    #[test]
    fn primitive_poly_factory_replay_rejects_detached_target_body_and_scope() {
        let source=super::tests::primitive_poly_factory_source(
            "IntStream","IntConsumer","OfInt","int","intStream","ToIntFunction","nextInt");
        let(current,facts,saved)=prepared(&[source.as_str()]);
        let provider=owner(&current,"Provider");
        let make=method(provider,"make");
        let bounded=method(provider,"bounded");
        let site=|name:&str|facts.source_spliterator_ancestry.declarations["Provider"].known_factory_sites.iter()
            .find(|site|site.callable.java_name()==name).unwrap();
        fn call(method:&MethodDecl)->&Expr {
            let Some(Stmt::Return(Some(call)))=method.body.as_ref().and_then(|body|body.statements.last())else{panic!("actual terminal factory")};call
        }
        fn generator_mut(expression:&mut Expr)->&mut Expr {
            let Expr::Call{args,..}=expression else{panic!()};
            let Expr::New{args,..}=&mut args[0] else{panic!()};
            args.last_mut().unwrap()
        }
        for method in [make,bounded] {
            assert!(site(&method.name).replay_with_original_types(call(method),provider,method,&current,&facts,Some(&saved)).is_some(),"actual original poly constructor must replay: {}",method.name);
        }
        let mut detached=call(make).clone();
        let Expr::MethodReference{method:target,..}=generator_mut(&mut detached)else{panic!()};
        *target="nextWrong".into();
        assert!(site("make").replay_with_original_types(&detached,provider,make,&current,&facts,Some(&saved)).is_none(),"unchanged method metadata cannot lend authority to a detached changed target");

        let mut body=bounded.clone();
        let Some(Stmt::Return(Some(expr)))=body.body.as_mut().and_then(|body|body.statements.last_mut())else{panic!()};
        let Expr::Lambda{body:lambda_body,..}=generator_mut(expr)else{panic!()};
        *lambda_body=crate::java_ir::LambdaBody::Expr(Box::new(Expr::Literal(Literal::Int(7))));
        assert!(site("bounded").replay_with_original_types(call(&body),provider,&body,&current,&facts,Some(&saved)).is_none(),"copied syntax site does not certify a changed current callback body");

        let mut scope=make.clone();scope.type_params.push("IntConsumer".into());
        assert!(site("make").replay_with_original_types(call(&scope),provider,&scope,&current,&facts,Some(&saved)).is_none(),"original method span/body does not certify a new binder scope");

        let mut unowned=call(make).clone();
        let Expr::MethodReference{origin,..}=generator_mut(&mut unowned)else{panic!()};
        *origin=Default::default();
        assert!(site("make").replay_with_original_types(&unowned,provider,make,&current,&facts,Some(&saved)).is_none(),"synthetic functional arguments remain unowned");
    }
}
