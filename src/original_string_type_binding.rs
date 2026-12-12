//! Interpret the parser's bare `String` TYPE token before symbols are built.
//!
//! This is an original-syntax operation, not a carrier conversion. Explicit
//! qualified names, expression/value names and literal inferred types survive.
use crate::instantiated_native_ancestry::{
    OriginalTypeNameBinding, OriginalTypeNameRole, OriginalTypeNameScopes,
};
use crate::java_ir::*;
use crate::original_java_authority::{
    exact_program_image, exact_type_image, exact_expr_image,
    OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, OriginalTypeSelectionInput,
    OriginalTypeSelectionUnit, OriginalTypeUnitRole, VerifiedDeclaredTypeSelection,
    VerifiedOriginalTypeSelectionContext, OriginalAnonymousClassId, OriginalAnonymousTypeSelectionUnit,
    OriginalCallableLocalTypeSelectionUnit,
};
use std::{collections::HashMap, path::Path};

// Reuse the checked callable traversal: no anonymous/local class body can
// borrow a named executable's literal TYPE selection.
#[path = "original_java_authority/callable_types/paths.rs"]
mod paths;
#[path = "original_java_authority/callable_types/mut_paths.rs"]
mod mut_paths;

#[path = "original_member_type_transport.rs"]
mod member_type_transport;
pub(crate) use member_type_transport::{MemberTypePosition, OwnedClassTypeMask, TypeTransportStep, PreparedMemberTypeTransportScope};

/// An explicit owned compiler universe plus the actual raw entry's path/role
/// correspondence. Validation is performed here over freshly reparsed units,
/// before any mutation; a caller cannot supply a reusable per-member lease.
#[derive(Clone, Copy)]
pub(crate) struct OriginalTypeContextBinding<'a> {
    pub context: &'a VerifiedOriginalTypeSelectionContext,
    pub units: &'a [(Option<&'a Path>, OriginalTypeUnitRole)],
}

/// Only exact raw parser products are eligible. Prepared, specialized or stale
/// trees must be rebuilt from their original inputs, never reinterpreted using
/// a replacement declaration universe. The hierarchy is shared by this entire
/// immutable unit census and is discarded after this preparation pass.
pub(crate) fn bind_raw_units(units: &mut [(&mut Program, &str)]) -> Vec<String> {
    bind_raw_units_with_original_type_context(units, None)
}

pub(crate) fn bind_raw_units_with_original_type_context(units:&mut[(&mut Program,&str)],binding:Option<OriginalTypeContextBinding<'_>>)->Vec<String>{
    crate::original_java_authority::bind_original_raw_units(units,binding,None)
}
pub(crate) fn bind_raw_units_implementation(
    units: &mut [(&mut Program, &str)],
    binding: Option<OriginalTypeContextBinding<'_>>,
    literal_rows: Option<&[PreparedClassLiteralIdentity]>,
) -> Vec<String> {
    let originals = units.iter()
        .map(|(current, text)| crate::parser::parse_exact_original(text, current).map(|parsed| parsed.program))
        .collect::<Option<Vec<_>>>();
    let Some(originals) = originals else {
        // The namespace census is atomic: a stale peer may not contribute
        // declarations/imports to otherwise eligible source-unit proofs.
        for (current, _) in units.iter_mut() {
            crate::java_type_substitution::taint_unproved_original_string_types(current);
        }
        return vec!["String TYPE preparation requires one exact original-unit census".into()];
    };
    let selections = if let Some(binding) = binding {
        if binding.units.len() != units.len() {
            for (current, _) in units.iter_mut() {
                crate::java_type_substitution::taint_unproved_original_string_types(current);
            }
            return vec!["owned original TYPE path/role census length mismatch".into()];
        }
        let inputs = units.iter().zip(&originals).zip(binding.units).map(
            |((( _, source), program), (path, role))| OriginalTypeSelectionInput {
                path: *path, role: *role, source, program,
            },
        ).collect::<Vec<_>>();
        match binding.context.validate_raw_units(&inputs) {
            Ok(census) => Some(census),
            Err(error) => {
                for (current, _) in units.iter_mut() {
                    crate::java_type_substitution::taint_unproved_original_string_types(current);
                }
                return vec![format!("owned original TYPE census is not current: {error}")];
            }
        }
    } else { None };
    let refs = originals.iter().collect::<Vec<_>>();
    let hierarchy = match OriginalTypeNameScopes::from_original_units_with_type_census(
        &refs, selections.as_ref(),
    ) {
        Ok(context) => context,
        Err(error) => {
            for (current, _) in units.iter_mut() {
                crate::java_type_substitution::taint_unproved_original_string_types(current);
            }
            return vec![format!(
                "original String TYPE namespace is unresolved: {error:?}"
            )];
        }
    };
    let mut pending = Vec::new();
    let source_names = original_source_type_names(&originals);
    for (index, ((current, _), original)) in units.iter_mut().zip(&originals).enumerate() {
        let selected_unit = selections.as_ref().and_then(|census| census.unit(index));
        pending.extend(crate::original_java_authority::bind_original_initializers_in_unit(current,selected_unit.as_ref(),&source_names));
        for (current, declared) in current.types.iter_mut().zip(&original.types) {
            bind_declaration(current, declared, original, &hierarchy, &mut pending, selected_unit.as_ref(), &source_names);
            for canonical in ["java.util.HashSet", "java.util.Properties", "java.util.Date", "java.net.URL", "java.util.Random"]
                .into_iter().chain(qualified_only_throwable_nominal_families()).chain(coder_value_nominal_families()) {
                bind_platform_nominal_declaration(current, declared, &hierarchy, selected_unit.as_ref(), &source_names, &mut pending, canonical, literal_rows);
            }
        }
    }
    pending
}

/// Original semantic TYPE identity only. These finite qualified-only catalogue
/// rows deliberately publish no unscoped short alias, executable constructor,
/// class loading, or native backend permission.
pub(crate) fn coder_value_nominal_families() -> impl Iterator<Item = &'static str> {
    ["java.nio.charset.CoderResult", "java.nio.charset.CodingErrorAction",
     "java.nio.charset.CharsetEncoder", "java.nio.charset.CharsetDecoder"].into_iter()
}

pub(crate) fn qualified_only_throwable_nominal_families() -> impl Iterator<Item = &'static str> {
    crate::stdlib::JDK_EXCEPTION_BINARY_NAMES.iter().filter_map(|(alias, binary)|
        (*alias == *binary && binary.contains('.')
            && crate::stdlib::JDK_EXCEPTION_PARENTS.iter().any(|(child, _)| child == binary))
            .then_some(*binary))
}

fn nominal(name: String) -> JavaType {
    JavaType::Named { name, args: vec![] }
}
fn selected(
    hierarchy: &OriginalTypeNameScopes<'_>,
    owner: &str,
    method: Option<&MethodDecl>,
    constructor: Option<&ConstructorDecl>,
    written: &str,
    role: OriginalTypeNameRole,
) -> Option<JavaType> {
    match hierarchy
        .bind_name(owner, method, constructor, written, role)
        .ok()?
    {
        OriginalTypeNameBinding::Binder(proof) => Some(nominal(proof.java_name().into())),
        OriginalTypeNameBinding::Source(name) => Some(nominal(name)),
        OriginalTypeNameBinding::External(name)
            if written == "String" && matches!(name.as_str(), "String" | "java.lang.String") =>
        {
            Some(JavaType::String)
        }
        OriginalTypeNameBinding::External(name) => Some(nominal(name)),
    }
}

/// Fixed implemented platform families use this same raw original namespace. This
/// pass publishes Java owner identity, never a native layout or call permission.
fn bind_platform_nominal_declaration(
    current: &mut TypeDecl, original: &TypeDecl, hierarchy: &OriginalTypeNameScopes<'_>,
    selected_unit: Option<&OriginalTypeSelectionUnit<'_>>, source_names: &HashMap<String, Option<String>>,
    pending: &mut Vec<String>, canonical: &str, literal_rows: Option<&[PreparedClassLiteralIdentity]>,
) {
    let Some(names) = original.source_names.as_ref().filter(|names| names.original_declaration.is_some()) else { return; };
    let owner = &names.canonical;
    let short = canonical.rsplit('.').next().expect("fixed platform owner");
    let mut values = crate::types::TypeEnv::new();
    for item in &original.members { if let Member::Field(field) = item { values.insert_field(field.name.clone(), field.ty.clone()); } }

    for (current, original) in current.members.iter_mut().zip(&original.members) {
        if let (Member::Type(current), Member::Type(original)) = (&mut *current, original) {
            bind_platform_nominal_declaration(current, original, hierarchy, selected_unit, source_names, pending, canonical, literal_rows);
            continue;
        }
        if matches!(current, Member::InstanceInitializer(init) if init.original_initializer_context.is_some()) { continue; }
        if matches!(current, Member::InstanceInitializer(_)) {
            let mut demanded = false;
            for written in [short, canonical] {
                if named_type_member_has_demand(current, written) {
                    demanded = true;
                    crate::java_type_substitution::bind_original_named_type_member(
                        current, written, &crate::java_type_substitution::unproved_original_named_type(),
                    );
                }
            }
            if demanded { pending.push(format!("{canonical} TYPE instance initializer requires its own original TYPE lease in {owner}")); }
            continue;
        }
        let member_pending = pending.len();
        let mut candidate = current.clone();
        // Body TYPE sites and catches own their exact callable observations.
        // Protect both the candidate and the demand probe while legacy uniform
        // namespace checks process the remaining, independently owned slots.
        let body_coverage = selected_unit.and_then(|unit|
            unit.bind_platform_callable_body_types(&mut candidate, original, source_names, canonical));
        let (mut coverage, locals, aligned) = prepare_named_local_types(&mut candidate, original, selected_unit, source_names, NamedLocalTypeFamily::Platform(canonical));
        let (literals, literals_aligned) = prepare_platform_literal_types(
            &mut candidate, &mut coverage, original, literal_rows, source_names, canonical,
        );
        if let Some(mut probe) = body_coverage.clone() {
            if !mask_verified_named_locals(&mut probe, &locals, true)
                || !mask_platform_literal_types(&mut probe, &literals) {
                pending.push(format!("{canonical} TYPE callable/local/literal coverage join is unresolved in {owner}"));
            } else { coverage = probe; }
        }
        let coverage=selected_unit.map_or_else(||coverage.clone(),|unit|unit.initializer_type_coverage_probe(&coverage,&candidate));
        if !aligned { pending.push(format!("{canonical} TYPE local declaration alignment is unresolved in {owner}")); }
        if !literals_aligned { pending.push(format!("{canonical} TYPE literal selection is unresolved in {owner}")); }
        for written in [short, canonical] {
            let chosen = match original {
                Member::Method(method) => selected(hierarchy, owner, Some(method), None, written, OriginalTypeNameRole::Body),
                Member::Constructor(ctor) => selected(hierarchy, owner, None, Some(ctor), written, OriginalTypeNameRole::Body),
                _ => selected(hierarchy, owner, None, None, written, OriginalTypeNameRole::Body),
            };
            let mut probe = coverage.clone();
            crate::java_type_substitution::bind_original_named_type_residual(&mut probe, written, &nominal("__OriginalPlatformTypeBindingProbe".into()), &values);
            let local_scope = named_type_nested_scope_has_demand(&coverage, written);
            if probe == coverage && !local_scope {
                // Declaration receipts do not create residual-body demand or
                // borrow an unrelated family's earlier pending diagnostic.
                bind_platform_nominal_slots(&mut candidate, original, selected_unit, written, chosen.as_ref(), source_names, owner, pending, canonical);
                continue;
            }
            // Local/anonymous declarations have distinct original lexical frames.
            // The outer selection may not be borrowed to grant their TYPE uses.
            let taint = crate::java_type_substitution::unproved_original_named_type();
            crate::java_type_substitution::bind_original_named_type_residual(&mut candidate, written, if local_scope { &taint } else { chosen.as_ref().unwrap_or(&taint) }, &values);
            if local_scope { pending.push(format!("{canonical} TYPE local/anonymous scope requires its own original owner in {owner}")); }
            if crate::java_type_substitution::original_named_type_member_is_pending(&candidate) {
                pending.push(format!("{canonical} TYPE use has an unresolved local declaration scope in {owner}"));
            }
            let mut residual = coverage.clone();
            crate::java_type_substitution::bind_original_named_type_residual(&mut residual, written, &nominal("__OriginalPlatformTypeBindingProbe".into()), &values);
            if chosen.is_none() && residual != coverage {
                pending.push(format!("{canonical} TYPE body namespace is unresolved in {owner}"));
            }
            bind_platform_nominal_slots(&mut candidate, original, selected_unit, written, chosen.as_ref(), source_names, owner, pending, canonical);
        }
        let complete = aligned && literals_aligned && pending.len() == member_pending;
        let taint = crate::java_type_substitution::unproved_original_named_type();
        let mut restored = candidate.clone();
        let body_restored = body_coverage.is_none() || selected_unit.is_some_and(|unit|
            unit.restore_platform_callable_body_types(&mut restored, original, source_names, canonical, complete));
        if !body_restored {
            pending.push(format!("{canonical} TYPE callable body replay is unresolved in {owner}"));
        }
        let locals_restored = restore_named_local_types(&mut restored, &locals, complete && body_restored, &taint);
        let literals_restored = restore_platform_literal_types(&mut restored, &literals, complete);
        if !locals_restored {
            pending.push(format!("{canonical} TYPE local declaration replay is unresolved in {owner}"));
        }
        if !literals_restored {
            pending.push(format!("{canonical} TYPE literal replay is unresolved in {owner}"));
        }
        if body_restored && locals_restored && literals_restored {
            *current = restored;
        } else {
            // Never publish a partially restored member or an internal mask.
            if body_coverage.is_some() { if let Some(unit)=selected_unit {
                unit.restore_platform_callable_body_types(&mut candidate, original, source_names, canonical, false);
            }}
            restore_named_local_types(&mut candidate, &locals, false, &taint);
            taint_platform_literal_types(&mut candidate, &literals);
            *current = candidate;
        }
    }
    for (current, original) in current.static_init_blocks.iter_mut().zip(&original.static_init_blocks) {
        for written in [short, canonical] {
            let chosen = selected(hierarchy, owner, None, None, written, OriginalTypeNameRole::Body);
            let taint = crate::java_type_substitution::unproved_original_named_type();
            let mut probe = original.block.clone();
            crate::java_type_substitution::bind_original_named_type_block_in_value_scope(&mut probe, written, &nominal("__OriginalPlatformTypeBindingProbe".into()), &values);
            let local = named_type_block_has_unbound_scope(&original.block,written);
            if probe != original.block || local {
                crate::java_type_substitution::bind_original_named_type_block_in_value_scope(&mut current.block, written, if local { &taint } else { chosen.as_ref().unwrap_or(&taint) }, &values);
                if local || chosen.is_none() || crate::java_type_substitution::original_named_type_block_is_pending(&current.block) { pending.push(format!("{canonical} TYPE initializer namespace is unresolved in {owner}")); }
            }
        }
    }
}

fn named_type_member_has_demand(item:&Member,written:&str)->bool {
    if let Member::Type(ty)=item {return named_type_declaration_has_demand(ty,written);}
    let mut probe=item.clone();
    crate::java_type_substitution::bind_original_named_type_member(&mut probe,written,&nominal("__OriginalPlatformTypeBindingProbe".into()));
    probe!=*item || named_type_nested_scope_has_demand(item,written)
}
fn named_type_declaration_has_demand(ty:&TypeDecl,written:&str)->bool {
    ty.members.iter().any(|item|named_type_member_has_demand(item,written))
        || ty.extends.iter().chain(&ty.implements).chain(&ty.permits).any(|header|{
            let mut probe=header.clone();rewrite_header_type_names(&mut probe,&[(written,&nominal("__OriginalPlatformTypeBindingProbe".into()))])
        })
        || ty.type_param_bounds.iter().flatten().any(|bound|{
            let mut probe=bound.clone();crate::java_type_substitution::bind_original_named_type(&mut probe,written,&nominal("__OriginalPlatformTypeBindingProbe".into()));probe!=*bound
        })
        || ty.static_init_blocks.iter().any(|init|{
            let mut probe=init.block.clone();crate::java_type_substitution::bind_original_named_type_block(&mut probe,written,&nominal("__OriginalPlatformTypeBindingProbe".into()));
            probe!=init.block || named_type_block_has_unbound_scope(&init.block,written)
        })
}
fn named_type_expression_has_unbound_scope(expr:&Expr,written:&str)->bool {
    let mut pending=false;
    crate::semantic_analysis::walk_expr(expr,&mut|value|match value{
        Expr::New{body:Some(body),..}=>pending|=body.iter().any(|item|named_type_member_has_demand(item,written)),
        Expr::Lambda{body:LambdaBody::Block(body),..}=>pending|=named_type_block_has_unbound_scope(body,written),
        _=>{}
    });pending
}
fn named_type_block_has_unbound_scope(body:&Block,written:&str)->bool {
    let mut pending=false;
    crate::semantic_analysis::walk_block_stmts(body,&mut|stmt|{
        if let Stmt::LocalType(ty)=stmt {pending|=named_type_declaration_has_demand(ty,written);}
    });
    // The expression walker enters lambda bodies; scan their statement TYPE
    // declarations too. These are read-only demand checks, not owner leases.
    crate::semantic_analysis::walk_block_exprs(body,&mut|value|match value{
        Expr::New{body:Some(members),..}=>pending|=members.iter().any(|item|named_type_member_has_demand(item,written)),
        Expr::Lambda{body:LambdaBody::Block(body),..}=>pending|=named_type_block_has_unbound_scope(body,written),
        _=>{}
    });pending
}
fn named_type_nested_scope_has_demand(item:&Member,written:&str)->bool {
    match item {
        Member::Method(method)=>method.body.as_ref().is_some_and(|body|named_type_block_has_unbound_scope(body,written)),
        Member::Constructor(ctor)=>ctor.body.as_ref().is_some_and(|body|named_type_block_has_unbound_scope(body,written)),
        Member::Field(field)=>field.initializer.as_ref().is_some_and(|expr|named_type_expression_has_unbound_scope(expr,written)),
        Member::Type(ty)=>named_type_declaration_has_demand(ty,written),
        _=>false,
    }
}

fn project_platform_declaration_type(current: &mut JavaType, original: &JavaType, graph: Option<&OriginalJavaTypeSelection>, written: &str,
    lexical: Option<&JavaType>, source_names: &HashMap<String, Option<String>>, canonical: &str) -> bool {
    match (current, original) {
        (JavaType::Named { name, args }, JavaType::Named { name: raw, args: raw_args }) => {
            let selected_args = match graph { Some(OriginalJavaTypeSelection::Declared { arguments, .. }) if arguments.len() == raw_args.len() => Some(arguments), _ => None };
            let mut unresolved = false;
            for (index, (child, raw_child)) in args.iter_mut().zip(raw_args).enumerate() {
                unresolved |= project_platform_declaration_type(child, raw_child, selected_args.and_then(|args| args.get(index)), written, lexical, source_names, canonical);
            }
            if raw == written {
                let owned = match graph {
                    Some(OriginalJavaTypeSelection::Declared { binary_name, module, origin: OriginalSelectedTypeOrigin::Class, enclosing: None, arguments })
                        if binary_name == canonical && module == "java.base" && arguments.len() == raw_args.len() => Some(nominal(binary_name.clone())),
                    Some(OriginalJavaTypeSelection::Declared { binary_name, origin: OriginalSelectedTypeOrigin::Source, enclosing: None, arguments, .. }) if arguments.len() == raw_args.len() => source_names.get(binary_name).and_then(|value| value.clone()).map(nominal),
                    _ => None,
                };
                if let Some(JavaType::Named { name: chosen, args: selected_args }) = lexical.cloned().or(owned) {
                    if selected_args.is_empty() { *name = chosen; } else { unresolved = true; }
                } else { unresolved = true; }
            }
            unresolved
        }
        (JavaType::Array(child), JavaType::Array(raw)) => project_platform_declaration_type(child, raw, match graph { Some(OriginalJavaTypeSelection::Array(value)) => Some(value), _ => None }, written, lexical, source_names, canonical),
        (JavaType::Wildcard(Some(WildcardBound::Extends(child))), JavaType::Wildcard(Some(WildcardBound::Extends(raw)))) => project_platform_declaration_type(child, raw, match graph { Some(OriginalJavaTypeSelection::Wildcard { upper: Some(value), lower: None }) => Some(value), _ => None }, written, lexical, source_names, canonical),
        (JavaType::Wildcard(Some(WildcardBound::Super(child))), JavaType::Wildcard(Some(WildcardBound::Super(raw)))) => project_platform_declaration_type(child, raw, match graph { Some(OriginalJavaTypeSelection::Wildcard { upper: None, lower: Some(value) }) => Some(value), _ => None }, written, lexical, source_names, canonical),
        (JavaType::Intersection(children), JavaType::Intersection(raw)) => children.iter_mut().zip(raw).fold(false, |missing, (child, raw)| project_platform_declaration_type(child, raw, None, written, lexical, source_names, canonical) || missing),
        _ => false,
    }
}

fn bind_platform_nominal_slots(current: &mut Member, original: &Member, unit: Option<&OriginalTypeSelectionUnit<'_>>,
    written: &str, lexical: Option<&JavaType>, source_names: &HashMap<String, Option<String>>, owner: &str, pending: &mut Vec<String>, canonical: &str) {
    let mut slot = |current: &mut JavaType, original: &JavaType, receipt: Option<&VerifiedDeclaredTypeSelection>| {
        if project_platform_declaration_type(current, original, receipt.filter(|receipt| receipt.declared_type() == original).map(|receipt| receipt.selected()), written, lexical, source_names, canonical) {
            pending.push(format!("{canonical} TYPE declaration is unresolved in {owner}"));
            crate::java_type_substitution::bind_original_named_type(current, written, &crate::java_type_substitution::unproved_original_named_type());
        }
    };
    match (current, original) {
        (Member::Field(current), Member::Field(original)) => slot(&mut current.ty, &original.ty, unit.and_then(|unit| unit.field(original))),
        (Member::Method(current), Member::Method(original)) => {
            slot(&mut current.return_type, &original.return_type, unit.and_then(|unit| unit.method_return(original)));
            for (position, (current, original_param)) in current.params.iter_mut().zip(&original.params).enumerate() { slot(&mut current.ty, &original_param.ty, unit.and_then(|unit| unit.method_parameter(original, position))); }
        }
        (Member::Constructor(current), Member::Constructor(original)) => for (position, (current, original_param)) in current.params.iter_mut().zip(&original.params).enumerate() { slot(&mut current.ty, &original_param.ty, unit.and_then(|unit| unit.constructor_parameter(original, position))); },
        _ => {}
    }
}

fn bind_declaration(
    current: &mut TypeDecl,
    declared: &TypeDecl,
    unit: &Program,
    hierarchy: &OriginalTypeNameScopes<'_>,
    pending: &mut Vec<String>,
    selected_unit: Option<&OriginalTypeSelectionUnit<'_>>,
    source_names: &HashMap<String, Option<String>>,
) {
    let Some(names) = declared.source_names.as_ref() else {
        return;
    };
    if names.original_declaration.is_none() {
        return;
    }
    let owner = &names.canonical;
    let class_selection = selected(
        hierarchy,
        owner,
        None,
        None,
        "String",
        OriginalTypeNameRole::Body,
    );
    let header_selection = selected(
        hierarchy,
        owner,
        None,
        None,
        "String",
        OriginalTypeNameRole::Header,
    );
    let qualified_body = selected(
        hierarchy,
        owner,
        None,
        None,
        "java.lang.String",
        OriginalTypeNameRole::Body,
    );
    let qualified_header = selected(
        hierarchy,
        owner,
        None,
        None,
        "java.lang.String",
        OriginalTypeNameRole::Header,
    );
    for (item, original) in current.members.iter_mut().zip(&declared.members) {
        if let (Member::Type(child), Member::Type(original)) = (&mut *item, original) {
            bind_declaration(child, original, unit, hierarchy, pending, selected_unit, source_names);
            continue;
        }
        let member_pending = pending.len();
        // Only exact per-site owned body observations may cover these TYPE
        // positions. Declaration/formal/local receipts are independent.
        let callable_coverage = selected_unit.and_then(|unit|
            unit.bind_callable_body_types(item, original, source_names));
        if member_has_pending_string_qualifier(callable_coverage.as_ref().unwrap_or(original),declared,hierarchy,owner) {
            pending.push(format!("String TYPE qualifier has unresolved original scope in {owner}"));
        }
        // Declaration slots consume only their own complete original receipt.
        // Existing uniform lexical proofs remain a compatible independent route.
        let role = OriginalTypeNameRole::Body;
        if matches!(item, Member::InstanceInitializer(init) if init.original_initializer_context.is_some()) { continue; }
        if matches!(item, Member::InstanceInitializer(_)) {
            // Lane A has a real block and callable analysis, but no verified
            // initializer TYPE lease. Never borrow the outer uniform proof.
            if member_has_string(item) || member_has_qualified_string(item) {
                crate::java_type_substitution::taint_unproved_original_string_member(item);
                pending.push(format!("instance initializer String TYPE scope requires its own original TYPE lease in {owner}"));
            }
            continue;
        }
        let bare = match original {
            Member::Method(method) => selected(hierarchy, owner, Some(method), None, "String", role),
            Member::Constructor(ctor) => selected(hierarchy, owner, None, Some(ctor), "String", role),
            _ => class_selection.clone(),
        };
        let qualified = match original {
            Member::Method(method) => selected(hierarchy, owner, Some(method), None, "java.lang.String", role),
            Member::Constructor(ctor) => selected(hierarchy, owner, None, Some(ctor), "java.lang.String", role),
            _ => qualified_body.clone(),
        };
        bind_member_declaration_slots(item, original, selected_unit, bare.as_ref(), qualified.as_ref(), source_names, owner, pending);
        let mut candidate = item.clone();
        let (mut coverage, locals, aligned) = prepare_named_local_types(&mut candidate, original, selected_unit, source_names, NamedLocalTypeFamily::String);
        if let Some(probe) = callable_coverage {
            coverage = probe;
            if !mask_verified_named_locals(&mut coverage, &locals, true) {
                pending.push(format!("owned callable TYPE coverage/local declaration join is unresolved in {owner}"));
            }
        }
        let coverage=selected_unit.map_or_else(||coverage.clone(),|unit|unit.initializer_type_coverage_probe(&coverage,&candidate));
        if !aligned { pending.push(format!("original String TYPE local declaration alignment is unresolved in {owner}")); }
        let anonymous = bind_anonymous_declaration_scopes(&mut candidate, selected_unit, source_names, pending);
        let scoped = !anonymous.is_empty();
        if unbound_nested_scope_except(&coverage, &anonymous) {
            if scoped { crate::java_type_substitution::taint_unproved_original_string_residual_scoped(&mut candidate); }
            else { crate::java_type_substitution::taint_unproved_original_string_residual(&mut candidate); }
            pending.push(format!("local or anonymous String TYPE scope requires its own original owner in {owner}"));
        } else {
            if member_residual_has_string_in_scope(&coverage, true, scoped) {
                let selected = qualified.as_ref().unwrap_or(&JavaType::Unknown("__PendingOriginalStringType".into())).clone();
                if scoped { crate::java_type_substitution::bind_original_string_residual_scoped(&mut candidate, &selected, true); }
                else { crate::java_type_substitution::bind_original_qualified_string_residual(&mut candidate, &selected); }
                if qualified.is_none() { pending.push(format!("qualified String TYPE residual scope is unresolved in {owner}")); }
            }
            if member_residual_has_string_in_scope(&coverage, false, scoped) {
                let selected = bare.as_ref().unwrap_or(&JavaType::Unknown("__PendingOriginalStringType".into())).clone();
                if scoped { crate::java_type_substitution::bind_original_string_residual_scoped(&mut candidate, &selected, false); }
                else { crate::java_type_substitution::bind_original_string_residual(&mut candidate, &selected); }
                if bare.is_none() { pending.push(format!("original String TYPE residual scope is unresolved in {owner}")); }
            }
        }
        let complete = aligned && pending.len() == member_pending;
        if !restore_named_local_types(&mut candidate, &locals, complete, &JavaType::Unknown("__PendingOriginalStringType".into())) {
            pending.push(format!("original String TYPE local declaration replay is unresolved in {owner}"));
        }
        *item = candidate;
    }
    let values=crate::java_type_substitution::value_scope_for_members(&declared.members,&crate::types::TypeEnv::new());
    if declared.static_init_blocks.iter().any(|init|block_has_pending_string_qualifier(&init.block,&values,hierarchy,owner,None,None)) {
        pending.push(format!("String TYPE qualifier has unresolved static scope in {owner}"));
    }
    let taint = JavaType::Unknown("__PendingOriginalStringType".into());
    if header_selection.is_none() && declaration_header_demand(declared) {
        pending.push(format!(
            "original String header/bound binding is unresolved in {owner}"
        ));
    }
    for text in current
        .extends
        .iter_mut()
        .chain(current.implements.iter_mut())
        .chain(current.permits.iter_mut())
    {
        // Decide both spellings from ORIGINAL tokens. In text form an
        // intrinsic String renders as java.lang.String; that generated output
        // must never be selected again as original qualified source syntax.
        let has = header_has_qualified_string(text);
        if has && qualified_header.is_none() {
            pending.push(format!(
                "qualified String header namespace is unresolved in {owner}"
            ));
        }
        rewrite_header_type_names(text,&[
            ("String",header_selection.as_ref().unwrap_or(&taint)),
            ("java.lang.String",qualified_header.as_ref().unwrap_or(&taint)),
        ]);
    }
    for bound in current.type_param_bounds.iter_mut().flatten() {
        crate::java_type_substitution::bind_original_string_type(
            bound,
            header_selection.as_ref().unwrap_or(&taint),
        );
        let mut probe = bound.clone();
        crate::java_type_substitution::bind_original_qualified_string_type(&mut probe, &taint);
        if probe != *bound && qualified_header.is_none() {
            pending.push(format!(
                "qualified String bound namespace is unresolved in {owner}"
            ));
        }
        crate::java_type_substitution::bind_original_qualified_string_type(
            bound,
            qualified_header.as_ref().unwrap_or(&taint),
        );
    }
    for init in &mut current.static_init_blocks {
        let before = init.block.clone();
        crate::java_type_substitution::bind_original_string_block(
            &mut init.block,
            class_selection.as_ref().unwrap_or(&taint),
        );
        if class_selection.is_none() && before != init.block {
            pending.push(format!(
                "original String initializer namespace is unresolved in {owner}"
            ));
        }
        let before = init.block.clone();
        crate::java_type_substitution::bind_original_qualified_string_block(
            &mut init.block,
            qualified_body.as_ref().unwrap_or(&taint),
        );
        if qualified_body.is_none() && before != init.block {
            pending.push(format!(
                "qualified String initializer namespace is unresolved in {owner}"
            ));
        }
    }
}

fn original_source_type_names(units: &[Program]) -> HashMap<String, Option<String>> {
    fn declaration(ty: &TypeDecl, result: &mut HashMap<String, Option<String>>) {
        if let Some(names) = &ty.source_names
            && names.original_declaration.is_some()
        {
            result.entry(names.binary.clone()).and_modify(|value| *value = None)
                .or_insert_with(|| Some(names.canonical.clone()));
        }
        for item in &ty.members { if let Member::Type(child) = item { declaration(child, result); } }
    }
    let mut result = HashMap::new();
    for unit in units { for ty in &unit.types { declaration(ty, &mut result); } }
    result
}

/// This is a pure component projection. Only the caller below can provide a
/// current, exact declaration receipt. Other owner spellings and generic slots
/// are never replaced from a selected String child or a binary-name heuristic.
fn project_declaration_type(
    original: &JavaType,
    selected_type: Option<&OriginalJavaTypeSelection>,
    bare: Option<&JavaType>,
    qualified: Option<&JavaType>,
    source_names: &HashMap<String, Option<String>>,
) -> (JavaType, bool) {
    fn selected_token(
        graph: Option<&OriginalJavaTypeSelection>, old: Option<&JavaType>, arity: usize,
        source_names: &HashMap<String, Option<String>>,
    ) -> Option<JavaType> {
        if let Some(old) = old { return Some(old.clone()); }
        let graph = graph?;
        if arity == 0 && graph.is_jdk_string() {
            // Explicit semantic identity must survive a later lexical String
            // binder rename; this is not a Rust/backend/copy permission.
            return Some(nominal("java.lang.String".into()));
        }
        if let OriginalJavaTypeSelection::Declared {
            binary_name, origin: OriginalSelectedTypeOrigin::Source,
            enclosing: None, arguments, ..
        } = graph
            && arguments.len() == arity
        {
            return source_names.get(binary_name)?.as_ref().cloned().map(nominal);
        }
        // TYPEVAR needs an existing original lexical binder proof. A class
        // name, foreign module or enclosing generic owner cannot create one.
        None
    }
    match original {
        JavaType::String => match selected_token(selected_type, bare, 0, source_names) {
            Some(value) => (value, false),
            None => (JavaType::Unknown("__PendingOriginalStringType".into()), true),
        },
        JavaType::Array(child) => {
            let selected_child = match selected_type { Some(OriginalJavaTypeSelection::Array(value)) => Some(value.as_ref()), _ => None };
            let (value, pending) = project_declaration_type(child, selected_child, bare, qualified, source_names);
            (JavaType::Array(Box::new(value)), pending)
        }
        JavaType::Nullable(child) => {
            // No Java parser product contains this physical constructor. Do
            // not borrow an array/class receipt through a manufactured shell.
            let (value, pending) = project_declaration_type(child, None, bare, qualified, source_names);
            (JavaType::Nullable(Box::new(value)), pending)
        }
        JavaType::Named { name, args } => {
            let selected_args = match selected_type {
                Some(OriginalJavaTypeSelection::Declared { enclosing: None, arguments, .. }) if arguments.len() == args.len() => Some(arguments),
                _ => None,
            };
            let mut pending = false;
            let arguments = args.iter().enumerate().map(|(index, value)| {
                let (value, missing) = project_declaration_type(value, selected_args.and_then(|items| items.get(index)), bare, qualified, source_names);
                pending |= missing; value
            }).collect::<Vec<_>>();
            if name == "java.lang.String" {
                match selected_token(selected_type, qualified, args.len(), source_names) {
                    Some(JavaType::Named { name, args: selected_args }) if selected_args.is_empty() => (JavaType::Named { name, args: arguments }, pending),
                    Some(value) if args.is_empty() => (value, pending),
                    _ => (JavaType::Unknown("__PendingOriginalStringType".into()), true),
                }
            } else { (JavaType::Named { name: name.clone(), args: arguments }, pending) }
        }
        JavaType::Wildcard(Some(WildcardBound::Extends(child))) => {
            let selected_child = match selected_type { Some(OriginalJavaTypeSelection::Wildcard { upper: Some(value), lower: None }) => Some(value.as_ref()), _ => None };
            let (value, pending) = project_declaration_type(child, selected_child, bare, qualified, source_names);
            (JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(value)))), pending)
        }
        JavaType::Wildcard(Some(WildcardBound::Super(child))) => {
            let selected_child = match selected_type { Some(OriginalJavaTypeSelection::Wildcard { upper: None, lower: Some(value) }) => Some(value.as_ref()), _ => None };
            let (value, pending) = project_declaration_type(child, selected_child, bare, qualified, source_names);
            (JavaType::Wildcard(Some(WildcardBound::Super(Box::new(value)))), pending)
        }
        JavaType::Intersection(values) => {
            let mut pending = false;
            let values = values.iter().map(|value| {
                let (value, missing) = project_declaration_type(value, None, bare, qualified, source_names);
                pending |= missing; value
            }).collect();
            (JavaType::Intersection(values), pending)
        }
        _ => (original.clone(), false),
    }
}

fn bind_member_declaration_slots(
    current: &mut Member, original: &Member,
    selected_unit: Option<&OriginalTypeSelectionUnit<'_>>,
    bare: Option<&JavaType>, qualified: Option<&JavaType>,
    source_names: &HashMap<String, Option<String>>, owner: &str,
    pending: &mut Vec<String>,
) {
    let mut slot = |current: &mut JavaType, original: &JavaType,
                    receipt: Option<&VerifiedDeclaredTypeSelection>, description: &str| {
        let graph = receipt.filter(|receipt| receipt.declared_type() == original).map(|receipt| receipt.selected());
        let (value, unresolved) = project_declaration_type(original, graph, bare, qualified, source_names);
        *current = value;
        if unresolved { pending.push(format!("original String TYPE declaration {description} is unresolved in {owner}")); }
    };
    match (current, original) {
        (Member::Field(current), Member::Field(original)) => {
            slot(&mut current.ty, &original.ty, selected_unit.and_then(|unit| unit.field(original)), "field");
        }
        (Member::Method(current), Member::Method(original)) => {
            slot(&mut current.return_type, &original.return_type, selected_unit.and_then(|unit| unit.method_return(original)), "return");
            for (position, (current, parameter)) in current.params.iter_mut().zip(&original.params).enumerate() {
                slot(&mut current.ty, &parameter.ty, selected_unit.and_then(|unit| unit.method_parameter(original, position)), "method formal");
            }
        }
        (Member::Constructor(current), Member::Constructor(original)) => {
            for (position, (current, parameter)) in current.params.iter_mut().zip(&original.params).enumerate() {
                slot(&mut current.ty, &parameter.ty, selected_unit.and_then(|unit| unit.constructor_parameter(original, position)), "constructor formal");
            }
        }
        _ => {}
    }
}

fn member_residual_has_string(member: &Member) -> bool {
    let mut probe = member.clone();
    crate::java_type_substitution::bind_original_string_residual(&mut probe, &nominal("__OriginalStringBindingProbe".into()));
    probe != *member
}
fn member_residual_has_string_in_scope(member: &Member, qualified: bool, scoped: bool) -> bool {
    if !scoped { return if qualified { member_residual_has_qualified_string(member) } else { member_residual_has_string(member) }; }
    let mut probe = member.clone();
    crate::java_type_substitution::bind_original_string_residual_scoped(&mut probe, &nominal("__OriginalStringBindingProbe".into()), qualified);
    probe != *member
}

/// Visit local declaration slots of this callable only. In particular, never
/// borrow its TYPE receipts for a lambda, local class or nested anonymous body.
fn visit_callable_local_declarations(statements: &mut [Stmt], visit: &mut impl FnMut(&mut Stmt)) {
    for statement in statements {
        if matches!(statement, Stmt::VarDecl { .. }) { visit(statement); }
        match statement {
            Stmt::If { then_block, else_block, .. } => {
                visit_callable_local_declarations(&mut then_block.statements, visit);
                if let Some(body) = else_block { visit_callable_local_declarations(&mut body.statements, visit); }
            },
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::EnhancedFor { body, .. }
            | Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => visit_callable_local_declarations(&mut body.statements, visit),
            Stmt::For { init, body, .. } => {
                visit_callable_local_declarations(init, visit);
                visit_callable_local_declarations(&mut body.statements, visit);
            },
            Stmt::Switch { cases, .. } => for case in cases { visit_callable_local_declarations(&mut case.statements, visit); },
            Stmt::Try { resources, body, catches, finally_block, .. } => {
                visit_callable_local_declarations(resources, visit);
                visit_callable_local_declarations(&mut body.statements, visit);
                for catch in catches { visit_callable_local_declarations(&mut catch.body.statements, visit); }
                if let Some(body) = finally_block { visit_callable_local_declarations(&mut body.statements, visit); }
            },
            _ => {},
        }
    }
}

/// Temporary per-callable declaration masks. These never leave this pass or
/// grant TYPE authority to an initializer, qualifier, lambda or nested owner.
const VERIFIED_NAMED_LOCAL_MASK: &str = "\0verified-original-named-local:";
#[derive(Clone, Copy)]
enum NamedLocalTypeFamily<'a> { String, Platform(&'a str) }
struct VerifiedNamedLocalSlot { ordinal: usize, original: Stmt, prior: JavaType, selected: JavaType }
fn callable_body_mut(member: &mut Member) -> Option<&mut Block> {
    match member { Member::Method(method) => method.body.as_mut(), Member::Constructor(ctor) => ctor.body.as_mut(), _ => None }
}
fn callable_local_snapshots(member: &Member) -> Vec<Stmt> {
    let mut member = member.clone(); let mut slots = Vec::new();
    if let Some(body) = callable_body_mut(&mut member) {
        visit_callable_local_declarations(&mut body.statements, &mut |statement| slots.push(statement.clone()));
    }
    slots
}
fn local_declaration_identity_matches(current: &Stmt, original: &Stmt) -> bool {
    match (current, original) {
        (Stmt::VarDecl { original_span: a, is_final: af, name: an, source_name: asn, binding: ab, .. },
         Stmt::VarDecl { original_span: b, is_final: bf, name: bn, source_name: bsn, binding: bb, .. }) =>
            a == b && af == bf && an == bn && asn == bsn && ab == bb,
        _ => false,
    }
}
fn named_local_mask(ordinal: usize) -> JavaType {
    JavaType::Unknown(format!("{VERIFIED_NAMED_LOCAL_MASK}{ordinal}"))
}
fn mask_verified_named_locals(member: &mut Member, plan: &[VerifiedNamedLocalSlot], raw: bool) -> bool {
    let mut ordinal = 0; let mut applied = 0; let mut position = 0; let mut valid = true;
    if let Some(body) = callable_body_mut(member) {
        visit_callable_local_declarations(&mut body.statements, &mut |statement| {
            if let Some(slot) = plan.get(position).filter(|slot| slot.ordinal == ordinal) {
                position += 1;
                let Stmt::VarDecl { ty: original_ty, .. } = &slot.original else { unreachable!() };
                if !local_declaration_identity_matches(statement, &slot.original) { valid = false; }
                else if let Stmt::VarDecl { ty, .. } = statement {
                    if ty != if raw { original_ty } else { &slot.prior } { valid = false; }
                    else { *ty = named_local_mask(ordinal); applied += 1; }
                }
            }
            ordinal += 1;
        });
    }
    valid && applied == plan.len()
}
fn named_local_type_demand(ty: &JavaType, family: NamedLocalTypeFamily<'_>) -> bool {
    let mut demand = ty.clone();
    let probe = nominal("__OriginalNamedLocalDemandProbe".into());
    match family {
        NamedLocalTypeFamily::String => {
            crate::java_type_substitution::bind_original_string_type(&mut demand, &probe);
            crate::java_type_substitution::bind_original_qualified_string_type(&mut demand, &probe);
        },
        NamedLocalTypeFamily::Platform(canonical) => for written in [canonical.rsplit('.').next().unwrap(), canonical] {
            crate::java_type_substitution::bind_original_named_type(&mut demand, written, &probe);
        },
    }
    demand != *ty
}

// These masks have a separate namespace from declaration masks. They cover
// only original ClassLiteral TYPE operands, never their values or qualifiers.
const VERIFIED_PLATFORM_LITERAL_MASK: &str = "\0verified-original-platform-literal:";
struct VerifiedPlatformLiteralSlot {
    path: paths::BodyPath,
    site: crate::original_java_authority::OriginalExecutableTypeSiteId,
    raw: JavaType,
    selected: JavaType,
}
fn platform_literal_mask(position: usize) -> JavaType {
    JavaType::Unknown(format!("{VERIFIED_PLATFORM_LITERAL_MASK}{position}"))
}
pub(crate) fn named_executable_context(member: &Member) -> Option<crate::original_java_authority::OriginalExecutableContext> {
    let (index, span, kind) = match member {
        Member::Method(method) => (method.original_type_context.as_ref()?, method.span, "method_declaration"),
        Member::Constructor(ctor) => (ctor.original_type_context.as_ref()?, ctor.span, "constructor_declaration"),
        _ => return None,
    };
    Some(crate::original_java_authority::OriginalExecutableContext::NamedCallable(
        index.named_declaration_at(span, kind)?.clone(),
    ))
}
fn platform_literal_projection(
    raw: &JavaType, selected: &OriginalJavaTypeSelection,
    source_names: &HashMap<String, Option<String>>, canonical: &str,
) -> Option<JavaType> {
    match (raw, selected) {
        (JavaType::Array(raw), OriginalJavaTypeSelection::Array(selected)) => Some(JavaType::Array(Box::new(
            platform_literal_projection(raw, selected, source_names, canonical)?,
        ))),
        (JavaType::Named { name, args }, OriginalJavaTypeSelection::Declared {
            binary_name, origin, enclosing: None, arguments, ..
        }) if args.is_empty() && arguments.is_empty()
            && (name == canonical || name == canonical.rsplit('.').next()?) => {
            match origin {
                // CLASS observations also cover an unnamed classpath module.
                // Module/native-provider admission remains a separate contract.
                OriginalSelectedTypeOrigin::Class if !binary_name.is_empty() =>
                    Some(nominal(binary_name.clone())),
                OriginalSelectedTypeOrigin::Source => source_names.get(binary_name)?.clone().map(nominal),
                _ => None,
            }
        }
        _ => None,
    }
}
fn mask_platform_literal_types(member: &mut Member, plan: &[VerifiedPlatformLiteralSlot]) -> bool {
    if plan.is_empty() { return true; }
    let Some(body) = callable_body_mut(member) else { return false; };
    let mut seen = std::collections::BTreeSet::new();
    let mut valid = true;
    mut_paths::sites_mut(body, &mut |path, site| {
        let mut_paths::SiteMut::Expression(Expr::ClassLiteral(ty, origin)) = site else { return; };
        for (position, slot) in plan.iter().enumerate() {
            if path != slot.path && origin.original_site() != Some(&slot.site) { continue; }
            if path != slot.path || origin.original_site() != Some(&slot.site)
                || *ty != slot.raw || !seen.insert(position)
            { valid = false; }
            else { *ty = platform_literal_mask(position); }
        }
    });
    valid && seen.len() == plan.len()
}
fn prepare_platform_literal_types(
    current: &mut Member, coverage: &mut Member, original: &Member,
    rows: Option<&[PreparedClassLiteralIdentity]>, source_names: &HashMap<String, Option<String>>,
    canonical: &str,
) -> (Vec<VerifiedPlatformLiteralSlot>, bool) {
    let Some(rows) = rows else { return (Vec::new(), true); };
    let Some(context) = named_executable_context(original) else { return (Vec::new(), true); };
    let mut raw = original.clone();
    let Some(body) = callable_body_mut(&mut raw) else { return (Vec::new(), true); };
    let mut plan = Vec::new();
    let mut valid = true;
    paths::sites(body, &mut |path, site| {
        let paths::Site::Expression(Expr::ClassLiteral(ty, origin)) = site else { return; };
        if !named_local_type_demand(ty, NamedLocalTypeFamily::Platform(canonical)) { return; }
        let selected = (|| {
            let site = origin.original_site()?;
            if site.executable_context() != &context
                || site.original_source() != context.original_source()
                || crate::parser::parse_hierarchy_type(site.original_source().get(
                    site.written_type_span().start()..site.written_type_span().end(),
                )?) != *ty
                || plan.iter().any(|slot: &VerifiedPlatformLiteralSlot| slot.site == *site)
            { return None; }
            let mut matches = rows.iter().filter(|row| row.site == *site);
            let row = matches.next()?;
            if matches.next().is_some() || row.prepared_type.is_some() { return None; }
            row.java_binary_name().ok()?; // The complete graph must agree with its descriptor.
            Some(VerifiedPlatformLiteralSlot {
                path, site: site.clone(), raw: ty.clone(),
                selected: platform_literal_projection(ty, row.selected()?, source_names, canonical)?,
            })
        })();
        if let Some(slot) = selected { plan.push(slot); } else { valid = false; }
    });
    if !valid { return (Vec::new(), false); }
    let mut candidate = current.clone();
    let mut probe = coverage.clone();
    if !mask_platform_literal_types(&mut candidate, &plan)
        || !mask_platform_literal_types(&mut probe, &plan)
    { return (Vec::new(), false); }
    *current = candidate;
    *coverage = probe;
    (plan, true)
}
fn restore_platform_literal_types(member: &mut Member, plan: &[VerifiedPlatformLiteralSlot], complete: bool) -> bool {
    if plan.is_empty() { return true; }
    let mut candidate = member.clone();
    let Some(body) = callable_body_mut(&mut candidate) else { return false; };
    let mut seen = std::collections::BTreeSet::new();
    let mut valid = true;
    mut_paths::sites_mut(body, &mut |path, site| {
        let mut_paths::SiteMut::Expression(Expr::ClassLiteral(ty, origin)) = site else { return; };
        for (position, slot) in plan.iter().enumerate() {
            if path != slot.path && origin.original_site() != Some(&slot.site) { continue; }
            if path != slot.path || origin.original_site() != Some(&slot.site)
                || *ty != platform_literal_mask(position) || !seen.insert(position)
            { valid = false; }
            else {
                *ty = if complete { slot.selected.clone() }
                    else { crate::java_type_substitution::unproved_original_named_type() };
            }
        }
    });
    if !valid || seen.len() != plan.len() { return false; }
    *member = candidate;
    true
}
fn taint_platform_literal_types(member: &mut Member, plan: &[VerifiedPlatformLiteralSlot]) {
    let Some(body) = callable_body_mut(member) else { return; };
    mut_paths::sites_mut(body, &mut |path, site| {
        if let mut_paths::SiteMut::Expression(Expr::ClassLiteral(ty, origin)) = site {
            if plan.iter().any(|slot| slot.path == path || origin.original_site() == Some(&slot.site))
                || matches!(ty, JavaType::Unknown(name) if name.starts_with(VERIFIED_PLATFORM_LITERAL_MASK))
            { *ty = crate::java_type_substitution::unproved_original_named_type(); }
        }
    });
}

fn prepare_named_local_types(
    current: &mut Member, original: &Member, unit: Option<&OriginalTypeSelectionUnit<'_>>,
    source_names: &HashMap<String, Option<String>>, family: NamedLocalTypeFamily<'_>,
) -> (Member, Vec<VerifiedNamedLocalSlot>, bool) {
    let mut coverage = original.clone();
    let raw = callable_local_snapshots(original);
    if !raw.iter().any(|statement| matches!(statement, Stmt::VarDecl { ty, .. } if named_local_type_demand(ty, family))) {
        return (coverage, Vec::new(), true);
    }
    let view: Option<OriginalCallableLocalTypeSelectionUnit<'_>> = match original {
        Member::Method(method) => unit.and_then(|unit| unit.method_locals(method)),
        Member::Constructor(ctor) => unit.and_then(|unit| unit.constructor_locals(ctor)),
        _ => None,
    };
    let Some(view) = view else { return (coverage, Vec::new(), true) };
    let actual = callable_local_snapshots(current);
    if raw.len() != actual.len() || raw.iter().zip(&actual).any(|(raw, actual)| !local_declaration_identity_matches(actual, raw)) {
        return (coverage, Vec::new(), false);
    }
    let mut plan = Vec::new();
    for (ordinal, (original, current)) in raw.into_iter().zip(actual).enumerate() {
        let (Stmt::VarDecl { ty, .. }, Stmt::VarDecl { ty: prior, .. }) = (&original, &current) else { unreachable!() };
        if !named_local_type_demand(ty, family) { continue; }
        let Some(receipt) = view.local(&original).filter(|receipt| receipt.declared_type() == ty) else { continue };
        let (selected, missing) = match family {
            NamedLocalTypeFamily::String => project_declaration_type(ty, Some(receipt.selected()), None, None, source_names),
            NamedLocalTypeFamily::Platform(canonical) => {
                // Retain previously selected String children. The original
                // spelling, not generated output, controls BOTH family passes.
                let mut selected = prior.clone(); let mut missing = false;
                for written in [canonical.rsplit('.').next().unwrap(), canonical] {
                    missing |= project_platform_declaration_type(&mut selected, ty, Some(receipt.selected()), written, None, source_names, canonical);
                }
                (selected, missing)
            },
        };
        if !missing { plan.push(VerifiedNamedLocalSlot { ordinal, original, prior: prior.clone(), selected }); }
    }
    // The residual walk consults TypeEnv ONLY for presence of exact value
    // names in method references; insert_local is keyed insertion, never type
    // equality/alias merging. Distinct opaque masks preserve every name and
    // binding while preventing generated TYPE outputs becoming source input.
    let valid = mask_verified_named_locals(current, &plan, false) && mask_verified_named_locals(&mut coverage, &plan, true);
    (coverage, plan, valid)
}
fn restore_named_local_types(member: &mut Member, plan: &[VerifiedNamedLocalSlot], complete: bool, taint: &JavaType) -> bool {
    let mut ordinal = 0; let mut restored = 0; let mut position = 0; let mut valid = true;
    if let Some(body) = callable_body_mut(member) {
        visit_callable_local_declarations(&mut body.statements, &mut |statement| {
            if let Some(slot) = plan.get(position).filter(|slot| slot.ordinal == ordinal) {
                position += 1;
                if !local_declaration_identity_matches(statement, &slot.original) { valid = false; }
                else if let Stmt::VarDecl { ty, .. } = statement {
                    if *ty != named_local_mask(ordinal) { valid = false; }
                    else { *ty = if complete { slot.selected.clone() } else { taint.clone() }; restored += 1; }
                }
            }
            ordinal += 1;
        });
        // A failed internal alignment can never publish a coverage placeholder.
        visit_callable_local_declarations(&mut body.statements, &mut |statement| {
            if let Stmt::VarDecl { ty, .. } = statement {
                if matches!(ty, JavaType::Unknown(name) if name.starts_with(VERIFIED_NAMED_LOCAL_MASK)) { *ty = taint.clone(); valid = false; }
            }
        });
    }
    valid && restored == plan.len()
}

fn bind_anonymous_local_declaration_types(
    target: &mut MethodDecl, original: &MethodDecl, lease: &OriginalAnonymousTypeSelectionUnit<'_>,
    source_names: &HashMap<String, Option<String>>, coverage_probe: bool,
) -> bool {
    let Some(body) = &mut target.body else { return false };
    let method = lease.method_locals(original);
    let mut missing = false;
    visit_callable_local_declarations(&mut body.statements, &mut |statement| {
        let raw = statement.clone();
        let Stmt::VarDecl { ty, .. } = statement else { unreachable!() };
        let mut demand = ty.clone();
        let probe = nominal("__OriginalLocalTypeDemandProbe".into());
        crate::java_type_substitution::bind_original_string_type(&mut demand, &probe);
        crate::java_type_substitution::bind_original_qualified_string_type(&mut demand, &probe);
        if demand == *ty { return; }
        let receipt = method.as_ref().and_then(|method| method.local(&raw)).filter(|receipt| receipt.declared_type() == ty);
        let (selected, unresolved) = project_declaration_type(ty, receipt.map(|receipt| receipt.selected()), None, None, source_names);
        missing |= unresolved;
        if !unresolved {
            // This separate probe erases only the exact, successfully verified
            // TYPE slot from the residual-demand check. It is never published.
            *ty = if coverage_probe { JavaType::Primitive(PrimitiveType::Int) } else { selected };
        }
    });
    missing
}

/// Bind only complete original declaration slots of a genuinely attributed
/// anonymous construction. No outer lexical proof enters this body, and this
/// lease conveys neither a Ready lift nor a native/storage/capture policy.
fn bind_anonymous_declaration_scopes(
    member: &mut Member, unit: Option<&OriginalTypeSelectionUnit<'_>>,
    source_names: &HashMap<String, Option<String>>, pending: &mut Vec<String>,
) -> Vec<OriginalAnonymousClassId> {
    let mut completed = Vec::new();
    // None deliberately retains the existing default/JVM-free gate.
    let Some(unit) = unit else { return completed };
    crate::java_type_substitution::visit_original_anonymous_scope_roots(member, &mut |expression| {
        let original = expression.clone();
        let Expr::New { body: Some(body), .. } = &original else { return };
        if !body.iter().any(|m| member_has_string(m) || member_has_qualified_string(m)) { return; }
        let lease = unit.anonymous_scope(&original);
        // This first TYPE slice handles declaration slots, not arbitrary body
        // TYPE uses or local-class/lambda namespaces. Opaque syntax cannot
        // manufacture absence merely because the TYPE walker cannot see it.
        let mut coverage_body = body.clone();
        let mut candidate = body.clone();
        let mut unresolved = lease.is_none();
        if let Some(lease) = &lease {
            let mut local_unresolved = false;
            let mut slot = |current: &mut JavaType, declared: &JavaType, receipt: Option<&VerifiedDeclaredTypeSelection>| {
                let selected = receipt.filter(|r| r.declared_type() == declared).map(|r| r.selected());
                let (value, missing) = project_declaration_type(declared, selected, None, None, source_names);
                *current = value; unresolved |= missing;
            };
            for (index, (current, original)) in candidate.iter_mut().zip(body).enumerate() {
                match (current, original) {
                    (Member::Field(current), Member::Field(original)) => slot(&mut current.ty, &original.ty, lease.field(original)),
                    (Member::Method(current), Member::Method(original)) => {
                        slot(&mut current.return_type, &original.return_type, lease.method_return(original));
                        for (position, (param, raw)) in current.params.iter_mut().zip(&original.params).enumerate() {
                            slot(&mut param.ty, &raw.ty, lease.method_parameter(original, position));
                        }
                        local_unresolved |= bind_anonymous_local_declaration_types(current, original, lease, source_names, false);
                        let Member::Method(coverage) = &mut coverage_body[index] else { unreachable!() };
                        local_unresolved |= bind_anonymous_local_declaration_types(coverage, original, lease, source_names, true);
                    },
                    _ => {},
                }
            }
            drop(slot);
            unresolved |= local_unresolved;
        }
        let covered = coverage_body.iter().all(|m| {
            if let Member::InstanceInitializer(init)=m {return crate::original_java_authority::initializer_has_exact_raw_type_binding(init);}
            if !matches!(m, Member::Field(_) | Member::Method(_))
                || unbound_nested_scope(m) || member_residual_has_string(m) || member_residual_has_qualified_string(m) { return false; }
            let mut opaque = false;
            if let Member::Method(method) = m {
                let Some(body) = &method.body else { return false };
                crate::semantic_analysis::walk_block_stmts(body, &mut |statement| {
                    opaque |= matches!(statement, Stmt::Unsupported(_) | Stmt::LocalType(_));
                });
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| opaque |= matches!(expr, Expr::Unsupported { .. } | Expr::Raw(_)));
            }
            if let Member::Field(field) = m {
                if let Some(value) = &field.initializer { crate::semantic_analysis::walk_expr(value, &mut |expr| opaque |= matches!(expr, Expr::Unsupported { .. } | Expr::Raw(_))); }
            }
            !opaque
        });
        unresolved |= !covered;
        if unresolved {
            pending.push("anonymous String TYPE scope lacks complete original declaration/body coverage".into());
            if let Expr::New { body: Some(body), .. } = expression {
                for item in body { crate::java_type_substitution::taint_unproved_original_string_member(item); }
            }
        } else if let Some(lease) = lease {
            if let Expr::New { body, .. } = expression { *body = Some(candidate); }
            completed.push(lease.owner().clone());
        }
    });
    completed
}
fn member_residual_has_qualified_string(member: &Member) -> bool {
    let mut probe = member.clone();
    crate::java_type_substitution::bind_original_qualified_string_residual(&mut probe, &nominal("__OriginalQualifiedStringProbe".into()));
    probe != *member
}

fn member_has_string(member: &Member) -> bool {
    // Compare only TYPE positions using the same walker, with an impossible
    // private nominal replacement. Literals/value names cannot trigger Pending.
    let mut probe = member.clone();
    crate::java_type_substitution::bind_original_string_member(
        &mut probe,
        &nominal("__OriginalStringBindingProbe".into()),
    );
    probe != *member
}

fn member_has_qualified_string(member: &Member) -> bool {
    let mut probe = member.clone();
    crate::java_type_substitution::bind_original_qualified_string_member(
        &mut probe,
        &nominal("__OriginalQualifiedStringProbe".into()),
    );
    probe != *member
}

// Read-only namespace check. A lexical VALUE binding wins; this never
// rewrites a Var/FieldAccess/method-reference target based on its spelling.
fn block_has_pending_string_qualifier(
    body:&Block,values:&crate::types::TypeEnv,hierarchy:&OriginalTypeNameScopes<'_>,
    owner:&str,method:Option<&MethodDecl>,constructor:Option<&ConstructorDecl>,
)->bool {
    let mut pending=false;
    crate::semantic_analysis::walk_block_exprs_with_types(body,values,&mut|expr,env| {
        fn qualifier(expr:&Expr)->Option<&str>{
            match expr {
                Expr::Var(name, _) if name=="String"=>Some("String"),
                Expr::FieldAccess(parent,leaf, _) if leaf=="String" && matches!(parent.as_ref(),Expr::FieldAccess(root,part, _)if part=="lang"&&matches!(root.as_ref(),Expr::Var(head, _)if head=="java"))=>Some("java.lang.String"),
                _=>None,
            }
        }
        let written=match expr {
            Expr::Call{receiver:Some(receiver),..}=>qualifier(receiver),
            Expr::MethodReference{target,receiver:None,..} if target=="String"||target=="java.lang.String"=>Some(target.as_str()),
            Expr::MethodReference{receiver:Some(receiver),..}=>qualifier(receiver),
            _=>None,
        };
        let Some(written)=written else{return};
        let head=written.split('.').next().unwrap();
        if env.local_type(head).is_some()||env.field_type(head).is_some(){return;}
        match hierarchy.bind_name(owner,method,constructor,written,OriginalTypeNameRole::Body) {
            Err(_)=>pending=true,
            // The raw TYPE namespace proof is not a member/value invocation
            // proof. Do not let a source `java` prefix reach the platform
            // static shortcut after canonical aliases have been suppressed.
            Ok(OriginalTypeNameBinding::Source(_)) if written=="java.lang.String"=>pending=true,
            _=>{},
        }
    });
    pending
}
fn member_has_pending_string_qualifier(member:&Member,declared:&TypeDecl,hierarchy:&OriginalTypeNameScopes<'_>,owner:&str)->bool {
    let mut values=crate::java_type_substitution::value_scope_for_members(&declared.members,&crate::types::TypeEnv::new());
    match member {
        Member::Method(method)=>{
            for param in &method.params {values.insert_local(param.name.clone(),param.ty.clone());values.insert_local(param.source_name.clone(),param.ty.clone());}
            method.body.as_ref().is_some_and(|body|block_has_pending_string_qualifier(body,&values,hierarchy,owner,Some(method),None))
        }
        Member::Constructor(ctor)=>{
            for param in &ctor.params {values.insert_local(param.name.clone(),param.ty.clone());values.insert_local(param.source_name.clone(),param.ty.clone());}
            ctor.body.as_ref().is_some_and(|body|block_has_pending_string_qualifier(body,&values,hierarchy,owner,None,Some(ctor)))
        }
        Member::Field(field)=>field.initializer.as_ref().is_some_and(|value|block_has_pending_string_qualifier(&Block{statements:vec![Stmt::Expr(value.clone())]},&values,hierarchy,owner,None,None)),
        _=>false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_string_type_binding_keeps_native_and_source_producers_distinct() {
        let source = r#"class Host {
            static class String { int state; String change(){ return this; } }
            String source; java.lang.String nativeValue;
            String pass(String x) { String local = new String(); Object y = (String)x;
                Class<?> cls = String.class; return local.change(); }
            java.lang.String nativePass(java.lang.String x) { return new java.lang.String("same"); }
        }"#;
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut [(&mut parsed.program, source)]).is_empty());
        let host = &parsed.program.types[0];
        let Member::Field(source_field) = &host.members[1] else {
            panic!()
        };
        assert_eq!(source_field.ty, nominal("Host$String".into()));
        let Member::Field(native_field) = &host.members[2] else {
            panic!()
        };
        assert_eq!(native_field.ty, nominal("java.lang.String".into()));
        let Member::Method(pass) = &host.members[3] else {
            panic!()
        };
        assert_eq!(pass.return_type, nominal("Host$String".into()));
        assert_eq!(pass.params[0].ty, pass.return_type);
        let Stmt::VarDecl {
            ty,
            initializer: Some(Expr::New { ty: birth, .. }),
            ..
        } = &pass.body.as_ref().unwrap().statements[0]
        else {
            panic!()
        };
        assert_eq!(ty, &pass.return_type);
        assert_eq!(birth, ty);
        let Member::Method(native) = &host.members[4] else {
            panic!()
        };
        let Stmt::Return(Some(Expr::New { ty, args, .. })) =
            &native.body.as_ref().unwrap().statements[0]
        else {
            panic!()
        };
        assert_eq!(ty, &nominal("java.lang.String".into()));
        assert!(matches!(&args[0], Expr::Literal(Literal::String(_))));
    }
    #[test]
    fn original_string_type_binding_on_demand_packages_use_complete_name_profile() {
        for imports in ["import java.util.*;", "import java.lang.*;", "import java.util.*; import java.lang.*;"] {
            let source=format!("{imports} class Host {{String text; java.lang.String qualified;}}");
            let mut parsed=crate::parser::parse_java_source(&source);
            let pending=bind_raw_units(&mut[(&mut parsed.program,&source)]);assert!(pending.is_empty(),"{pending:?}");
            let fields=parsed.program.types[0].members.iter().filter_map(|member|match member{Member::Field(field)=>Some(field),_=>None}).collect::<Vec<_>>();
            assert_eq!(fields[0].ty,JavaType::String);assert_eq!(fields[1].ty,nominal("java.lang.String".into()));
        }
        for imports in ["import foreign.*;", "import java.util.Map.*;", "import static java.util.Map.*;"] {
            let source=format!("{imports} class Host {{String text; java.lang.String qualified;}}");
            let mut parsed=crate::parser::parse_java_source(&source);
            assert!(!bind_raw_units(&mut[(&mut parsed.program,&source)]).is_empty(),"{source}");
            assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==JavaType::Unknown("__PendingOriginalStringType".into()))));
        }
        let source="import foreign.*; import java.lang.String; class Host {String text;}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==JavaType::String)));
        let source="import java.util.*; class Host<String> {String text;}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==nominal("String".into()))));
    }
    #[test]
    fn original_string_type_binding_on_demand_source_access_and_binary_identity() {
        for(public,ambiguous)in [(true,true),(false,false)] {
            let other=format!("package foo; {}class String {{}}",if public{"public "}else{""});
            let source="import foo.*; class Host {String text;}";
            let mut peer=crate::parser::parse_java_source(&other);let mut parsed=crate::parser::parse_java_source(source);
            let pending=bind_raw_units(&mut[(&mut peer.program,&other),(&mut parsed.program,source)]);
            assert_eq!(!pending.is_empty(),ambiguous,"{pending:?}");
            if !ambiguous{assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==JavaType::String)));}
        }
        let other="package foo; class String {}";
        let source="package foo; import java.lang.*; class Host {String text;}";
        let mut peer=crate::parser::parse_java_source(other);let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut peer.program,other),(&mut parsed.program,source)]).is_empty());
        assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==nominal("foo.String".into()))));
        let source="import java.lang.*; class java {static class lang {static class String {}}} class Host {String nativeText; java.lang.String sourceText;}";
        let mut parsed=crate::parser::parse_java_source(source);
        let pending=bind_raw_units(&mut[(&mut parsed.program,source)]);assert!(pending.is_empty(),"{pending:?}");
        let fields=parsed.program.types[1].members.iter().filter_map(|member|match member{Member::Field(field)=>Some(field),_=>None}).collect::<Vec<_>>();
        assert_eq!(fields[0].ty,JavaType::String);assert_eq!(fields[1].ty,nominal("java$lang$String".into()));
        // Independent JVM controls pin accessibility of a qualified TYPE
        // head separately from the member chain below that selected head.
        for (public_head,private_tail,pending_expected) in [(false,false,false),(true,false,false),(true,true,true)] {
            let head=if public_head{"public "}else{""};let tail=if private_tail{"private"}else{"public"};
            let other=format!("package foo; {head}class java {{ public static class lang {{ {tail} static class String {{}} }} }}");
            let source="import foo.*; class Host {java.lang.String text;}";
            let mut peer=crate::parser::parse_java_source(&other);let mut parsed=crate::parser::parse_java_source(source);
            let pending=bind_raw_units(&mut[(&mut peer.program,&other),(&mut parsed.program,source)]);
            assert_eq!(!pending.is_empty(),pending_expected,"{pending:?}");
            if !pending_expected {
                let expected=nominal(if public_head{"foo.java$lang$String"}else{"java.lang.String"}.into());
                assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==expected)));
            }
        }
        // Compiler-authority control: replacing a java.base class is not a
        // JVM-valid unpatched program, but its exact SOURCE binary vetoes native.
        let other="package java.lang; public class String {}";
        let source="import java.lang.*; class Host {String text;}";
        let mut peer=crate::parser::parse_java_source(other);let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut peer.program,other),(&mut parsed.program,source)]).is_empty());
        assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==nominal("java.lang.String".into()))));
    }
    #[test]
    fn original_string_type_binding_headers_bounds_and_callable_scopes_are_distinct() {
        let source=r#"class Host {
            static class String {} static class Base<T> {} interface Fn<T> {}
            static class Native extends Base<java.lang.String> {}
            static class Source extends Base<String> {static class String {}}
            static class Impl implements Fn<String> {}
            static class Bounded<T extends String> {static class String {}}
            static class Binder<String> extends Base<String> {
                String field;
                <String> Binder(String value) {field=null;}
                <String extends java.lang.String> String pass(String value){return value;}
            }
            record Rec(String value) implements Fn<String> {static class String {}}
        }"#;
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let pending=bind_raw_units(&mut[(&mut parsed.program,source)]);assert!(pending.is_empty(),"{pending:?}");
        fn nested<'a>(root:&'a TypeDecl,name:&str)->&'a TypeDecl{root.members.iter().find_map(|member|match member{Member::Type(ty)if ty.name==name=>Some(ty),_=>None}).unwrap()}
        let host=&parsed.program.types[0];
        fn argument(header:&str)->JavaType{let JavaType::Named{args,..}=crate::parser::parse_hierarchy_type(header)else{panic!()};args[0].clone()}
        assert_eq!(argument(nested(host,"Native").extends.as_deref().unwrap()),nominal("java.lang.String".into()));
        assert_eq!(argument(nested(host,"Source").extends.as_deref().unwrap()),nominal("Host$String".into()));
        assert_eq!(argument(&nested(host,"Impl").implements[0]),nominal("Host$String".into()));
        assert_eq!(nested(host,"Bounded").type_param_bounds[0],Some(nominal("Host$String".into())));
        // Before binder normalization the text keeps the original spelling;
        // parsing that text without its lexical scope is not a binder query.
        assert_eq!(nested(host,"Binder").extends.as_deref(),Some("Base<String>"));
        let original_binder=nested(host,"Binder").clone();
        let rec=nested(host,"Rec");assert_eq!(argument(&rec.implements[0]),nominal("Host$String".into()));
        assert!(rec.members.iter().any(|member|matches!(member,Member::Field(field)if field.ty==nominal("Host$Rec$String".into()))));
        crate::prepare_program_after_parse(&mut parsed.program,source);
        // Public resolution constructs one catalogue from the real source
        // universe and reuses it for primary TYPE/schema normalization.
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        let resolved=crate::resolve::resolve_program_with_source_program_and_facts(
            &parsed.program,parsed.diagnostics,&parsed.program,&facts,
        );
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        fn binary<'a>(owner:&'a TypeDecl,name:&str)->Option<&'a TypeDecl>{
            if owner.source_names.as_ref().is_some_and(|names|names.binary==name){return Some(owner);}
            owner.members.iter().find_map(|member|match member{Member::Type(nested)=>binary(nested,name),_=>None})
        }
        let binder=resolved.program.types.iter().find_map(|owner|binary(owner,"Host$Binder")).unwrap();
        assert_eq!(binder.source_names,original_binder.source_names);
        assert_eq!(binder.span,original_binder.span);
        assert_ne!(binder.type_params[0],"String");
        assert_eq!(argument(binder.extends.as_deref().unwrap()),nominal(binder.type_params[0].clone()));
        assert!(binder.members.iter().any(|member|matches!(member,Member::Field(field)if field.name=="field"&&field.ty==nominal(binder.type_params[0].clone()))));
        let method=binder.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="pass"=>Some(method),_=>None}).unwrap();
        let original_method=original_binder.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="pass"=>Some(method),_=>None}).unwrap();
        assert_eq!(method.span,original_method.span);assert_eq!(method.original_type_context,original_method.original_type_context);
        assert_ne!(method.type_params[0],binder.type_params[0]);
        assert_eq!(method.return_type,nominal(method.type_params[0].clone()));assert_eq!(method.params[0].ty,method.return_type);assert_eq!(method.type_param_bounds[0],Some(nominal("java.lang.String".into())));
        let ctor=binder.members.iter().find_map(|member|match member{Member::Constructor(ctor)=>Some(ctor),_=>None}).unwrap();
        let original_ctor=original_binder.members.iter().find_map(|member|match member{Member::Constructor(ctor)=>Some(ctor),_=>None}).unwrap();
        assert_eq!(ctor.span,original_ctor.span);assert_eq!(ctor.original_type_context,original_ctor.original_type_context);
        assert_ne!(ctor.type_params[0],binder.type_params[0]);assert_ne!(ctor.type_params[0],method.type_params[0]);
        assert_eq!(ctor.params[0].ty,nominal(ctor.type_params[0].clone()));
        // Root's unchanged HeaderTokenProbe JVM oracle observes exactly
        // Pair<java.lang.String, java$lang$String> for these original scopes.
        let source="import java.lang.String; interface Pair<A,B>{} class java {static class lang {static class String{}}} class E implements Pair<String,java.lang.String>{}";
        let mut parsed=crate::parser::parse_java_source(source);
        let pending=bind_raw_units(&mut[(&mut parsed.program,source)]);assert!(pending.is_empty(),"{pending:?}");
        let JavaType::Named{args,..}=crate::parser::parse_hierarchy_type(&parsed.program.types.last().unwrap().implements[0])else{panic!()};
        assert_eq!(args,vec![nominal("java.lang.String".into()),nominal("java$lang$String".into())]);
        // Pure lexer direction control: replacements are output, never input
        // tokens. This does not mint a type/owner selection certificate.
        let mut reversed="Pair<String,java.lang.String>".to_string();
        rewrite_header_type_names(&mut reversed,&[("String",&nominal("Source$String".into())),("java.lang.String",&nominal("String".into()))]);
        assert_eq!(reversed,"Pair<Source$String,String>");
        let mut comments="Pair<String /* java.lang.String */, java.lang.String>".to_string();
        rewrite_header_type_names(&mut comments,&[("String",&JavaType::String),("java.lang.String",&nominal("java$lang$String".into()))]);
        assert_eq!(comments,"Pair<java.lang.String /* java.lang.String */, java$lang$String>");
        let source="class Base<T>{} class Host extends foreign.Parent {class Derived extends Base<String>{}}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty(),"unknown enclosing inherited member namespace cannot become native in a header-only demand");
    }
    #[test]
    fn original_string_type_binding_known_jdk_parent_preserves_exception_string() {
        for source in [
            "class E extends java.lang.Exception { E(String message){super(message);} String text; }",
            "class E extends Exception { E(String message){super(message);} String text; }",
            include_str!("../tests/fixtures/CliParseExceptionStringPreparationProbe.java"),
        ] {
            let mut parsed=crate::parser::parse_java_source(source);
            assert!(!parsed.diagnostics.has_errors());
            let pending=bind_raw_units(&mut[(&mut parsed.program,source)]);
            assert!(pending.is_empty(),"{pending:?}");
            let constructors=parsed.program.types[0].members.iter().filter_map(|member|match member{Member::Constructor(ctor)=>Some(ctor),_=>None}).collect::<Vec<_>>();
            assert!(constructors.iter().any(|ctor|ctor.params.iter().any(|param|param.ty==JavaType::String)));
            crate::prepare_program_after_parse(&mut parsed.program,source);
            assert!(parsed.program.types[0].members.iter().any(|member|matches!(member,Member::Constructor(ctor)if ctor.params.iter().any(|param|param.ty==JavaType::String))));
        }
        // A selected parsed replacement wins before the finite JDK inventory.
        let source="class Exception { static class String {} } class E extends Exception { String text; }";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let Member::Field(field)=&parsed.program.types[1].members[0] else{panic!()};
        assert_eq!(field.ty,nominal("Exception$String".into()));
        let parent="package java.lang; public class Exception {public static class String {}}";
        let child="package user; class E extends java.lang.Exception {String text;}";
        let mut parent_unit=crate::parser::parse_java_source(parent).program;
        let mut child_unit=crate::parser::parse_java_source(child).program;
        assert!(bind_raw_units(&mut[(&mut parent_unit,parent),(&mut child_unit,child)]).is_empty());
        let Member::Field(field)=&child_unit.types[0].members[0] else{panic!()};
        assert_eq!(field.ty,nominal("java.lang.Exception$String".into()));
        let source="import foreign.Parent; class E extends Parent { String text; }";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let Member::Field(field)=&parsed.program.types[0].members[0] else{panic!()};
        assert!(matches!(&field.ty,JavaType::Unknown(name)if name=="__PendingOriginalStringType"));
        assert!(crate::native_jdk_string::owner(&field.ty,&crate::effective_facts::EffectiveFacts::new(&crate::facts::FactSet::default())).is_none());
    }
    #[test]
    fn original_string_type_binding_source_binary_does_not_alias_jdk_import() {
        let source="import java.lang.String; class java {static class lang {static class String {int value;}}} class Use { java.lang.String source; String platform; }";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let Member::Field(source_field)=&parsed.program.types[1].members[0] else{panic!()};
        let Member::Field(platform)=&parsed.program.types[1].members[1] else{panic!()};
        assert_eq!(source_field.ty,nominal("java$lang$String".into()));
        assert_eq!(platform.ty,JavaType::String);
        let child="package p; class NativeUse {java.lang.String text;}";
        let mut parent=crate::parser::parse_java_source(source).program;
        let mut child_program=crate::parser::parse_java_source(child).program;
        let pending=bind_raw_units(&mut[(&mut parent,source),(&mut child_program,child)]);
        assert!(pending.is_empty(),"{pending:?}");
        let Member::Field(field)=&child_program.types[0].members[0] else{panic!()};
        assert_eq!(field.ty,nominal("java.lang.String".into()),"an unnamed-package source class cannot steal the qualified package owner from a named package");
        let mut merged=Program::default();
        crate::merge_program_context(&mut merged,crate::parser::parse_java_source(source).program);
        crate::merge_program_context(&mut merged,crate::parser::parse_java_source(child).program);
        let pending=bind_owned_raw_program(&mut merged);assert!(pending.is_empty(),"{pending:?}");
        let native=merged.types.iter().find(|ty|ty.source_names.as_ref().is_some_and(|names|names.canonical=="p.NativeUse")).unwrap();
        let Member::Field(field)=&native.members[0] else{panic!()};assert_eq!(field.ty,nominal("java.lang.String".into()));
        let resolved=crate::resolve::resolve_program(&merged,crate::diagnostics::DiagnosticBag::new());
        let native=resolved.program.types.iter().find(|ty|ty.source_names.as_ref().is_some_and(|names|names.canonical=="p.NativeUse")).unwrap();
        let Member::Field(field)=&native.members[0] else{panic!()};assert_eq!(field.ty,nominal("java.lang.String".into()));
        assert!(crate::native_jdk_string::owner(&field.ty,&crate::effective_facts::EffectiveFacts::new(&resolved.facts)).is_some());


        let facts=crate::facts::FactSet::default();let effective=crate::effective_facts::EffectiveFacts::new(&facts);
        assert!(crate::native_jdk_string::owner(&source_field.ty,&effective).is_none());
        assert!(crate::native_jdk_string::owner(&platform.ty,&effective).is_some());
    }
    #[test]
    fn original_string_type_binding_source_binary_capability_is_exact() {
        // Compiler-authority control, not a JVM-valid java.base replacement.
        let source="package java.lang; class String {int state;}";
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(resolved.facts.type_capability_overrides.iter().any(|capability|capability.type_name=="java.lang.String"&&capability.provenance==crate::facts::FactProvenance::ParsedSource));
        let qualified=nominal("java.lang.String".into());
        assert!(crate::native_jdk_string::owner(&qualified,&crate::effective_facts::EffectiveFacts::new(&resolved.facts)).is_none());
        // This valid source has the same canonical dots, but a distinct binary
        // SOURCE owner. Its alias cannot block the explicitly imported JDK.
        let source="import java.lang.String; class java {static class lang {static class String {int value;}}} class Use {java.lang.String source=new java.lang.String();String platform;}";
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.facts.type_capability_overrides.iter().any(|capability|capability.type_name=="java.lang.String"&&capability.provenance==crate::facts::FactProvenance::ParsedSource));
        fn binary_decl<'a>(types:&'a[TypeDecl])->&'a TypeDecl {
            for ty in types {
                if ty.source_names.as_ref().is_some_and(|n|n.binary=="java$lang$String"){return ty;}
                for member in &ty.members {if let Member::Type(child)=member {
                    if child.source_names.as_ref().is_some_and(|n|n.binary=="java$lang$String"){return child;}
                    if child.members.iter().any(|member|matches!(member,Member::Type(grand)if grand.source_names.as_ref().is_some_and(|n|n.binary=="java$lang$String"))){return binary_decl(std::slice::from_ref(child));}
                }}
            }
            panic!("missing actual binary source declaration")
        }
        assert_eq!(binary_decl(&resolved.program.types).name,"java$lang$String");
        let aliases=crate::resolve::source_type_identity_aliases(&resolved.program);
        assert!(!aliases.aliases.contains_key("java.lang.String"));
        assert_eq!(aliases.aliases.get("java$lang$String"),Some(&Some("java$lang$String".into())));
        let use_ty=resolved.program.types.iter().find(|ty|ty.name=="Use").unwrap();
        let Member::Field(source_field)=&use_ty.members[0] else{panic!()};
        assert_eq!(source_field.ty,nominal("java$lang$String".into()));
        let Some(Expr::New{resolved:Some(birth),..})=&source_field.initializer else{panic!("{:?}",source_field.initializer)};
        assert_eq!(birth.declaring_type,"java$lang$String");
        assert!(crate::native_jdk_string::owner(&qualified,&crate::effective_facts::EffectiveFacts::new(&resolved.facts)).is_some());
        assert!(crate::native_jdk_string::owner(&JavaType::String,&crate::effective_facts::EffectiveFacts::new(&resolved.facts)).is_some());
    }
    #[test]
    fn original_string_type_binding_inherited_member_precedes_outer_binder() {
        let source="class Base {public static class String {}} class Outer<String> { class Inner extends Base {String value; <String> String own(String x){return x;}} class Own<String> extends Base {String value;} }";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let outer=&parsed.program.types[1];
        let Member::Type(inner)=&outer.members[0] else{panic!()};
        let Member::Field(value)=&inner.members[0] else{panic!()};
        assert_eq!(value.ty,nominal("Base$String".into()));
        let Member::Method(method)=&inner.members[1] else{panic!()};
        assert_eq!(method.return_type,nominal("String".into()));
        let Member::Type(own)=&outer.members[1] else{panic!()};
        let Member::Field(value)=&own.members[0] else{panic!()};
        assert_eq!(value.ty,nominal("String".into()));
    }
    #[test]
    fn original_string_type_binding_precedes_binder_alpha_renaming() {
        let source = "class Host<String> { String field; java.lang.String nativeValue; <String> String pass(String x){ return x; } }";
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut [(&mut parsed.program, source)]).is_empty());
        let Member::Field(field) = &parsed.program.types[0].members[0] else {
            panic!()
        };
        assert_eq!(
            field.ty,
            nominal(parsed.program.types[0].type_params[0].clone())
        );
        let Member::Method(method) = &parsed.program.types[0].members[2] else {
            panic!()
        };
        assert_eq!(method.return_type, nominal(method.type_params[0].clone()));
        let Member::Field(native) = &parsed.program.types[0].members[1] else {
            panic!()
        };
        assert_eq!(native.ty, nominal("java.lang.String".into()));
    }
    #[test]
    fn original_string_type_binding_pending_stops_public_emission() {
        let source="import foreign.Parent; class E extends Parent { String text; String copy(){return new String();} }";
        let translated=crate::translate_source(source);
        assert!(translated.diagnostics.has_errors());
        assert!(translated.rust.is_empty());
        let translated=crate::translate_source_with_context_sources(source,&[],&crate::facts::FactSet::default());
        assert!(translated.diagnostics.has_errors());assert!(translated.rust.is_empty());
        let sources=[crate::BatchSource::new("E.java",source)];
        let batch=crate::translate_batch_sources_with_context_sources_and_summary_sources(&sources,&[],&[],false,&crate::facts::FactSet::default());
        assert_eq!(batch.len(),1);assert!(batch[0].diagnostics().has_errors());assert!(batch[0].rust().is_empty());
        let parsed=crate::parser::parse_java_source(source);
        let lowered=crate::lower::lower_program_with_facts(&parsed.program,parsed.diagnostics,&crate::facts::FactSet::default());
        assert!(lowered.diagnostics().has_errors());assert!(lowered.file().items.is_empty());
    }
    #[test]
    fn original_string_type_binding_pending_qualifier_cannot_fall_back_native() {
        let source="import foreign.Parent; class E extends Parent {Object text(){return String.valueOf(1);}}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let translated=crate::translate_source(source);
        assert!(translated.diagnostics.has_errors());assert!(translated.rust.is_empty());
        for source in [
            "class java {static class lang {static class String {static Object valueOf(int x){return null;}}}} class E {Object text(){return java.lang.String.valueOf(1);}}",
            "interface F {Object apply(int x);} class java {static class lang {static class String {static Object valueOf(int x){return null;}}}} class E {F reference(){return java.lang.String::valueOf;}}",
        ] {
            let mut parsed=crate::parser::parse_java_source(source);
            assert!(!bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty(),"a TYPE namespace receipt alone is not a source member/value invocation proof");
        }
        // A parameter is a VALUE, even when its spelling matches the type.
        let source="import foreign.Parent; class E extends Parent {Object text(Object String){return String.toString();}}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        // The ordinary root without an unknown parent remains eligible.
        let source="class E {Object text(){return String.valueOf(1);}}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
    }
    #[test]
    fn original_string_type_binding_corrects_overload_keys_and_replays_original_ids() {
        let source=include_str!("../tests/fixtures/StringOverloadBindingProbe.java");
        let mut parsed=crate::parser::parse_java_source(source);
        let original=parsed.program.clone();
        fn keys(program:&Program)->Vec<crate::java_signature::JavaCallableKey>{
            let ty=&program.types[0];ty.members.iter().filter_map(|member|match member{Member::Method(method)if method.name=="select"=>Some(crate::java_signature::JavaCallableKey::source_method_in_program(program,ty,method)),_=>None}).collect()
        }
        let raw=keys(&original);assert_eq!(raw.len(),2);assert_eq!(raw[0],raw[1],"measured raw parser conflation is repaired before symbols");
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        let interpreted=keys(&parsed.program);assert_ne!(interpreted[0],interpreted[1]);
        assert_eq!(original.types[0].source_names,parsed.program.types[0].source_names);
        for (before,after) in original.types[0].members.iter().zip(&parsed.program.types[0].members) {
            if let (Member::Method(before),Member::Method(after))=(before,after) {
                assert_eq!(before.name,after.name);assert_eq!(before.type_params,after.type_params);
                assert_eq!(before.original_type_context,after.original_type_context);
            }
        }
        let mut replay=crate::parser::parse_java_source(source).program;
        assert!(bind_raw_units(&mut[(&mut replay,source)]).is_empty());assert_eq!(keys(&replay),interpreted);
        crate::prepare_program_after_parse(&mut parsed.program,source);
        let generic=parsed.program.types[0].members.iter().find_map(|member|match member{Member::Method(method)if method.name=="generic"=>Some(method),_=>None}).unwrap();
        let bounds=generic.type_params.iter().enumerate().map(|(i,name)|(name.clone(),generic.type_param_bounds.get(i).cloned().flatten().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]}))).collect();
        assert_eq!(crate::java_signature::erased_type_name_with_bounds(&generic.params[0].ty,&bounds),"java.lang.Object");
    }
    #[test]
    fn original_string_type_binding_raw_frame_requires_replanning() {
        let source="class Host {static class String {} String field;}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(raw_type_interpretation_requires_replanning(&parsed.program).is_some());
        assert!(bind_raw_units(&mut[(&mut parsed.program,source)]).is_empty());
        assert!(raw_type_interpretation_requires_replanning(&parsed.program).is_none());
        let source="class Host {String field;java.lang.String qualified;}";
        let parsed=crate::parser::parse_java_source(source);
        assert!(raw_type_interpretation_requires_replanning(&parsed.program).is_none());
    }
    #[test]
    fn original_string_type_binding_stale_peer_taints_entire_census() {
        let first="class A {String text;}";let second="class B {String text;}";
        let mut a=crate::parser::parse_java_source(first).program;
        let mut b=crate::parser::parse_java_source(second).program;b.types[0].name="Changed".into();
        assert!(!bind_raw_units(&mut[(&mut a,first),(&mut b,second)]).is_empty());
        for program in [&a,&b] {let Member::Field(field)=&program.types[0].members[0] else{panic!()};assert!(matches!(&field.ty,JavaType::Unknown(name)if name=="__PendingOriginalStringType"));}
    }
    #[test]
    fn original_string_type_binding_does_not_rebind_stale_tree() {
        let source = "class Host { static class String {} String field; }";
        let mut parsed = crate::parser::parse_java_source(source);
        parsed.program.types[0].name = "Changed".into();
        let before = parsed.program.clone();
        assert!(!bind_raw_units(&mut [(&mut parsed.program, source)]).is_empty());
        assert_eq!(parsed.program.types[0].name, before.types[0].name);
        let Member::Field(field) = &parsed.program.types[0].members[1] else {
            panic!()
        };
        assert!(
            crate::native_jdk_string::owner(
                &field.ty,
                &crate::effective_facts::EffectiveFacts::new(&crate::facts::FactSet::default())
            )
            .is_none()
        );
    }
}

/// A supplied signature/representation frame cannot be reused over an exact
/// raw original that still needs semantic String TYPE interpretation. This is
/// a refusal gate only; a None result is NOT a general prepared-frame receipt.
pub(crate) fn raw_type_interpretation_requires_replanning(program:&Program)->Option<String> {
    let source=program.types.first()?.source_names.as_ref()?.original_declaration.as_ref()?.original_source_arc();
    if crate::parser::parse_exact_original(&source, program).is_none(){return None;}
    let mut interpreted=program.clone();
    let pending=bind_raw_units(&mut[(&mut interpreted,&source)]);
    if !pending.is_empty(){return Some(format!("original String TYPE scope is Pending: {}",pending.join("; ")));}
    (interpreted!=*program).then(||"original String TYPE interpretation must precede supplied representations/signatures".into())
}

/// Compatibility resolver entry: source-snapshot ownership is checked before
/// binding; a merged/prepared program is not silently treated as an original.
pub(crate) fn bind_owned_raw_program(program: &mut Program) -> Vec<String> {
    let source = program.types.iter().find_map(|ty| {
        ty.source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            .map(|origin| origin.original_source_arc().clone())
    });
    let Some(source) = source else {
        return Vec::new();
    };
    if crate::parser::parse_exact_original(&source, program).is_none() {
        return bind_exact_raw_merged_program(program).unwrap_or_default();
    }
    let pending = bind_raw_units(&mut [(program, &source)]);
    if pending.is_empty() {
        crate::prepare_program_after_parse(program, &source);
    }
    pending
}

// Compatibility for a complete raw merge with uniquely retained original
// roots. Resolved/prepared/partial trees do not gain a receipt from a miss.
// Each original import/package frame is interpreted before rebuilding symbols;
// aggregate merged imports never participate in TYPE namespace selection.
/// Exact complete raw unit images only. Reconstruct the requested namespace
/// using one genuine parser policy per source, never stripped/hybrid metadata.
pub(crate) fn exact_raw_unit_images(program:&Program,merge:PreparedNamespaceMerge)->Option<Vec<(std::sync::Arc<str>,Program)>> {
    // The genuine merge can qualify only a colliding top-level wire name.
    // Ignore that one field while recovering raw images; the exact complete
    // merge replay below still authenticates whether/how it was renamed.
    fn raw_root_matches(declared:&TypeDecl,current:&TypeDecl)->bool {
        if declared.name==current.name{return exact_type_image(declared,current);}
        let mut candidate=declared.clone();candidate.name=current.name.clone();
        exact_type_image(&candidate,current)
    }
    let mut units=Vec::<(std::sync::Arc<str>,Program)>::new();
    for current in &program.types {
        let origin=current.source_names.as_ref()?.original_declaration.as_ref()?;
        let source=origin.original_source_arc();
        let index=if let Some(index)=units.iter().position(|(old,_)|old.as_ref()==source.as_ref()){index}else{
            // Select a complete independently parsed image using every current
            // root from this source. A field-only first root may itself be
            // indistinguishable; another root must not silently choose policy.
            let matches_source_roots = |parsed: &crate::parser::ParsedProgram| {
                !parsed.diagnostics.has_errors() && program.types.iter().filter(|ty| {
                    ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())
                        .is_some_and(|id|id.original_source_arc().as_ref()==source.as_ref())
                }).all(|current| {
                    let id=current.source_names.as_ref().and_then(|names|names.original_declaration.as_ref());
                    let mut roots=parsed.program.types.iter().filter(|declared|declared.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())==id);
                    roots.next().is_some_and(|declared|raw_root_matches(declared,current)) && roots.next().is_none()
                })
            };
            let native=crate::parser::parse_java_source(&source);
            let parsed=if matches_source_roots(&native){native}else{
                let jvm=crate::parser::parse_java_source_for_jvm(&source);
                if !matches_source_roots(&jvm){return None;}
                jvm
            };
            units.push((source,parsed.program));units.len()-1
        };
        let candidates=units[index].1.types.iter().filter(|declared|declared.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())==Some(origin)).collect::<Vec<_>>();
        if candidates.len()!=1 || !raw_root_matches(candidates[0],current){return None;}
    }
    let mut expected=match merge { PreparedNamespaceMerge::Empty=>Program::default(), PreparedNamespaceMerge::PrimaryInput=>units.first()?.1.clone() };
    let skip=usize::from(matches!(merge,PreparedNamespaceMerge::PrimaryInput));
    for (_,unit) in units.iter().skip(skip) {crate::merge_program_context(&mut expected,unit.clone());}
    if !exact_program_image(&expected,program){return None;}
    Some(units)
}

#[cfg(test)]
#[path = "original_raw_merge_tests.rs"]
mod raw_merge_image_contracts;

fn bind_exact_raw_merged_program(program:&mut Program)->Option<Vec<String>> {
    let mut units=exact_raw_unit_images(program,PreparedNamespaceMerge::Empty)?;
    if units.len()<2{return None;}
    let pending={
        let mut borrowed=units.iter_mut().map(|(source,unit)|(unit,&**source)).collect::<Vec<_>>();
        bind_raw_units(&mut borrowed)
    };
    for (source,unit) in &mut units {
        if pending.is_empty(){crate::prepare_program_after_parse(unit,source);}
    }
    *program=Program::default();
    for (_,unit) in units {crate::merge_program_context(program,unit);}
    Some(pending)
}

// Header strings retain their original TYPE tokens. Replacing only the bare
// token avoids reparsing java.lang.String through the legacy scalar alias.
fn bind_header_string(text: &mut String, selected: &JavaType) -> bool {
    rewrite_header_type_name(text, "String", selected)
}
fn bind_header_qualified_string(text: &mut String, selected: &JavaType) -> bool {
    rewrite_header_type_name(text, "java.lang.String", selected)
}
fn header_has_qualified_string(text: &str) -> bool {
    let mut probe = text.to_string();
    bind_header_qualified_string(
        &mut probe,
        &nominal("__OriginalQualifiedStringProbe".into()),
    )
}
// Header TYPE text has no value-name ambiguity. Read complete identifier
// paths, retaining quoted/comment contents and avoiding suffix matches.
fn rewrite_header_type_name(text: &mut String, written: &str, selected: &JavaType) -> bool {
    rewrite_header_type_names(text,&[(written,selected)])
}
fn rewrite_header_type_names(text:&mut String,selections:&[(&str,&JavaType)])->bool {
    let mut out = String::new();
    let mut i = 0;
    let mut changed = false;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with("/*") {
            let end = rest.find("*/").map(|n| i + n + 2).unwrap_or(text.len());
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        if rest.starts_with("//") {
            let end = rest.find('\n').map(|n| i + n).unwrap_or(text.len());
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        let ch = rest.chars().next().unwrap();
        if ch == '"' || ch == '\'' {
            let start = i;
            i += ch.len_utf8();
            let mut escaped = false;
            while i < text.len() {
                let next = text[i..].chars().next().unwrap();
                i += next.len_utf8();
                if escaped {
                    escaped = false;
                } else if next == '\\' {
                    escaped = true;
                } else if next == ch {
                    break;
                }
            }
            out.push_str(&text[start..i]);
            continue;
        }
        if ch.is_alphabetic() || ch == '_' || ch == '$' {
            let start = i;
            let mut path = String::new();
            loop {
                while i < text.len() {
                    let next = text[i..].chars().next().unwrap();
                    if next.is_alphanumeric() || next == '_' || next == '$' {
                        path.push(next);
                        i += next.len_utf8();
                    } else {
                        break;
                    }
                }
                let last = i;
                while i < text.len() && text[i..].chars().next().unwrap().is_whitespace() {
                    i += text[i..].chars().next().unwrap().len_utf8();
                }
                if text[i..].starts_with('.') {
                    let dot = i;
                    i += 1;
                    while i < text.len() && text[i..].chars().next().unwrap().is_whitespace() {
                        i += text[i..].chars().next().unwrap().len_utf8();
                    }
                    if i < text.len()
                        && text[i..]
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
                    {
                        path.push('.');
                        continue;
                    }
                    i = dot;
                } else {
                    i = last;
                }
                break;
            }
            let preceded_by_dot =
                text[..start].chars().rev().find(|c| !c.is_whitespace()) == Some('.');
            if !preceded_by_dot && let Some((_,selected))=selections.iter().find(|(written,_)|path==*written) {
                out.push_str(&crate::java_type_substitution::java_type_text(selected));
                changed = true;
            } else {
                out.push_str(&text[start..i]);
            }
        } else {
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    if changed {
        *text = out;
    }
    changed
}

fn declaration_has_string(ty: &TypeDecl) -> bool {
    ty.members.iter().any(|member| match member {
        Member::Type(child) => declaration_has_string(child),
        _ => member_has_string(member) || member_has_qualified_string(member),
    }) || ty.type_param_bounds.iter().flatten().any(|bound| {
        let mut copy = bound.clone();
        crate::java_type_substitution::bind_original_string_type(
            &mut copy,
            &nominal("__OriginalStringBindingProbe".into()),
        );
        &copy != bound
    })
}
fn block_has_local_scope(block: &Block) -> bool {
    let mut pending = false;
    crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| {
        if let Stmt::LocalType(ty) = stmt {
            pending |= declaration_has_string(ty);
        }
    });
    pending
}
fn unbound_nested_scope(member: &Member) -> bool {
    unbound_nested_scope_except(member, &[])
}
fn unbound_nested_scope_except(member: &Member, completed: &[OriginalAnonymousClassId]) -> bool {
    let mut pending = false;
    let mut expression = |expr: &Expr| match expr {
        Expr::New {
            origin, body: Some(body), ..
        } => {
            if origin.anonymous_class().is_some_and(|id| completed.contains(id)) { return; }
            pending |= body.iter().any(|member| match member {
                Member::Type(ty) => declaration_has_string(ty),
                _ => member_has_string(member) || member_has_qualified_string(member),
            })
        }
        Expr::Lambda {
            body: LambdaBody::Block(body),
            ..
        } => pending |= block_has_local_scope(body),
        _ => {}
    };
    match member {
        Member::Field(field) => {
            if let Some(value) = &field.initializer {
                crate::semantic_analysis::walk_expr(value, &mut expression);
            }
        }
        Member::Method(method) => {
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut expression);
                pending |= block_has_local_scope(body);
            }
        }
        Member::Constructor(ctor) => {
            if let Some(body) = &ctor.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut expression);
                pending |= block_has_local_scope(body);
            }
        }
        _ => {}
    }
    pending
}

fn declaration_header_demand(ty: &TypeDecl) -> bool {
    let replacement = nominal("__OriginalStringBindingProbe".into());
    ty.extends
        .iter()
        .chain(&ty.implements)
        .chain(&ty.permits)
        .any(|header| {
            let mut copy = header.clone();
            bind_header_string(&mut copy, &replacement)
        })
        || ty.type_param_bounds.iter().flatten().any(|bound| {
            let mut copy = bound.clone();
            crate::java_type_substitution::bind_original_string_type(&mut copy, &replacement);
            &copy != bound
        })
}

/// Positive completion of one exact original-unit TYPE interpretation. This
/// token is minted only by successful raw-census binding, not by source names,
/// a canonical-mode boolean, or a rendered Rust type.
#[derive(Debug)]
pub(crate) struct OriginalTypeCensusReceipt {
    frames: Vec<OriginalTypeUnitFrame>,
    // Independent declaration metadata, captured before TYPE binding. Missing
    // or unsupported joins remain explicit; they never imply Runtime fields.
    source_constants: Option<Result<std::sync::Arc<crate::original_java_authority::VerifiedSourceConstantCensus>, String>>,
    // Captured only from whole exact raw parser images before binding. These
    // policies carry no TYPE/body permission and cannot be supplied by a caller.
    raw_value_origin_policies: Vec<(String, bool)>,
    // Available only between successful binding and preparation publication.
    // Adjacent original-authority catalogues must independently prove their
    // own identities; equality here grants no anonymous/body permission.
    bound_units: Option<Vec<(Program, String)>>,
    hierarchy_owners: Option<std::sync::Arc<crate::original_java_authority::VerifiedOriginalHierarchyOwners>>,
    // Declaration owners selected while every unit still has raw headers.
    // These are not instantiated parent/item/body/backend certificates.
    parent_owners: Vec<OriginalParentDeclarationOwner>,
    // General javac-selected superclass roots; distinct from Spliterator binding.
    extends_owners: Vec<OriginalSelectedExtendsOwner>,
    class_literals: Option<Vec<PreparedClassLiteralIdentity>>,
    constructor_selections: Option<crate::original_java_authority::PreparedOriginalConstructorSelections>,
    method_selections: Option<crate::original_java_authority::PreparedOriginalMethodSelections>,
    field_selections: Option<crate::original_java_authority::PreparedOriginalFieldSelections>,
    member_type_transports: Option<member_type_transport::MemberTypeTransports>,
}

/// A captured original TYPE identity and the exact compiler-published operand
/// schema. It grants neither class loading nor allocation/body authority.
#[derive(Debug)]
pub(crate) struct PreparedClassLiteralIdentity {
    site: crate::original_java_authority::OriginalExecutableTypeSiteId,
    selected: Option<(OriginalJavaTypeSelection, String)>,
    prepared_type: Option<JavaType>,
}
impl PreparedClassLiteralIdentity {
    pub(crate) fn selected(&self) -> Option<&OriginalJavaTypeSelection> {
        self.selected.as_ref().map(|(selected, _)| selected)
    }
    pub(crate) fn erasure_descriptor(&self) -> Option<&str> {
        self.selected.as_ref().map(|(_, descriptor)| descriptor.as_str())
    }
    pub(crate) fn java_binary_name(&self) -> Result<String, String> {
        use OriginalJavaTypeSelection as T;
        let (selected, descriptor) = self.selected.as_ref()
            .ok_or("owned class literal lacks an observed original TYPE selection")?;
        fn identity(ty: &T) -> Result<(String, String), String> {
            Ok(match ty {
                T::Declared { binary_name, .. } =>
                    (binary_name.clone(), format!("L{};", binary_name.replace('.', "/"))),
                T::Array(element) => {
                    let (_, component) = identity(element)?;
                    let descriptor = format!("[{component}");
                    (descriptor.replace('/', "."), descriptor)
                }
                T::Primitive(name) => {
                    let code = match name.as_str() {
                        "boolean" => "Z", "byte" => "B", "short" => "S", "char" => "C",
                        "int" => "I", "long" => "J", "float" => "F", "double" => "D",
                        _ => return Err("unproved class literal primitive selection".into()),
                    };
                    (name.clone(), code.into())
                }
                T::Void => ("void".into(), "V".into()),
                T::TypeVariable { .. } | T::Wildcard { .. } =>
                    return Err("class literal TYPE selection is not a reifiable class identity".into()),
            })
        }
        let (name, expected) = identity(selected)?;
        if &expected != descriptor {
            return Err("owned class literal TYPE graph/descriptor mismatch".into());
        }
        Ok(name)
    }
}
#[derive(Debug)]
struct OriginalSelectedExtendsOwner {
    names: SourceTypeNames,
    parent_count: usize,
    forwards_interface_binder: bool,
    string_argument: bool,
    // None is a captured decline, never permission to re-infer a leaf name.
    selected: Option<crate::original_java_authority::OriginalHierarchySelectedOwner>,
}

fn capture_raw_selected_extends_owners(
    units: &[(&mut Program, &str)],
    owners: Option<&std::sync::Arc<crate::original_java_authority::VerifiedOriginalHierarchyOwners>>,
) -> Vec<OriginalSelectedExtendsOwner> {
    use crate::original_java_authority::OriginalHierarchyRelation;
    let inputs = units.iter().map(|(unit, _)| (**unit).clone()).collect::<Vec<_>>();
    let scope = owners.and_then(|owners| owners.prepare_captured_units(&inputs));
    fn visit(unit: &Program, ty: &TypeDecl,
        scope: Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>,
        out: &mut Vec<OriginalSelectedExtendsOwner>) {
        let parent = ty.extends.as_ref().or_else(|| {
            (ty.kind == TypeKind::Interface && ty.implements.len() == 1)
                .then(|| &ty.implements[0])
        });
        if matches!(ty.kind, TypeKind::Class | TypeKind::Interface)
            && let Some(written) = parent
            && let Some(names) = &ty.source_names
        {
            let parent_count = ty.extends.iter().chain(&ty.implements).count();
            let written = crate::parser::parse_hierarchy_type(written);
            let forwards_interface_binder = ty.kind == TypeKind::Interface
                && parent_count == 1
                && ty.type_params.len() == 1
                && matches!(&written, JavaType::Named { args, .. }
                    if matches!(args.as_slice(), [JavaType::Named { name, args }]
                        if name == &ty.type_params[0] && args.is_empty()));
            if ty.kind == TypeKind::Class || forwards_interface_binder {
                let selected = scope.and_then(|scope| scope.selected_owner(unit, ty,
                    OriginalHierarchyRelation::Extends, 0, &written)).cloned();
                let string_argument = scope.is_some_and(|scope| scope.selected_string_super_argument(unit, ty, &written));
                out.push(OriginalSelectedExtendsOwner { names: names.clone(),
                    parent_count, forwards_interface_binder, string_argument, selected });
            }
        }
        for member in &ty.members { if let Member::Type(child) = member { visit(unit, child, scope, out); } }
    }
    let mut out = Vec::new();
    for unit in &inputs { for ty in &unit.types { visit(unit, ty, scope.as_ref(), &mut out); } }
    out
}

#[derive(Debug)]
struct OriginalParentDeclarationOwner {
    names: SourceTypeNames,
    position: usize,
    parent_count: usize,
    owner: crate::instantiated_native_ancestry::BoundOwner,
    authenticated_arguments: Option<Vec<crate::instantiated_native_ancestry::BoundType>>,
}
fn capture_raw_parent_declaration_owners(
    units: &[(&mut Program,&str)],
    hierarchy_owners: Option<&std::sync::Arc<crate::original_java_authority::VerifiedOriginalHierarchyOwners>>,
)->Vec<OriginalParentDeclarationOwner> {
    use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType};
    use crate::original_java_authority::{
        OriginalHierarchyRelation, OriginalHierarchySelectedOwner, PreparedOriginalHierarchyOwners,
    };
    let refs=units.iter().map(|(unit,_)|&**unit).collect::<Vec<_>>();
    let captured=hierarchy_owners.map(|_|refs.iter().map(|unit|(**unit).clone()).collect::<Vec<_>>());
    let scope=hierarchy_owners.zip(captured.as_ref()).and_then(|(owners,inputs)|owners.prepare_captured_units(inputs));
    let (hierarchy,_)=BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,scope.as_ref());
    fn collect(unit:&Program,ty:&TypeDecl,hierarchy:&BoundHierarchy,authority:Option<&PreparedOriginalHierarchyOwners>,
        records:&mut Vec<OriginalParentDeclarationOwner>) {
        if let Some(names)=ty.source_names.as_ref().filter(|names|names.original_declaration.is_some()) {
            let count=ty.extends.iter().chain(&ty.implements).count();
            for (position, written) in ty.extends.iter().chain(&ty.implements).enumerate() {
                let bound = hierarchy.original_parent_binding(unit, &names.canonical, position);
                let written = crate::parser::parse_hierarchy_type(written);
                let selected_owner = match &written {
                    JavaType::Named { name, args } => match (name.as_str(), args.len()) {
                        ("Iterator" | "java.util.Iterator", 1) => Some("java.util.Iterator"),
                        ("Iterable" | "java.lang.Iterable", 1) => Some("java.lang.Iterable"),
                        ("Comparable" | "java.lang.Comparable", 1) => Some("java.lang.Comparable"),
                        ("Closeable" | "java.io.Closeable", 0) => Some("java.io.Closeable"),
                        _ => None,
                    },
                    _ => None,
                };
                // A direct owner receipt is still valid when a sibling parent
                // prevents the catalog from proving closed ancestry. It can
                // also supply the exact owner of an opaque short name.
                let attributed = authority.zip(selected_owner).and_then(|(authority, expected)| {
                    let (relation, ordinal) = if ty.kind == TypeKind::Interface
                        || (ty.extends.is_some() && position == 0)
                    {
                        (OriginalHierarchyRelation::Extends, position)
                    } else {
                        (OriginalHierarchyRelation::Implements, position - usize::from(ty.extends.is_some()))
                    };
                    match authority.selected_owner(unit, ty, relation, ordinal, &written)? {
                        OriginalHierarchySelectedOwner::Class { canonical, binary, module }
                            if canonical == expected && binary == canonical && module == "java.base" =>
                            Some(BoundOwner::External(canonical.clone())),
                        _ => None,
                    }
                });
                if let Some(owner) = attributed {
                    let authenticated_arguments = match bound {
                        Ok(BoundType::Named { owner: bound_owner, args }) if bound_owner == owner => Some(args),
                        _ => None,
                    };
                    records.push(OriginalParentDeclarationOwner {
                        names: names.clone(), position, parent_count: count, owner, authenticated_arguments,
                    });
                } else if let Ok(BoundType::Named{owner,args})=bound {
                    records.push(OriginalParentDeclarationOwner{names:names.clone(),position,parent_count:count,owner,
                        authenticated_arguments:authority.is_some().then_some(args)});
                }
            }
        }
        for member in &ty.members {if let Member::Type(child)=member {collect(unit,child,hierarchy,authority,records);}}
    }
    let mut records=Vec::new();
    for unit in refs {for ty in &unit.types {collect(unit,ty,&hierarchy,scope.as_ref(),&mut records);}}
    records
}

#[derive(Debug, Clone)]
struct OriginalTypeUnitFrame {
    package: Option<String>,
    imports: Vec<ImportDecl>,
    named_roots: Vec<crate::original_java_authority::OriginalDeclarationId>,
    anonymous: Vec<crate::original_java_authority::OriginalAnonymousClassId>,
}

/// Compiler-published exact resolver inputs after the controlled preparation
/// phase. This preserves already-proved TYPE interpretation only; it is not a
/// source-emission, native backend, body/copy, or callable-ABI certificate.
#[derive(Debug)]
pub(crate) struct PreparedOriginalTypeUnits {
    _census: OriginalTypeCensusReceipt,
    namespace: Program,
    inputs: Vec<Program>,
    // Actual resolver-owned spelling changes, not mutable prepared snapshots.
    // One exact schema per original site; conflicting publications fail closed.
    resolved_class_literal_types: std::sync::Mutex<Vec<(
        crate::original_java_authority::OriginalExecutableTypeSiteId, JavaType,
    )>>,
    resolved_constructor_programs: std::sync::Mutex<Vec<(usize, std::sync::Arc<Program>)>>,
}
pub(crate) type PreparedOriginalTypeReplay = std::sync::Arc<PreparedOriginalTypeUnits>;

#[path = "original_constructor_body_proof.rs"]
mod constructor_body_proof;
pub(crate) use constructor_body_proof::{PreparedConstructorBodyScope, PreparedCurrentConstructorSelection, PreparedCurrentFieldSelection, PreparedCurrentMethodSelection};

/// A borrowed original-unit baseline, not permission to execute or emit the
/// saved method. Current body, hierarchy and physical schema checks remain
/// obligations of each replay consumer.
pub(crate) struct PreparedOriginalMethod<'a> {
    pub(crate) unit: &'a Program,
    pub(crate) owner: &'a TypeDecl,
    pub(crate) method: &'a MethodDecl,
}
impl PreparedOriginalTypeUnits {
    /// Original METHOD declaration/access metadata only; no current-body,
    /// effects, native provider or executable ABI permission is implied.
    pub(crate) fn method_selections(&self) -> Option<&crate::original_java_authority::PreparedOriginalMethodSelections> {
        self._census.method_selections.as_ref()
    }
    /// Original FIELD declaration/qualifier metadata only; current executable
    /// context and native implementation permission are independent joins.
    pub(crate) fn field_selections(&self) -> Option<&crate::original_java_authority::PreparedOriginalFieldSelections> {
        self._census.field_selections.as_ref()
    }
    /// Original declaration/access metadata only. Consumers must separately
    /// validate the current body, constructor effects and native implementation.
    pub(crate) fn constructor_selections(&self) -> Option<&crate::original_java_authority::PreparedOriginalConstructorSelections> {
        self._census.constructor_selections.as_ref()
    }
    pub(crate) fn has_owned_source_constant_authority(&self) -> bool {
        self._census.source_constants.is_some()
    }
    pub(crate) fn source_constants(&self) -> Result<&std::sync::Arc<crate::original_java_authority::VerifiedSourceConstantCensus>, String> {
        self._census.source_constants()
    }
    pub(crate) fn has_owned_class_literal_authority(&self) -> bool {
        self._census.class_literals.is_some()
    }
    pub(crate) fn namespace(&self) -> &Program { &self.namespace }
    pub(crate) fn units(&self) -> &[Program] { &self.inputs }
    pub(crate) fn raw_value_origin_policies(&self) -> &[(String, bool)] { &self._census.raw_value_origin_policies }
    pub(crate) fn class_literal_identity(
        &self,
        ty: &JavaType,
        origin: &crate::original_java_authority::ClassLiteralExprOrigin,
        context: &crate::original_java_authority::OriginalExecutableContext,
    ) -> Result<Option<&PreparedClassLiteralIdentity>, String> {
        let Some(rows) = &self._census.class_literals else { return Ok(None); };
        let site = origin.original_site()
            .ok_or("owned class literal has a tainted or missing original site")?;
        if site.executable_context() != context {
            return Err("owned class literal moved to another executable context".into());
        }
        let mut matches = rows.iter().filter(|row| &row.site == site);
        let row = matches.next().ok_or("owned class literal is outside the validated TYPE census")?;
        let resolved = self.resolved_class_literal_types.lock()
            .map_err(|_| "owned class literal resolver schema publication is poisoned")?;
        let expected = resolved.iter().find(|(selected, _)| selected == site)
            .map(|(_, ty)| ty).or(row.prepared_type.as_ref());
        if matches.next().is_some() || expected != Some(ty) {
            return Err("owned class literal does not match its published TYPE schema".into());
        }
        row.java_binary_name()?;
        Ok(Some(row))
    }
    /// Retain only the literal schemas produced by the actual known resolver.
    /// The permit cannot be constructed outside that resolver entry, and this
    /// independently rechecks its original prepared input before publication.
    pub(crate) fn publish_resolved_class_literal_schemas(
        &self,
        permit: crate::resolve::ResolvedClassLiteralPublication<'_>,
    ) -> Result<(), String> {
        if !self.contains_exact_input(permit.input()) {
            return Err("literal resolver publication input differs from prepared frame".into());
        }
        let Some(rows) = &self._census.class_literals else { return Ok(()); };
        let mut updates = Vec::new();
        let mut failure = None;
        crate::semantic_analysis::walk_program_exprs(permit.resolved(), &mut |expr| {
            let Expr::ClassLiteral(ty, origin) = expr else { return; };
            let Some(site) = origin.original_site() else { return; };
            let mut found = rows.iter().filter(|row| &row.site == site);
            let Some(row) = found.next() else {
                failure = Some("resolved class literal is outside the original TYPE census".to_owned());
                return;
            };
            if found.next().is_some() || row.prepared_type.is_none() {
                failure = Some("resolved class literal lacks one published prepared schema".to_owned());
                return;
            }
            if let Some((_, previous)) = updates.iter().find(|(selected, _)| selected == site) {
                if previous != ty {
                    failure = Some("resolved class literal site has conflicting current schemas".to_owned());
                }
            } else { updates.push((site.clone(), ty.clone())); }
        });
        if let Some(reason) = failure { return Err(reason); }
        let mut published = self.resolved_class_literal_types.lock()
            .map_err(|_| "owned class literal resolver schema publication is poisoned")?;
        // Validate the complete transaction before exposing any new schemas.
        for (site, ty) in &updates {
            if published.iter().any(|(previous_site, previous)| previous_site == site && previous != ty) {
                return Err("owned class literal resolver schema changed across publications".into());
            }
        }
        for (site, ty) in updates {
            if !published.iter().any(|(previous_site, _)| previous_site == &site) {
                published.push((site, ty));
            }
        }
        Ok(())
    }
    /// The original declaration owning this parent slot, selected before
    /// String/header binding. Neither instantiated argument types nor an
    /// executable native ABI follow from this owner identity.
    pub(crate) fn original_parent_declaration_owner(
        &self,names:&SourceTypeNames,position:usize,parent_count:usize,
    )->Option<&crate::instantiated_native_ancestry::BoundOwner> {
        Some(&self.original_parent_declaration(names,position,parent_count)?.owner)
    }

    /// Count of written arguments on the selected raw parent slot, captured
    /// before controlled spelling changes. This proves an explicit generic
    /// header and grants no concrete argument representation.
    pub(crate) fn original_parent_argument_count(
        &self,names:&SourceTypeNames,position:usize,parent_count:usize,
        expected:&crate::instantiated_native_ancestry::BoundOwner,
    )->Option<usize> {
        let (owner, arguments) = self.original_bound_parent(names, position, parent_count)?;
        (expected == owner).then_some(arguments.len())
    }

    /// The scoped original binding captured under the raw hierarchy census.
    /// This describes the declared parent schema before the resolver rewrites
    /// names. An emitter must still certify its concrete storage and ABI.
    pub(crate) fn original_bound_parent(
        &self, names: &SourceTypeNames, position: usize, parent_count: usize,
    ) -> Option<(&crate::instantiated_native_ancestry::BoundOwner,
        &[crate::instantiated_native_ancestry::BoundType])> {
        let record = self.original_parent_declaration(names, position, parent_count)?;
        Some((&record.owner, record.authenticated_arguments.as_deref()?))
    }

    fn original_parent_declaration(
        &self,names:&SourceTypeNames,position:usize,parent_count:usize,
    )->Option<&OriginalParentDeclarationOwner> {
        fn count(types:&[TypeDecl],names:&SourceTypeNames,parent_count:usize)->usize {
            types.iter().map(|ty|{
                usize::from(ty.source_names.as_ref()==Some(names)
                    &&ty.extends.iter().chain(&ty.implements).count()==parent_count)
                    +ty.members.iter().map(|member|match member {
                        Member::Type(child)=>count(std::slice::from_ref(child),names,parent_count),_=>0,
                    }).sum::<usize>()
            }).sum()
        }
        if position>=parent_count || self.inputs.iter().map(|unit|count(&unit.types,names,parent_count)).sum::<usize>()!=1 {return None;}
        let mut records=self._census.parent_owners.iter().filter(|record|
            &record.names==names&&record.position==position&&record.parent_count==parent_count);
        let record=records.next()?;
        if records.next().is_some(){return None;}
        Some(record)
    }
    /// Exact raw javac selection for class Extends ordinal zero. The returned
    /// owner is TYPE-only; caller must replay the current hierarchy and emitter.
    pub(crate) fn original_selected_superclass_owner(
        &self, names: &SourceTypeNames, parent_count: usize,
    ) -> Option<&crate::original_java_authority::OriginalHierarchySelectedOwner> {
        self.original_selected_superclass(names, parent_count)?.selected.as_ref()
    }

    pub(crate) fn original_selected_string_superclass_owner(
        &self, names: &SourceTypeNames, parent_count: usize,
    ) -> Option<&crate::original_java_authority::OriginalHierarchySelectedOwner> {
        let edge = self.original_selected_superclass(names, parent_count)?;
        edge.string_argument.then_some(edge.selected.as_ref()).flatten()
    }

    fn original_selected_superclass(
        &self, names: &SourceTypeNames, parent_count: usize,
    ) -> Option<&OriginalSelectedExtendsOwner> {
        fn count(types: &[TypeDecl], names: &SourceTypeNames, parent_count: usize) -> usize {
            types.iter().map(|ty| usize::from(ty.source_names.as_ref() == Some(names)
                && ty.kind == TypeKind::Class && ty.extends.is_some()
                && 1 + ty.implements.len() == parent_count)
                + ty.members.iter().map(|member| match member {
                    Member::Type(child) => count(std::slice::from_ref(child), names, parent_count), _ => 0,
                }).sum::<usize>()).sum()
        }
        if self.inputs.iter().map(|unit| count(&unit.types, names, parent_count)).sum::<usize>() != 1 { return None; }
        let mut records = self._census.extends_owners.iter().filter(|record|
            &record.names == names && record.parent_count == parent_count && !record.forwards_interface_binder);
        let record = records.next()?;
        if records.next().is_some() { return None; }
        Some(record)
    }

    /// Direct javac-selected parent of an interface whose original parent
    /// argument forwards its sole declaration binder.
    pub(crate) fn original_forwarded_interface_parent(
        &self, names: &SourceTypeNames,
    ) -> Option<&crate::original_java_authority::OriginalHierarchySelectedOwner> {
        let mut records = self._census.extends_owners.iter().filter(|record|
            &record.names == names && record.forwards_interface_binder);
        let record = records.next()?;
        if records.next().is_some() { return None; }
        record.selected.as_ref()
    }

    pub(crate) fn has_owned_hierarchy_authority(&self) -> bool {
        self._census.hierarchy_owners.is_some()
    }
    pub(crate) fn validate_owned_hierarchy_environment(&self) -> Result<(), String> {
        self._census.hierarchy_owners.as_ref()
            .ok_or_else(|| "owned original hierarchy authority unavailable".to_string())?
            .validate_unchanged()
    }

    pub(crate) fn original_interface_parent_and_binder(
        &self,
        names: &SourceTypeNames,
        parent_count: usize,
        ordinal: usize,
    ) -> Option<(&crate::original_java_authority::OriginalHierarchySelectedOwner, usize)> {
        self._census.hierarchy_owners.as_ref()?
            .selected_interface_parent_and_binder(names, parent_count, ordinal)
    }
    pub(crate) fn hierarchy_owner_scope(&self)->Option<crate::original_java_authority::PreparedOriginalHierarchyOwners>{
        self._census.hierarchy_owners.as_ref()?.prepare_captured_units(&self.inputs)
    }

    pub(crate) fn contains_current_anonymous_type(&self, current: &TypeDecl) -> bool {
        let Some(origin) = current.compiler_anonymous_origin.as_ref() else { return false; };
        if !origin.current_type_matches(current) { return false; }
        fn count(owner: &TypeDecl, current: &TypeDecl,
            origin: &std::sync::Arc<crate::anonymous_lifting::AnonymousTypeOrigin>) -> usize {
            let own = usize::from(owner.name == current.name
                && owner.compiler_anonymous_origin.as_ref() == Some(origin)
                && origin.current_type_matches(owner));
            own + owner.members.iter().map(|member| match member {
                Member::Type(child) => count(child, current, origin), _ => 0,
            }).sum::<usize>()
        }
        self.inputs.iter().flat_map(|unit| &unit.types)
            .map(|owner| count(owner, current, origin)).sum::<usize>() == 1
    }
    /// Resolution may decorate bodies, but cannot add, omit, duplicate or
    /// rename an original declaration in the replay universe. Emission roles
    /// remain separate; this comparison grants no body/physical ABI authority.
    pub(crate) fn matches_current_declaration_census(&self, current: &Program) -> bool {
        use crate::original_java_authority::{source_declaration_sites,current_capture_declaration_projection,SourceDeclarationSite};
        // Ordinary declaration identity remains independent of body replay.
        // Only extra unnamed roots need an exact capture continuation to
        // quotient their compiler-derived occurrences.
        let needs_projection=current.types.iter().any(|owner|owner.source_names.is_none()&&owner.compiler_anonymous_origin.is_none());
        let projection=if needs_projection {
            match current_capture_declaration_projection(current){Ok(view)=>Some(view),Err(_)=>return false}
        }else{None};
        let unprojected=source_declaration_sites(current);
        let expected=self.inputs.iter().flat_map(source_declaration_sites).collect::<Vec<_>>();
        let actual=projection.as_ref().map(|view|view.declarations()).unwrap_or(unprojected.as_slice());
        let same_identity=|left:&SourceDeclarationSite<'_>,right:&SourceDeclarationSite<'_>| {
            let (left,right)=(left.owner(),right.owner());
            match (&left.compiler_anonymous_origin,&right.compiler_anonymous_origin) {
                (Some(left),Some(right))=>left.original()==right.original(),
                (None,None)=>left.original_declaration.as_ref().or_else(||left.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()))
                    .is_some_and(|id|Some(id)==right.original_declaration.as_ref().or_else(||right.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()))),
                _=>false,
            }
        };
        let same=|left:&SourceDeclarationSite<'_>,right:&SourceDeclarationSite<'_>| {
            if !left.same_position(right){return false;}
            let (left,right)=(left.owner(),right.owner());
            if left.kind!=right.kind || left.span!=right.span{return false;}
            match (&left.source_names,&right.source_names) {
                (Some(left),Some(right))=>left.original_declaration.is_some()
                    &&left.original_declaration==right.original_declaration
                    &&left.canonical==right.canonical&&left.binary==right.binary,
                (None,None)=>match (&left.compiler_anonymous_origin,&right.compiler_anonymous_origin) {
                    (Some(a),Some(b))=>a.original()==b.original() &&left.name==right.name
                        &&self.contains_current_anonymous_type(right),
                    (None,None)=>left.original_declaration.as_ref().is_some_and(|id|
                        id.matches_type_declaration(left)&&Some(id)==right.original_declaration.as_ref()
                            &&id.matches_type_declaration(right)),
                    _=>false,
                },
                _=>false,
            }
        };
        expected.len()==actual.len() && expected.iter().all(|saved|
            expected.iter().filter(|other|same_identity(saved,other)).count()==1
                &&actual.iter().filter(|other|same_identity(saved,other)).count()==1
                &&actual.iter().any(|other|same(saved,other)))
    }
    pub(crate) fn selected_original_method(
        &self,
        declaration: &crate::original_java_authority::OriginalDeclarationId,
    ) -> Option<PreparedOriginalMethod<'_>> {
        fn visit<'a>(unit: &'a Program, owner: &'a TypeDecl,
            declaration: &crate::original_java_authority::OriginalDeclarationId,
            found: &mut Vec<PreparedOriginalMethod<'a>>) {
            for member in &owner.members {
                match member {
                    Member::Type(child) => visit(unit, child, declaration, found),
                    Member::Method(method) if method.original_type_context.as_ref()
                        .and_then(|context| context.named_declaration_at(method.span, "method_declaration"))
                        == Some(declaration) => {
                        found.push(PreparedOriginalMethod { unit, owner, method });
                    }
                    _ => {},
                }
            }
        }
        let mut found = Vec::new();
        for unit in &self.inputs {
            for owner in &unit.types { visit(unit, owner, declaration, &mut found); }
        }
        if found.len() == 1 { found.pop() } else { None }
    }
    pub(crate) fn contains_exact_input(&self, input: &Program) -> bool {
        exact_program_image(input,&self.namespace) || self.inputs.iter().any(|saved| exact_program_image(saved,input))
    }
}

pub(crate) fn bind_raw_units_with_receipt(
    units: &mut [(&mut Program, &str)],
) -> Result<OriginalTypeCensusReceipt, Vec<String>> {
    bind_raw_units_with_receipt_and_original_type_context(units, None)
}

pub(crate) fn bind_raw_units_with_receipt_and_original_type_context(
    units: &mut [(&mut Program, &str)],
    binding: Option<OriginalTypeContextBinding<'_>>,
) -> Result<OriginalTypeCensusReceipt, Vec<String>> {
    let member_type_transports = member_type_transport::capture(units, binding);
    let field_selections = (|| -> Result<Option<crate::original_java_authority::PreparedOriginalFieldSelections>, String> {
        let Some(binding) = binding else { return Ok(None); };
        if binding.units.len() != units.len() { return Err("FIELD selection path/role census length mismatch".into()); }
        let inputs = units.iter().zip(binding.units).map(|((program, source), (path, role))|
            OriginalTypeSelectionInput { path: *path, role: *role, source, program: &**program }
        ).collect::<Vec<_>>();
        Ok(Some(binding.context.validate_raw_units(&inputs)?.field_selections()?))
    })();
    let method_selections = (|| -> Result<Option<crate::original_java_authority::PreparedOriginalMethodSelections>, String> {
        let Some(binding) = binding else { return Ok(None); };
        if binding.units.len() != units.len() { return Err("METHOD selection path/role census length mismatch".into()); }
        let inputs = units.iter().zip(binding.units).map(|((program, source), (path, role))|
            OriginalTypeSelectionInput { path: *path, role: *role, source, program: &**program }
        ).collect::<Vec<_>>();
        Ok(Some(binding.context.validate_raw_units(&inputs)?.method_selections()?))
    })();
    let constructor_selections = (|| -> Result<Option<crate::original_java_authority::PreparedOriginalConstructorSelections>, String> {
        let Some(binding) = binding else { return Ok(None); };
        if binding.units.len() != units.len() {
            return Err("constructor selection path/role census length mismatch".into());
        }
        let inputs = units.iter().zip(binding.units).map(|((program, source), (path, role))|
            OriginalTypeSelectionInput { path: *path, role: *role, source, program: &**program }
        ).collect::<Vec<_>>();
        Ok(Some(binding.context.validate_raw_units(&inputs)?.constructor_selections()?))
    })();
    let source_constants = binding.map(|binding| {
        if binding.units.len() != units.len() {
            return Err("constant declaration path/role census length mismatch".into());
        }
        let inputs = units.iter().zip(binding.units).map(|((program, source), (path, role))|
            OriginalTypeSelectionInput { path: *path, role: *role, source, program: &**program }
        ).collect::<Vec<_>>();
        binding.context.validate_raw_units(&inputs)?.source_constants()
    });
    // This is the last raw-input boundary. Neither prepared AST names nor
    // companion equals/hash contexts can create an executable TYPE receipt.
    let class_literals = (|| -> Result<Option<Vec<PreparedClassLiteralIdentity>>, String> {
        let Some(binding) = binding else { return Ok(None); };
        if binding.units.len() != units.len() {
            return Err("class literal TYPE path/role census length mismatch".into());
        }
        let inputs = units.iter().zip(binding.units).map(|((program, source), (path, role))|
            OriginalTypeSelectionInput { path: *path, role: *role, source, program: &**program }
        ).collect::<Vec<_>>();
        let census = binding.context.validate_raw_units(&inputs)?;
        let mut rows = Vec::new();
        for (site, selected) in census.class_literal_identity_rows()? {
            if rows.iter().any(|row: &PreparedClassLiteralIdentity| row.site == site) {
                return Err("class literal TYPE census contains a duplicate original site".into());
            }
            rows.push(PreparedClassLiteralIdentity { site, selected, prepared_type: None });
        }
        Ok(Some(rows))
    })();
    // A validated owned ParsedProgram retains policy even for a field-only
    // unit with no value-origin-bearing expression. Program equality alone
    // cannot distinguish those two legitimate parser products.
    let selected_policies = binding.and_then(|binding| {
        if binding.units.len()!=units.len(){return None;}
        let inputs=units.iter().zip(binding.units).map(|((program,source),(path,role))|OriginalTypeSelectionInput{path:*path,role:*role,source,program:&**program}).collect::<Vec<_>>();
        let census=binding.context.validate_raw_units(&inputs).ok()?;
        units.iter().enumerate().map(|(index,(_,source))|Some(((*source).to_owned(),census.unit(index)?.captures_value_origins()))).collect::<Option<Vec<_>>>()
    });
    let raw_value_origin_policies = selected_policies.or_else(|| units.iter().map(|(program, source)| {
        crate::parser::parse_exact_original(source, program)
            .map(|parsed| ((*source).to_owned(), parsed.original_syntax.captures_value_origins()))
    }).collect::<Option<Vec<_>>>());
    // Capture owner authority only at the exact raw census, before String
    // binding or any preparation mutation. Failure retains the old binder's
    // own atomic diagnostics/taint behavior; it never creates owner authority.
    let hierarchy_owners=binding.and_then(|binding|{
        if binding.units.len()!=units.len(){return None;}
        let inputs=units.iter().zip(binding.units).map(|((program,source),(path,role))|OriginalTypeSelectionInput{
            path:*path,role:*role,source,program:&**program,
        }).collect::<Vec<_>>();
        binding.context.validate_raw_units(&inputs).ok().map(|census|census.hierarchy_owners())
    });
    // Raw owner selection precedes mutation. The existing atomic raw-census
    // validator below must succeed before any captured record can escape.
    let parent_owners=capture_raw_parent_declaration_owners(units,hierarchy_owners.as_ref());
    let extends_owners=capture_raw_selected_extends_owners(units,hierarchy_owners.as_ref());
    let pending = crate::original_java_authority::bind_original_raw_units(
        units, binding, class_literals.as_ref().ok().and_then(|rows| rows.as_deref()),
    );
    if !pending.is_empty() { return Err(pending); }
    let class_literals = class_literals.map_err(|reason| vec![reason])?;
    let constructor_selections = constructor_selections.map_err(|reason| vec![reason])?;
    let method_selections = method_selections.map_err(|reason| vec![reason])?;
    let field_selections = field_selections.map_err(|reason| vec![reason])?;
    let member_type_transports = member_type_transports.map_err(|reason| vec![reason])?;
    let raw_value_origin_policies = raw_value_origin_policies
        .ok_or_else(|| vec!["raw parser policy requires an exact original-unit census".into()])?;
    fn anonymous_in_expr(expr: &Expr, ids: &mut Vec<crate::original_java_authority::OriginalAnonymousClassId>) {
        crate::semantic_analysis::walk_expr(expr, &mut |expr| {
            if let Expr::New { origin, .. } = expr
                && let Some(id) = origin.anonymous_class()
                && !ids.contains(id)
            { ids.push(id.clone()); }
        });
    }
    fn anonymous_in_type(ty: &TypeDecl, ids: &mut Vec<crate::original_java_authority::OriginalAnonymousClassId>) {
        for member in &ty.members {
            match member {
                Member::Field(field) => if let Some(expr) = &field.initializer { anonymous_in_expr(expr, ids); },
                Member::Method(method) => if let Some(index) = &method.original_type_context {
                    for id in index.anonymous_classes() { if !ids.contains(id) { ids.push(id.clone()); } }
                },
                Member::Constructor(ctor) => if let Some(index) = &ctor.original_type_context {
                    for id in index.anonymous_classes() { if !ids.contains(id) { ids.push(id.clone()); } }
                },
                Member::Type(nested) => anonymous_in_type(nested, ids),
                _ => {},
            }
        }
        for init in &ty.static_init_blocks {
            crate::semantic_analysis::walk_block_exprs(&init.block, &mut |expr| anonymous_in_expr(expr, ids));
        }
    }
    let frames = units.iter().map(|(program, _)| {
        let mut anonymous = Vec::new();
        for ty in &program.types { anonymous_in_type(ty, &mut anonymous); }
        OriginalTypeUnitFrame {
            package: program.package.clone(), imports: program.imports.clone(),
            named_roots: program.types.iter().filter_map(|ty| ty.source_names.as_ref()
                .and_then(|names| names.original_declaration.clone())).collect(),
            anonymous,
        }
    }).collect();
    let bound_units = units.iter().map(|(program, source)|
        ((**program).clone(), (*source).to_owned())).collect();
    Ok(OriginalTypeCensusReceipt { frames, source_constants, raw_value_origin_policies, bound_units: Some(bound_units), hierarchy_owners, parent_owners, extends_owners, class_literals, constructor_selections, method_selections, field_selections, member_type_transports })
}
/// Exact namespace assembly used by the owning translation entry point.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PreparedNamespaceMerge { Empty, PrimaryInput }
impl OriginalTypeCensusReceipt {
    pub(crate) fn source_constants(&self) -> Result<&std::sync::Arc<crate::original_java_authority::VerifiedSourceConstantCensus>, String> {
        self.source_constants.as_ref()
            .ok_or_else(|| "owned constant declaration metadata unavailable".to_string())?
            .as_ref().map_err(Clone::clone)
    }
    pub(crate) fn hierarchy_owner_scope(&self,units:&[(&Program,&str,crate::original_java_authority::OriginalTypeUnitRole)])
        ->Option<crate::original_java_authority::PreparedOriginalHierarchyOwners>{
        self.hierarchy_owners.as_ref()?.prepare(units).ok()
    }
    pub(crate) fn admits_retained_anonymous(
        &self,
        anonymous: &crate::original_java_authority::VerifiedAnonymousClassContext,
    ) -> bool {
        self.hierarchy_owners.as_ref().is_some_and(|hierarchy| anonymous.compatible_hierarchy(hierarchy))
    }
    pub(crate) fn matches_current_bound_units(&self, units: &[(&Program, &str)]) -> bool {
        self.bound_units.as_ref().is_some_and(|saved|
            saved.len() == units.len() && saved.iter().zip(units).all(
                |((program, source), (current, text))|
                    exact_program_image(program,current) && source.as_str() == *text,
            ))
    }
    /// Called only at the source-owned preparation publication cut. Later
    /// caller changes cannot replace these snapshots or re-capture a receipt.
    pub(crate) fn seal_prepared(
        mut self, namespace: &Program, inputs: &[&Program], merge: PreparedNamespaceMerge,
    ) -> Result<std::sync::Arc<PreparedOriginalTypeUnits>, String> {
        fn named_roots(program: &Program) -> Vec<crate::original_java_authority::OriginalDeclarationId> {
            program.types.iter().filter_map(|ty| ty.source_names.as_ref()
                .and_then(|names| names.original_declaration.clone())).collect()
        }
        let derived_in_frame = |ty: &TypeDecl, frame: &OriginalTypeUnitFrame| {
            if let Some(origin) = ty.source_names.as_ref().and_then(|n| n.original_declaration.as_ref()) {
                frame.named_roots.contains(origin)
            } else {
                ty.compiler_anonymous_origin.as_ref().is_some_and(|origin|
                    frame.anonymous.contains(origin.original()) && origin.current_type_matches(ty))
            }
        };
        if inputs.len() != self.frames.len() {
            return Err("prepared TYPE publication omitted an original unit frame".into());
        }
        let mut consumed = vec![false; self.frames.len()];
        for input in inputs {
            let roots = named_roots(input);
            let Some(frame_index) = self.frames.iter().enumerate().position(|(i,frame)| !consumed[i]
                && frame.package == input.package && frame.imports == input.imports
                && frame.named_roots == roots && input.types.iter().all(|ty| derived_in_frame(ty, frame)))
            else { return Err("prepared TYPE input does not retain its original unit frame".into()); };
            consumed[frame_index] = true;
        }
        // Publication is compiler-owned: these inputs are the outputs of the
        // actual controlled preparation phase, not an arbitrary mutation proof.
        // Their complete ordered merge must be the namespace used by symbols.
        let (mut merged, remaining) = match merge {
            PreparedNamespaceMerge::Empty => (Program::default(), inputs),
            PreparedNamespaceMerge::PrimaryInput => {
                let Some((primary,remaining)) = inputs.split_first() else {
                    return Err("prepared TYPE primary namespace has no primary input".into());
                };
                ((**primary).clone(),remaining)
            }
        };
        for input in remaining { crate::merge_program_context(&mut merged, (*input).clone()); }
        if !exact_program_image(&merged,namespace) {
            return Err("prepared TYPE namespace is not the complete prepared-unit merge".into());
        }
        if let Some(rows) = &mut self.class_literals {
            for input in inputs {
                let mut failure = None;
                crate::semantic_analysis::walk_program_exprs(input, &mut |expr| {
                    let Expr::ClassLiteral(ty, origin) = expr else { return; };
                    let Some(site) = origin.original_site() else { return; };
                    let Some(row) = rows.iter_mut().find(|row| &row.site == site) else {
                        failure = Some("prepared class literal has no raw TYPE census site".to_owned());
                        return;
                    };
                    match &row.prepared_type {
                        Some(previous) if previous != ty => failure = Some(
                            "prepared class literal site has conflicting published TYPE schemas".to_owned()),
                        Some(_) => {},
                        None => row.prepared_type = Some(ty.clone()),
                    }
                });
                if let Some(reason) = failure { return Err(reason); }
            }
        }
        // The pre-preparation census has been consumed. Keep only the frame
        // identities plus the separate prepared snapshots in the published
        // baseline, rather than retaining a second complete raw AST/source set.
        if let Some(transports) = &mut self.member_type_transports { transports.seal(namespace); }
        self.bound_units = None;
        Ok(std::sync::Arc::new(PreparedOriginalTypeUnits {
            _census: self, namespace: namespace.clone(), inputs: inputs.iter().map(|p| (*p).clone()).collect(),
            resolved_class_literal_types: std::sync::Mutex::new(Vec::new()),
            resolved_constructor_programs: std::sync::Mutex::new(Vec::new()),
        }))
    }
}

#[cfg(test)]
mod owned_class_literal_identity_contracts {
    use super::*;
    use crate::original_java_authority::{
        ClassLiteralExprOrigin, OriginalEncoding, OriginalExecutableContext,
        OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    };
    use std::sync::Arc;

    #[test]
    fn retained_literal_type_identity_rejects_changed_schema_context_and_origin() {
        let source = "class LiteralIdentityProbe { static Class<?> first() { return ExceptionInInitializerError.class; } static Class<?> second() { return java.io.File[].class; } static Class<?> primitive() { return int.class; } static Class<?> nothing() { return void.class; } static class Inner {} static Class<?> nested() { return Inner.class; } }";
        let root = std::env::temp_dir().join(format!("literal-identity-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("LiteralIdentityProbe.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap());
        let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
        let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
        let mut current = parsed.program.clone();
        let receipt = bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut current, source)], Some(OriginalTypeContextBinding { context: &context, units: &identities }),
        ).unwrap();
        let replay = receipt.seal_prepared(&current, &[&current], PreparedNamespaceMerge::PrimaryInput).unwrap();
        let mut literals = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&current, &mut |expr| {
            if let Expr::ClassLiteral(ty, origin) = expr { literals.push((ty.clone(), origin.clone())); }
        });
        assert_eq!(literals.len(), 5);
        let names = literals.iter().map(|(ty, origin)| {
            replay.class_literal_identity(ty, origin, origin.original_site().unwrap().executable_context())
                .unwrap().unwrap().java_binary_name().unwrap()
        }).collect::<Vec<_>>();
        assert_eq!(names, ["java.lang.ExceptionInInitializerError", "[Ljava.io.File;", "int", "void", "LiteralIdentityProbe$Inner"]);
        let (ty, origin) = &literals[0];
        let own = origin.original_site().unwrap().executable_context();
        assert!(replay.class_literal_identity(&nominal("java.lang.String".into()), origin, own).is_err());
        assert!(replay.class_literal_identity(ty, &ClassLiteralExprOrigin::default(), own).is_err());
        let moved: &OriginalExecutableContext = literals[1].1.original_site().unwrap().executable_context();
        assert!(replay.class_literal_identity(ty, origin, moved).is_err());

        let symbols = crate::resolve::source_symbols_from_prepared_original_types(
            &current, Arc::clone(&replay),
        ).unwrap();
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &current, crate::diagnostics::DiagnosticBag::new(), &symbols,
            &crate::stdlib::rust_stdlib_signature_facts(),
        );
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        assert!(replay.contains_exact_input(&current), "resolver publication cannot replace prepared input snapshots");
        let (before_ty, nested_origin) = &literals[4];
        let nested_site = nested_origin.original_site().unwrap();
        let mut after = None;
        crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
            if let Expr::ClassLiteral(ty, origin) = expr
                && origin.original_site() == Some(nested_site)
            { after = Some(ty.clone()); }
        });
        let after = after.expect("resolved nested literal retained original site");
        assert_ne!(&after, before_ty, "exercise the real resolver nested-name rewrite");
        assert_eq!(replay.class_literal_identity(&after, nested_origin, nested_site.executable_context())
            .unwrap().unwrap().java_binary_name().unwrap(), "LiteralIdentityProbe$Inner");
        assert!(replay.class_literal_identity(before_ty, nested_origin, nested_site.executable_context()).is_err(),
            "published resolver schema cannot accept the stale prepared spelling");
        assert!(replay.class_literal_identity(&nominal("java.lang.String".into()), nested_origin,
            nested_site.executable_context()).is_err());
        let mut changed_input = current.clone();
        changed_input.package = Some("forged".into());
        let rejected = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &changed_input, crate::diagnostics::DiagnosticBag::new(), &symbols,
            &crate::stdlib::rust_stdlib_signature_facts(),
        );
        assert!(rejected.diagnostics.has_errors(), "post-resolver replay cannot widen exact input authority");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod owned_type_declaration_contracts {
    use super::*;
    use crate::original_java_authority::{OwnedOriginalAnalysisRequest, OriginalEncoding, VerifiedOriginalEnvironment};
    use std::{path::PathBuf, sync::Arc};

    fn jdk_string() -> OriginalJavaTypeSelection {
        OriginalJavaTypeSelection::Declared {
            binary_name: "java.lang.String".into(), module: "java.base".into(),
            origin: OriginalSelectedTypeOrigin::Class, enclosing: None, arguments: vec![],
        }
    }
    fn parameterized(arguments: Vec<OriginalJavaTypeSelection>) -> OriginalJavaTypeSelection {
        OriginalJavaTypeSelection::Declared {
            binary_name: "example.Box".into(), module: "".into(),
            origin: OriginalSelectedTypeOrigin::Source, enclosing: None, arguments,
        }
    }
    fn method<'a>(program: &'a Program, name: &str) -> &'a MethodDecl {
        program.types[0].members.iter().find_map(|item| match item {
            Member::Method(value) if value.name == name => Some(value), _ => None,
        }).unwrap()
    }

    #[test]
    fn declaration_components_and_residual_scopes_do_not_exchange_type_authority() {
        // This exercises the pure graph projection, not a fabricated receipt.
        // The production caller separately requires the current owned census,
        // exact original member and declared-type equality.
        let original = JavaType::Named { name: "example.Box".into(), args: vec![
            JavaType::String,
            JavaType::Wildcard(Some(WildcardBound::Super(Box::new(JavaType::Array(Box::new(JavaType::String)))))),
        ] };
        let graph = parameterized(vec![jdk_string(), OriginalJavaTypeSelection::Wildcard {
            upper: None, lower: Some(Box::new(OriginalJavaTypeSelection::Array(Box::new(jdk_string())))),
        }]);
        let (projected, pending) = project_declaration_type(&original, Some(&graph), None, None, &HashMap::new());
        assert!(!pending);
        assert_eq!(projected, JavaType::Named { name: "example.Box".into(), args: vec![
            nominal("java.lang.String".into()),
            JavaType::Wildcard(Some(WildcardBound::Super(Box::new(JavaType::Array(Box::new(nominal("java.lang.String".into()))))))),
        ] });
        let wrong_arity = parameterized(vec![jdk_string()]);
        assert!(project_declaration_type(&original, Some(&wrong_arity), None, None, &HashMap::new()).1);
        let array = JavaType::Array(Box::new(JavaType::Array(Box::new(JavaType::String))));
        let wrong_rank = OriginalJavaTypeSelection::Array(Box::new(jdk_string()));
        let (wrong, pending) = project_declaration_type(&array, Some(&wrong_rank), None, None, &HashMap::new());
        assert!(pending && matches!(wrong, JavaType::Array(outer) if matches!(*outer, JavaType::Array(_))));
        let mut foreign = jdk_string();
        if let OriginalJavaTypeSelection::Declared { module, .. } = &mut foreign { *module = "foreign".into(); }
        assert!(project_declaration_type(&JavaType::String, Some(&foreign), None, None, &HashMap::new()).1);
        let variable = OriginalJavaTypeSelection::TypeVariable { identity: "example.X#String".into() };
        assert!(project_declaration_type(&JavaType::String, Some(&variable), None, None, &HashMap::new()).1);
        assert_eq!(project_declaration_type(&JavaType::String, Some(&variable), Some(&nominal("String".into())), None, &HashMap::new()), (nominal("String".into()), false));
        let mut enclosed = graph.clone();
        if let OriginalJavaTypeSelection::Declared { enclosing, .. } = &mut enclosed { *enclosing = Some(Box::new(parameterized(vec![jdk_string()]))); }
        assert!(project_declaration_type(&original, Some(&enclosed), None, None, &HashMap::new()).1);
        let mut source_graph = jdk_string();
        if let OriginalJavaTypeSelection::Declared { origin, binary_name, module, .. } = &mut source_graph {
            *origin = OriginalSelectedTypeOrigin::Source; *binary_name = "p.Outer$String".into(); *module = "".into();
        }
        let names = HashMap::from([("p.Outer$String".into(), Some("p.Outer.String".into()))]);
        assert_eq!(project_declaration_type(&JavaType::String, Some(&source_graph), None, None, &names), (nominal("p.Outer.String".into()), false));
        assert!(project_declaration_type(&JavaType::String, Some(&source_graph), None, None, &HashMap::from([("p.Outer$String".into(), None)])).1);
        let source_unit = crate::parser::parse_java_source("package p; class Outer { static class String {} }").program;
        let declared = source_unit.types[0].members.iter().find_map(|member| match member { Member::Type(ty) => ty.source_names.as_ref(), _ => None }).unwrap();
        let binary = declared.binary.clone(); let canonical = declared.canonical.clone();
        let census_names = original_source_type_names(&[source_unit.clone()]);
        assert_eq!(census_names.get(&binary), Some(&Some(canonical)));
        assert_eq!(original_source_type_names(&[source_unit.clone(), source_unit]).get(&binary), Some(&None));
        assert!(project_declaration_type(&JavaType::Nullable(Box::new(JavaType::String)), Some(&jdk_string()), None, None, &HashMap::new()).1);

        let mut parsed = crate::parser::parse_java_source("class Scope { String field=(String)null; Scope(String input){String local=input;} <T extends String> String work(String input){String local=input;return local;} }");
        assert!(!parsed.diagnostics.has_errors());
        for item in &mut parsed.program.types[0].members {
            let before = item.clone();
            crate::java_type_substitution::taint_unproved_original_string_residual(item);
            match (&before, &*item) {
                (Member::Field(before), Member::Field(after)) => { assert_eq!(before.ty, after.ty); assert_ne!(before.initializer, after.initializer); }
                (Member::Constructor(before), Member::Constructor(after)) => { assert_eq!(before.params, after.params); assert_ne!(before.body, after.body); }
                (Member::Method(before), Member::Method(after)) => {
                    assert_eq!(before.return_type, after.return_type); assert_eq!(before.params, after.params);
                    assert_ne!(before.body, after.body); assert_ne!(before.type_param_bounds, after.type_param_bounds);
                }
                _ => panic!("unexpected source member"),
            }
        }
        let mut renamed = crate::parser::parse_java_source("class Scope<String>{ java.lang.String known; }").program.types.remove(0);
        crate::java_type_substitution::rename_class_parameter(&mut renamed, 0, "Renamed".into());
        assert!(matches!(&renamed.members[0], Member::Field(field) if field.ty == nominal("java.lang.String".into())));
    }

    #[test]
    fn owned_type_census_binds_only_exact_declarations_and_rejects_stale_or_residual_authority() {
        let root = std::env::temp_dir().join(format!("owned-type-consumer-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("p")).unwrap();
        let path = root.join("X.java"); let other = root.join("p/Other.java");
        let source = "import p.*; class X { String field; X(String input){} String show(String input){return input;} void spread(String first,String... rest){} void arrays(String[] names[]){} java.util.List<? extends String[]> nested(String[]... values){return null;} <String> String binder(String value){return value;} }";
        let peer = "package p; public class Other {}";
        std::fs::write(&path, source).unwrap(); std::fs::write(&other, peer).unwrap();
        let parsed = crate::parser::parse_java_source(source); let parsed_peer = crate::parser::parse_java_source(peer);
        assert!(!parsed.diagnostics.has_errors() && !parsed_peer.diagnostics.has_errors());
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone(), other.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("owned"),
        }).unwrap());
        let context = environment.type_selection_context(&[
            (path.clone(), OriginalTypeUnitRole::Primary, &parsed),
            (other.clone(), OriginalTypeUnitRole::Context, &parsed_peer),
        ]).unwrap();
        let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary), (Some(other.as_path()), OriginalTypeUnitRole::Context)];
        let binding = OriginalTypeContextBinding { context: &context, units: &identities };
        let (mut raw, mut raw_peer) = (parsed.program.clone(), parsed_peer.program.clone());
        assert!(!bind_raw_units(&mut [(&mut raw, source), (&mut raw_peer, peer)]).is_empty(), "default raw API must retain unknown wildcard Pending");
        let (mut bound, mut bound_peer) = (parsed.program.clone(), parsed_peer.program.clone());
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut bound, source), (&mut bound_peer, peer)], Some(binding)).is_ok());
        assert_eq!(method(&bound,"show").return_type, nominal("java.lang.String".into()));
        assert_eq!(method(&bound,"show").params[0].ty, nominal("java.lang.String".into()));
        assert_eq!(method(&bound,"spread").params[1].ty, JavaType::Array(Box::new(nominal("java.lang.String".into()))));
        assert_eq!(method(&bound,"arrays").params[0].ty, JavaType::Array(Box::new(JavaType::Array(Box::new(nominal("java.lang.String".into()))))));
        assert_eq!(method(&bound,"nested").params[0].ty, JavaType::Array(Box::new(JavaType::Array(Box::new(nominal("java.lang.String".into()))))));
        assert_eq!(method(&bound,"binder").return_type, nominal("String".into()));
        let bad_roles = [(Some(path.as_path()), OriginalTypeUnitRole::Context), (Some(other.as_path()), OriginalTypeUnitRole::Context)];
        let (mut changed, mut changed_peer) = (parsed.program.clone(), parsed_peer.program.clone());
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut changed, source), (&mut changed_peer, peer)], Some(OriginalTypeContextBinding { context: &context, units: &bad_roles })).is_err());
        let duplicate = [(Some(path.as_path()), OriginalTypeUnitRole::Primary), (Some(path.as_path()), OriginalTypeUnitRole::Context)];
        let (mut changed, mut changed_peer) = (parsed.program.clone(), parsed_peer.program.clone());
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut changed, source), (&mut changed_peer, peer)], Some(OriginalTypeContextBinding { context: &context, units: &duplicate })).is_err());
        std::fs::write(&other, "package p; public class Other { int changed; }").unwrap();
        let (mut changed, mut changed_peer) = (parsed.program.clone(), parsed_peer.program.clone());
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut changed, source), (&mut changed_peer, peer)], Some(binding)).is_err(), "stale peer invalidates entire installed universe");
        std::fs::write(&other, peer).unwrap();

        let residual = "import p.*; class X { String work(String input){String local=input;return (String)local;} }";
        std::fs::write(&path, residual).unwrap();
        let residual_parsed = crate::parser::parse_java_source(residual);
        let residual_environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone(), other.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("owned-residual"),
        }).unwrap());
        let residual_context = residual_environment.type_selection_context(&[
            (path.clone(), OriginalTypeUnitRole::Primary, &residual_parsed),
            (other.clone(), OriginalTypeUnitRole::Context, &parsed_peer),
        ]).unwrap();
        let (mut residual_program, mut peer_program) = (residual_parsed.program.clone(), parsed_peer.program.clone());
        bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut residual_program, residual), (&mut peer_program, peer)], Some(OriginalTypeContextBinding { context: &residual_context, units: &identities })).expect("independent exact local and callable CAST receipts close their own TYPE sites");
        let retained = method(&residual_program,"work");
        assert_eq!(retained.return_type, nominal("java.lang.String".into()));
        assert_eq!(retained.params[0].ty, nominal("java.lang.String".into()));
        assert!(matches!(&retained.body.as_ref().unwrap().statements[0], Stmt::VarDecl { ty, .. } if *ty == nominal("java.lang.String".into())));
        assert!(matches!(&retained.body.as_ref().unwrap().statements[1], Stmt::Return(Some(Expr::Cast { ty, .. })) if *ty == nominal("java.lang.String".into())));

        // This fixture's only callable-body TYPE expression is the CAST.
        // Remove that independent capability while retaining declaration and
        // local receipts: neither may authorize the unresolved residual cast.
        let incomplete_context = residual_context.without_callable_body_type_selections();
        let (mut residual_program, mut peer_program) = (residual_parsed.program.clone(), parsed_peer.program.clone());
        let pending = bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut residual_program, residual), (&mut peer_program, peer)], Some(OriginalTypeContextBinding { context: &incomplete_context, units: &identities })).unwrap_err();
        assert!(pending.iter().any(|text|text.contains("residual")) && !pending.iter().any(|text|text.contains("declaration")), "{pending:?}");
        let retained = method(&residual_program,"work");
        assert_eq!(retained.return_type, nominal("java.lang.String".into()));
        assert_eq!(retained.params[0].ty, nominal("java.lang.String".into()));
        assert!(matches!(&retained.body.as_ref().unwrap().statements[0], Stmt::VarDecl { ty: JavaType::Unknown(name), .. } if name=="__PendingOriginalStringType"));
        assert!(matches!(&retained.body.as_ref().unwrap().statements[1], Stmt::Return(Some(Expr::Cast { ty: JavaType::Unknown(name), .. })) if name=="__PendingOriginalStringType"));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod prepared_original_replay_contracts {
    use super::*;

    #[test]
    fn bound_receipt_requires_complete_current_order_before_preparation() {
        let sources = [
            "package receipt; class First { int work(){return 1;} }",
            "package receipt; class Second { static class Nested { int work(){return 2;} } }",
        ];
        let mut parsed = sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|unit|!unit.diagnostics.has_errors()));
        let receipt = {
            let mut units=parsed.iter_mut().zip(&sources).map(|(unit,source)|(&mut unit.program,*source)).collect::<Vec<_>>();
            bind_raw_units_with_receipt(&mut units).expect("real complete parser/binder census")
        };
        let current=parsed.iter().zip(&sources).map(|(unit,source)|(&unit.program,*source)).collect::<Vec<_>>();
        assert!(receipt.matches_current_bound_units(&current));
        assert!(!receipt.matches_current_bound_units(&current[..1]));
        assert!(!receipt.matches_current_bound_units(&[current[1],current[0]]));
        assert!(!receipt.matches_current_bound_units(&[current[0],current[1],current[0]]));
        let changed_text=format!("{} ",sources[1]);
        assert!(!receipt.matches_current_bound_units(&[current[0],(current[1].0,&changed_text)]));
        let mut changed=parsed[0].program.clone();
        let method=changed.types[0].members.iter_mut().find_map(|member|match member{Member::Method(method)=>Some(method),_=>None}).unwrap();
        method.body.as_mut().unwrap().statements.clear();
        assert!(!receipt.matches_current_bound_units(&[(&changed,sources[0]),current[1]]),"copied original IDs cannot hide a changed body");
        drop(current);
        for (unit,source) in parsed.iter_mut().zip(&sources){crate::prepare_program_after_parse(&mut unit.program,source);}
        {
            let mut units=parsed.iter_mut().map(|unit|&mut unit.program).collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units{binders.normalize(unit);}
            crate::resolve::normalize_native_optional_units(&mut units);
        }
        let mut namespace=Program::default();
        for unit in &parsed{crate::merge_program_context(&mut namespace,unit.program.clone());}
        let inputs=parsed.iter().map(|unit|&unit.program).collect::<Vec<_>>();
        let prepared=receipt.seal_prepared(&namespace,&inputs,PreparedNamespaceMerge::Empty).unwrap();
        assert!(prepared._census.bound_units.is_none(),"raw snapshots are consumed before retaining the prepared baseline");
        fn methods<'a>(owner:&'a TypeDecl,out:&mut Vec<(&'a TypeDecl,&'a MethodDecl)>){for member in &owner.members{match member{Member::Method(method)=>out.push((owner,method)),Member::Type(child)=>methods(child,out),_=>{}}}}
        let mut selected=vec![];for unit in prepared.units(){for owner in &unit.types{methods(owner,&mut selected);}}
        assert_eq!(selected.len(),2);
        let mut ids=vec![];
        for (owner,method) in selected{
            let id=method.original_type_context.as_ref().unwrap().named_declaration_at(method.span,"method_declaration").unwrap();
            ids.push(id.clone());
            let lease=prepared.selected_original_method(id).expect("exact declaration chooses its saved original unit");
            assert_eq!(lease.owner.name,owner.name);
            assert_eq!(lease.method,method);
            assert!(prepared.units().iter().any(|unit|std::ptr::eq(unit,lease.unit)));
        }
        assert_ne!(ids[0],ids[1],"same Java method name does not merge original declaration identities");
        assert!(prepared.matches_current_declaration_census(&namespace));
        let mut omitted=namespace.clone();omitted.types.pop();assert!(!prepared.matches_current_declaration_census(&omitted));
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared.clone()).unwrap();
        assert!(std::sync::Arc::ptr_eq(symbols.prepared_original_type_replay().unwrap(),&prepared));
        assert!(crate::resolve::source_symbols_from_program(&namespace).prepared_original_type_replay().is_none());
        let mut stale_namespace=namespace.clone();stale_namespace.package=Some("changed".into());
        assert!(crate::resolve::source_symbols_from_prepared_original_types(&stale_namespace,prepared).is_err());
    }
}

#[cfg(test)]
mod platform_named_registration_contracts {
    use super::*;
    #[test]
    fn fixed_platform_family_registration_preserves_arity_and_original_header_graphs() {
        for source in [
            "import java.util.HashSet; class P<T> {HashSet<T[]> set; HashSet<T> make(){return new HashSet<T>();}}",
            "class P<T> {java.util.HashSet<T[]> set; java.util.HashSet<T> make(){return new java.util.HashSet<T>();}}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            let raw=program.clone();
            assert!(bind_raw_units(&mut[(&mut program,source)]).is_empty());
            for (current,original) in program.types[0].members.iter().zip(&raw.types[0].members) {
                let mut expected=original.clone();
                crate::java_type_substitution::bind_original_named_type_member(&mut expected,"HashSet",&nominal("java.util.HashSet".into()));
                assert_eq!(*current,expected,"registration publishes Java owner only, never changes generic arguments");
            }
        }
        for source in [
            "import foreign.HashSet; class P<T> {HashSet<T> set;}",
            "class HashSet<T> {} class P {HashSet<Object> set;}",
            "import java.util.HashSet; class P<HashSet> {HashSet value; <HashSet> HashSet f(HashSet x){return x;}}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            assert!(bind_raw_units(&mut[(&mut program,source)]).is_empty());
            for ty in &program.types { for item in &ty.members {
                if let Member::Field(field)=item { assert!(!matches!(&field.ty,JavaType::Named{name,..}if name=="java.util.HashSet")); }
            } }
        }
        for source in [
            "import java.util.HashSet; class P extends HashSet<Object> {int value;}",
            "import java.util.HashSet; class P<T extends HashSet<?>> {<U extends HashSet<?>> U f(U x){return x;}}",
            "import java.util.*; import unknown.*; class P {int value;}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            let raw=program.clone();
            assert!(bind_raw_units(&mut[(&mut program,source)]).is_empty());
            assert_eq!(program,raw,"namespace registration does not rewrite original header/bound graphs or add a HashSet layout policy");
        }
        for source in [
            "import java.util.HashSet; class P {Object f(){class HashSet{} return new HashSet();}}",
            "import java.util.HashSet; class P {Object f(){return (java.util.function.Supplier<Object>)()->{class HashSet{} return new HashSet();};}}",
            "class P {Object f(){class java {static class util {static class HashSet {}}} return new java.util.HashSet();}}",
            "import java.util.HashSet; class P {Object f(int x){switch(x){case 0:class HashSet{} case 1:return new HashSet();default:return null;}}}",
            "class P {static {Runnable r=()->{class Local {java.util.HashSet<Object> set;}};}}",
            "class P {Object f(){class Local {static {Object value=new java.util.HashSet<Object>();}} return null;}}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            assert!(!bind_raw_units(&mut[(&mut program,source)]).is_empty(),"a local TYPE frame cannot borrow enclosing import/package authority: {source}");
        }
        for source in [
            "import java.util.HashSet; class P {Object f(){Object value=new HashSet<Object>(); class Unrelated{} return value;}}",
            "import java.util.HashSet; class P {Object f(){Object value=new HashSet<Object>(); class HashSet{} return value;}}",
            "import java.util.HashSet; class P {static {Object value=new HashSet<Object>(); class Unrelated{}}}",
            "import java.util.HashSet; class P {java.util.function.Supplier<HashSet<Object>> f(HashSet<?> HashSet){return HashSet::new;}}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            assert!(bind_raw_units(&mut[(&mut program,source)]).is_empty(),"unused local TYPE names create no following demand: {source}");
        }
        let value_prefix="class Leaf {int size(){return 7;}} class Middle {Leaf HashSet;} class Head {Middle util;} class P<java>{Head java; interface Count{int get();} Count f(){return java.util.HashSet::size;}}";
        let mut program=crate::parser::parse_java_source(value_prefix).program;
        let raw=program.clone();
        assert!(bind_raw_units(&mut[(&mut program,value_prefix)]).is_empty());
        assert_eq!(program,raw,"ordinary bound-value methodref prefix is not a TYPE demand even when its text matches a registered FQName");
        let qualified="import java.util.HashSet; class Host {class HashSet {}} class P {Object f(Host h){return h.new HashSet();}}";
        let mut program=crate::parser::parse_java_source(qualified).program;
        let raw=program.clone();
        assert!(bind_raw_units(&mut[(&mut program,qualified)]).is_empty());
        assert_eq!(program,raw,"qualified inner constructor owner is selected by its actual qualifier, never enclosing imports");
        let Member::Method(method)=&program.types[1].members[0]else{panic!()};
        assert!(matches!(&method.body.as_ref().unwrap().statements[0],Stmt::Return(Some(Expr::New{qualifier:Some(_),ty:JavaType::Named{name,..},..}))if name=="HashSet"));
        let qualified_args="import java.util.HashSet; class Host {class HashSet<T>{HashSet(T value){}}} class P {Object f(Host h){return h.new HashSet<HashSet<Object>>(new HashSet<Object>());}}";
        let mut program=crate::parser::parse_java_source(qualified_args).program;
        assert!(bind_raw_units(&mut[(&mut program,qualified_args)]).is_empty());
        let Member::Method(method)=&program.types[1].members[0]else{panic!()};
        let Stmt::Return(Some(Expr::New{qualifier:Some(_),ty:JavaType::Named{name,args},args:values,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!()};
        assert_eq!(name,"HashSet");
        assert!(matches!(&args[0],JavaType::Named{name,..}if name=="java.util.HashSet"));
        assert!(matches!(&values[0],Expr::New{ty:JavaType::Named{name,..},qualifier:None,..}if name=="java.util.HashSet"));
        let local="import java.util.HashSet; class P {Object f(){return (Runnable)()->{class Local {java.util.HashSet<Object> set;}};}}";
        let mut program=crate::parser::parse_java_source(local).program;
        assert!(!bind_raw_units(&mut[(&mut program,local)]).is_empty(),"a lambda-local declaration cannot borrow its enclosing owner's TYPE proof");
        let source="import java.util.Properties; class P {Properties p;}";
        let mut program=crate::parser::parse_java_source(source).program;
        let raw=program.clone();
        assert!(bind_raw_units(&mut[(&mut program,source)]).is_empty());
        let Member::Field(field)=&program.types[0].members[0]else{panic!()};
        assert_eq!(field.ty,nominal("java.util.Properties".into()),"active native Properties uses its original selected TYPE, not a bare identifier");
        assert_eq!(program.types[0].original_declaration,raw.types[0].original_declaration);
        assert_eq!(program.types[0].source_names,raw.types[0].source_names);
    }
}

#[cfg(test)]
mod properties_qualified_declaration_contracts {
    use super::*;
    fn member_field<'a>(ty:&'a TypeDecl,name:&str)->&'a crate::java_ir::FieldDecl {
        ty.members.iter().find_map(|m|match m{Member::Field(field)if field.name==name=>Some(field),_=>None}).unwrap()
    }
    #[test]
    fn native_properties_is_qualified_but_class_and_method_binders_keep_distinct_identity() {
        let source="import java.util.Properties; class Bound<Properties> {Properties field; java.util.Properties real; Properties read(Properties input){return input;} <Properties> Properties other(Properties input){return input;} java.util.Properties nativeRead(java.util.Properties input){return input;}}";
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let pending=bind_raw_units(&mut[(&mut parsed.program,source)]);
        assert!(pending.is_empty(),"raw Properties TYPE binding: {pending:?}; source={source}");
        let owner=&parsed.program.types[0];
        assert_eq!(member_field(owner,"field").ty,nominal("Properties".into()),"original class binder is not a platform declaration");
        assert_eq!(member_field(owner,"real").ty,nominal("java.util.Properties".into()));
        let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
        let pending=catalog.normalize(&mut parsed.program);
        assert!(pending.is_empty(),"original Properties binder normalization: {pending:?}; source={source}");
        let owner=&parsed.program.types[0];let class_binder=&owner.type_params[0];
        assert_ne!(class_binder,"Properties");
        assert_eq!(member_field(owner,"field").ty,nominal(class_binder.clone()));
        for member in &owner.members {
            let Member::Method(method)=member else{continue;};
            if method.name=="nativeRead" {
                assert_eq!(method.return_type,nominal("java.util.Properties".into()));
                assert_eq!(method.params[0].ty,method.return_type);
            } else {
                let binder=if method.type_params.is_empty(){class_binder}else{assert_ne!(method.type_params[0],*class_binder);&method.type_params[0]};
                assert_ne!(binder,"Properties");assert_eq!(method.return_type,nominal(binder.clone()));assert_eq!(method.params[0].ty,method.return_type);
            }
        }
    }
    #[test]
    fn a_single_properties_binder_is_reserved_without_any_nominal_or_peer_collision() {
        for source in [
            "class ClassOnly<Properties>{Properties field;Properties read(Properties input){return input;}}",
            "class MethodOnly{<Properties> Properties read(Properties input){return input;}}",
        ] {
            let mut program=crate::parser::parse_java_source(source).program;
            assert!(crate::original_binder_body_scopes::OriginalBinderBodyScopes::metadata_without_rename_if_proven(&[&program]).is_none(),
                "reserved Properties binder needs real original root/site rows, not collision-only metadata: {source}");
            let pending=bind_raw_units(&mut[(&mut program,source)]);
            assert!(pending.is_empty(),"raw single Properties binder TYPE binding: {pending:?}; source={source}");
            let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut program);
            let pending=catalog.normalize(&mut program);
            assert!(pending.is_empty(),"single Properties binder normalization: {pending:?}; source={source}");
            let owner=&program.types[0];
            let method=owner.members.iter().find_map(|m|match m{Member::Method(method)=>Some(method),_=>None}).unwrap();
            let names=if owner.type_params.is_empty(){&method.type_params}else{&owner.type_params};
            assert_eq!(names.len(),1);assert_ne!(names[0],"Properties","only one binder; no accidental collision can trigger this rename");
            assert_eq!(method.return_type,nominal(names[0].clone()));assert_eq!(method.params[0].ty,method.return_type);
            if !owner.type_params.is_empty(){assert_eq!(member_field(owner,"field").ty,method.return_type);}
        }
    }
    #[test]
    fn source_java_prefix_properties_keeps_original_source_identity_with_native_peer() {
        let source="import java.util.Properties; class Shadow {static class java {static class util {static class Properties {}}} java.util.Properties own; java.util.Properties read(java.util.Properties input){return input;}} class NativePeer {Properties alias; java.util.Properties exact; Properties read(Properties input){return input;}}";
        let mut program=crate::parser::parse_java_source(source).program;
        let raw=program.clone();let pending=bind_raw_units(&mut[(&mut program,source)]);
        assert!(pending.is_empty(),"source java-prefix Properties selection: {pending:?}; source={source}");
        let source_type=match &raw.types[0].members[0]{Member::Type(java)=>match &java.members[0]{Member::Type(util)=>match &util.members[0]{Member::Type(properties)=>properties,_=>panic!()},_=>panic!()},_=>panic!()};
        let source_binary=&source_type.source_names.as_ref().unwrap().binary;
        assert_ne!(source_binary,"java.util.Properties");
        assert_eq!(member_field(&program.types[0],"own").ty,nominal(source_binary.clone()));
        for name in ["alias","exact"] {assert_eq!(member_field(&program.types[1],name).ty,nominal("java.util.Properties".into()));}
        let Member::Method(source_method)=program.types[0].members.last().unwrap()else{panic!()};
        assert_eq!(source_method.return_type,nominal(source_binary.clone()));assert_eq!(source_method.params[0].ty,source_method.return_type);
        let Member::Method(native_method)=program.types[1].members.last().unwrap()else{panic!()};
        assert_eq!(native_method.return_type,nominal("java.util.Properties".into()));assert_eq!(native_method.params[0].ty,native_method.return_type);
        assert_eq!(program.types[0].original_declaration,raw.types[0].original_declaration);
    }
    #[test]
    fn exact_properties_qname_uses_closed_catalog_and_rejects_binder_or_foreign_prefix() {
        for(source,expected)in[("class P {}",true),("class P<java> {}",false)]{
            let parsed=crate::parser::parse_java_source(source);
            let scopes=OriginalTypeNameScopes::from_original_units_with_type_census(&[&parsed.program],None).unwrap();
            let result=scopes.bind_name("P",None,None,"java.util.Properties",OriginalTypeNameRole::Body);
            assert_eq!(matches!(&result,Ok(OriginalTypeNameBinding::External(name))if name=="java.util.Properties"),expected,
                "actual original namespace result {result:?}; source={source}");
            let foreign=scopes.bind_name("P",None,None,"java.foreign.Properties",OriginalTypeNameRole::Body);
            assert!(foreign.is_err(),"closed QName pair cannot authorize a foreign family: {foreign:?}");
        }
    }

}

#[cfg(test)]
mod owned_anonymous_type_contracts {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use std::{path::PathBuf, sync::Arc};

    const SOURCE: &str = r#"
abstract class LanguageSet { abstract boolean contains(String name); abstract String getAny(); }
class Rule { Rule(String pattern) {} }
class AnonymousTypes {
    static final LanguageSet NONE = new LanguageSet() {
        boolean contains(String name) { return false; }
        String getAny() { return "none"; }
        public String toString() { return "none"; }
    };
    static final LanguageSet ANY = new LanguageSet() {
        boolean contains(String name) { return true; }
        String getAny() { return "any"; }
        public String toString() { return "any"; }
    };
    static Rule parse(String pattern, String location) {
        return new Rule(pattern) {
            private final String loc = location;
            public String toString() { return loc; }
        };
    }
}
"#;
    struct Fixture { root: PathBuf, path: PathBuf, source: String, parsed: crate::parser::ParsedProgram, env: Arc<VerifiedOriginalEnvironment> }
    impl Fixture {
        fn new(source: &str) -> Self {
            let root = std::env::temp_dir().join(format!("owned-anonymous-types-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir(&root).unwrap();
            let path = root.join("AnonymousTypes.java"); std::fs::write(&path, source).unwrap();
            let parsed = crate::parser::parse_java_source(source); assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            let env = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
            }).unwrap());
            Self { root, path, source: source.into(), parsed, env }
        }
        fn context(&self) -> VerifiedOriginalTypeSelectionContext {
            self.env.type_selection_context(&[(self.path.clone(), OriginalTypeUnitRole::Primary, &self.parsed)]).unwrap()
        }
    }
    impl Drop for Fixture { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }
    fn creations(program: &Program) -> Vec<Expr> {
        let mut result = Vec::new();
        for ty in &program.types { for member in &ty.members {
            let mut member = member.clone();
            crate::java_type_substitution::visit_original_anonymous_scope_roots(&mut member, &mut |value| result.push(value.clone()));
        } }
        result
    }
    #[test]
    fn anonymous_type_slots_keep_exact_owner_and_do_not_grant_ready_lifting() {
        let f = Fixture::new(SOURCE); let context = f.context();
        let mut facts = crate::facts::FactSet::default();
        facts.original_anonymous_class_context = Some(f.env.anonymous_class_context(&[(f.path.clone(), &f.parsed)]).unwrap());
        context.clone().validate_companion_contexts(&facts).unwrap();
        let independent = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![f.path.clone()],
            encoding: OriginalEncoding::Utf8, workspace: f.root.join("independent-analysis"),
        }).unwrap());
        facts.original_anonymous_class_context = Some(independent.anonymous_class_context(&[(f.path.clone(), &f.parsed)]).unwrap());
        assert!(context.validate_companion_contexts(&facts).is_err(), "equal bytes cannot combine independent owned executions");
        let identities = [(Some(f.path.as_path()), OriginalTypeUnitRole::Primary)];
        let mut raw = f.parsed.program.clone();
        assert!(!bind_raw_units(&mut [(&mut raw, SOURCE)]).is_empty(), "default route cannot borrow owned anonymous receipts");
        let mut bound = f.parsed.program.clone();
        bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut bound, SOURCE)], Some(OriginalTypeContextBinding { context: &context, units: &identities })).unwrap();
        let before = creations(&f.parsed.program); let after = creations(&bound); assert_eq!(before.len(), 3); assert_eq!(after.len(), 3);
        for (before, after) in before.iter().zip(&after) {
            let (Expr::New { origin: old_origin, args: old_args, qualifier: old_qualifier, body: Some(old_members), .. }, Expr::New { origin, args, qualifier, body: Some(members), .. }) = (before, after) else { panic!("anonymous source construction") };
            assert_eq!(origin, old_origin, "TYPE binding never widens Ready/origin capabilities");
            assert_eq!(args, old_args); assert_eq!(qualifier, old_qualifier);
            for (old, current) in old_members.iter().zip(members) {
                match (old, current) {
                    (Member::Field(old), Member::Field(current)) => { assert_eq!(current.ty, nominal("java.lang.String".into())); assert_eq!(current.initializer, old.initializer); }
                    (Member::Method(old), Member::Method(current)) => {
                        if old.return_type == JavaType::String { assert_eq!(current.return_type, nominal("java.lang.String".into())); }
                        for (old, current) in old.params.iter().zip(&current.params) { if old.ty == JavaType::String { assert_eq!(current.ty, nominal("java.lang.String".into())); } }
                        assert_eq!(current.body, old.body, "declaration authority does not rewrite method values/captures");
                    }
                    _ => panic!("unexpected anonymous member"),
                }
            }
        }
        // Full construction equality, not merely origin identity, owns the lease.
        let inputs = [OriginalTypeSelectionInput { path: Some(f.path.as_path()), role: OriginalTypeUnitRole::Primary, source: SOURCE, program: &f.parsed.program }];
        let census = context.validate_raw_units(&inputs).unwrap(); let unit = census.unit(0).unwrap();
        assert!(unit.anonymous_scope(&before[0]).is_some()); assert!(unit.anonymous_scope(&before[1]).is_some());
        let mut swapped = before[0].clone();
        if let (Expr::New { origin, .. }, Expr::New { origin: other, .. }) = (&mut swapped, &before[1]) { *origin = other.clone(); }
        assert!(unit.anonymous_scope(&swapped).is_none(), "another exact site cannot certify this body");
        let mut changed = before[2].clone();
        if let Expr::New { args, .. } = &mut changed { args.clear(); }
        assert!(unit.anonymous_scope(&changed).is_none(), "attribution cannot certify changed constructor arguments");
        let mut changed = before[0].clone();
        if let Expr::New { body: Some(body), .. } = &mut changed { body.clear(); }
        assert!(unit.anonymous_scope(&changed).is_none(), "attribution cannot certify changed members");
        std::fs::write(&f.path, format!("{}\n// changed", f.source)).unwrap();
        let mut stale = f.parsed.program.clone();
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut stale, SOURCE)], Some(OriginalTypeContextBinding { context: &context, units: &identities })).is_err());
        for creation in creations(&stale) { if let Expr::New { body: Some(body), .. } = creation { for member in body {
            if let Member::Field(field) = member { assert_ne!(field.ty, nominal("java.lang.String".into()), "stale census never publishes owned JDK slots"); }
        } } }
    }
    #[test]
    fn anonymous_local_types_require_exact_original_method_and_local_receipts() {
        let source = r#"/* supplementary UTF16 boundary: 🌍 */ class AnonymousTypes { Object value = new Object() {
            String helper(String input) {
                String text = input;
                if (input.isEmpty()) { String branch = "empty"; } else { String branch = input; }
                String[] values = { input };
                return text;
            }
        }; }"#;
        let f = Fixture::new(source); let context = f.context();
        let identities = [(Some(f.path.as_path()), OriginalTypeUnitRole::Primary)];
        let census = context.validate_raw_units(&[OriginalTypeSelectionInput {
            path: Some(f.path.as_path()), role: OriginalTypeUnitRole::Primary,
            source, program: &f.parsed.program,
        }]).unwrap();
        let unit = census.unit(0).unwrap();
        let creation = creations(&f.parsed.program).remove(0);
        let lease = unit.anonymous_scope(&creation).unwrap();
        let Expr::New { body: Some(members), .. } = &creation else { unreachable!() };
        let method = members.iter().find_map(|member| if let Member::Method(method) = member { Some(method) } else { None }).unwrap();
        let mut locals = Vec::new();
        crate::semantic_analysis::walk_block_stmts(method.body.as_ref().unwrap(), &mut |statement| {
            if matches!(statement, Stmt::VarDecl { .. }) { locals.push(statement.clone()); }
        });
        assert_eq!(locals.len(), 4);
        for local in &locals {
            assert!(lease.method_locals(method).unwrap().local(local).is_some());
            for mutation in 0..6 {
                let mut changed = local.clone();
                let Stmt::VarDecl { original_span, source_name, name, ty, initializer, binding, .. } = &mut changed else { unreachable!() };
                match mutation {
                    0 => source_name.push_str("Changed"),
                    1 => name.push_str("Changed"),
                    2 => *original_span = Default::default(),
                    3 => *ty = JavaType::Primitive(PrimitiveType::Int),
                    4 => *initializer = None,
                    _ => *binding = Some(crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Local, name.clone(), 0)),
                }
                assert!(lease.method_locals(method).unwrap().local(&changed).is_none(), "mutated raw local must not reuse TYPE selection: {mutation}");
            }
            let mut changed_method = method.clone(); changed_method.name.push_str("Changed");
            assert!(lease.method_locals(&changed_method).is_none());
        }
        let mut current = f.parsed.program.clone();
        bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut current, source)],
            Some(OriginalTypeContextBinding { context: &context, units: &identities })).unwrap();
        let creation = creations(&current).remove(0);
        let Expr::New { body: Some(members), .. } = creation else { unreachable!() };
        let method = members.iter().find_map(|member| if let Member::Method(method) = member { Some(method) } else { None }).unwrap();
        let mut observed = Vec::new();
        crate::semantic_analysis::walk_block_stmts(method.body.as_ref().unwrap(), &mut |statement| {
            if let Stmt::VarDecl { ty, .. } = statement { observed.push(ty.clone()); }
        });
        assert_eq!(observed, vec![nominal("java.lang.String".into()), nominal("java.lang.String".into()),
            nominal("java.lang.String".into()), JavaType::Array(Box::new(nominal("java.lang.String".into())))]);
        assert!(matches!(crate::call_plan::NewConstructionKind::for_expression(&creations(&current)[0]),
            crate::call_plan::NewConstructionKind::Anonymous(_)), "TYPE receipts never grant Ready lifting");
    }
    #[test]
    fn anonymous_local_string_spelling_keeps_its_selected_source_class() {
        let source = "class String {} class AnonymousTypes { Object value = new Object() { String value() { String local = null; return local; } }; }";
        let f = Fixture::new(source); let context = f.context();
        let identities = [(Some(f.path.as_path()), OriginalTypeUnitRole::Primary)];
        let mut current = f.parsed.program.clone();
        bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut current, source)],
            Some(OriginalTypeContextBinding { context: &context, units: &identities })).unwrap();
        let creation = creations(&current).remove(0);
        let Expr::New { body: Some(members), .. } = creation else { unreachable!() };
        let Member::Method(method) = &members[0] else { unreachable!() };
        let Stmt::VarDecl { ty, .. } = &method.body.as_ref().unwrap().statements[0] else { unreachable!() };
        assert_eq!(ty, &nominal("String".into()), "selected source class cannot acquire JDK String identity");
        assert_ne!(ty, &nominal("java.lang.String".into()));
    }
    #[test]
    fn anonymous_type_scope_rejects_unproved_binders_body_types_and_nested_namespaces() {
        for source in [
            "class AnonymousTypes { Object value = new Object() { <String> String identity(String input) { return input; } }; }",
            "class AnonymousTypes { Object value = new Object() { String value() { return (String) null; } }; }",
            "class AnonymousTypes { Object value = new Object() { String value() { Runnable action = () -> { String local = \"x\"; }; return \"x\"; } }; }",
            "class AnonymousTypes { Object value = new Object() { class String {} String value; }; }",
        ] {
            let f = Fixture::new(source); let context = f.context(); let identities = [(Some(f.path.as_path()), OriginalTypeUnitRole::Primary)];
            let mut current = f.parsed.program.clone();
            assert!(bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut current, source)], Some(OriginalTypeContextBinding { context: &context, units: &identities })).is_err(), "unsupported anonymous lexical scope must stay pending: {source}");
            for creation in creations(&current) { if let Expr::New { body: Some(body), .. } = creation { for member in body {
                if let Member::Field(field) = member { assert_ne!(field.ty, nominal("java.lang.String".into())); }
            } } }
        }
    }
}

#[cfg(test)]
mod owned_named_local_type_contracts {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use std::{path::PathBuf, sync::Arc};
    struct Fixture { root: PathBuf, path: PathBuf, source: String, parsed: crate::parser::ParsedProgram, environment: Arc<VerifiedOriginalEnvironment> }
    impl Fixture {
        fn new(source: &str) -> Self {
            let root=std::env::temp_dir().join(format!("named-local-types-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir(&root).unwrap();let path=root.join("NamedLocalTypes.java");std::fs::write(&path,source).unwrap();
            let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
            let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
            }).unwrap());
            Self{root,path,source:source.into(),parsed,environment}
        }
        fn context(&self)->VerifiedOriginalTypeSelectionContext {
            self.environment.type_selection_context(&[(self.path.clone(),OriginalTypeUnitRole::Primary,&self.parsed)]).unwrap()
        }
        fn bind(&self,context:&VerifiedOriginalTypeSelectionContext)->Result<Program,Vec<String>> {
            let mut current=self.parsed.program.clone();let identities=[(Some(self.path.as_path()),OriginalTypeUnitRole::Primary)];
            bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,&self.source)],Some(OriginalTypeContextBinding{context,units:&identities})).map(|_|current)
        }
    }
    impl Drop for Fixture {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.root);}}
    fn members(program:&Program)->&[Member] {
        &program.types.iter().find(|ty|ty.name=="NamedLocalTypes").unwrap().members
    }
    fn method<'a>(program:&'a Program,name:&str)->&'a Member {
        members(program).iter().find(|member|matches!(member,Member::Method(method)if method.name==name)).unwrap()
    }
    fn local_types(member:&Member)->Vec<JavaType> {
        callable_local_snapshots(member).into_iter().map(|local|if let Stmt::VarDecl{ty,..}=local{ty}else{unreachable!()}).collect()
    }
    fn no_masks(member:&Member){assert!(!format!("{member:?}").contains("verified-original-named-local"));}
    #[test]
    fn qualified_only_throwable_type_receipts_bind_slots_locals_and_generic_children() {
        let source = r#"import java.nio.InvalidMarkException; import java.util.List;
class NamedLocalTypes {
    InvalidMarkException field;
    List<? extends InvalidMarkException[]> nested;
    NamedLocalTypes(InvalidMarkException input) { InvalidMarkException local=input; }
    InvalidMarkException named(InvalidMarkException input) {
        InvalidMarkException local=input;
        InvalidMarkException absent=null;
        java.nio.InvalidMarkException exact=null;
        List<? super InvalidMarkException[]> nested=null;
        return local;
    }
    { InvalidMarkException initialized=null; }
}"#;
        let fixture=Fixture::new(source); let context=fixture.context();
        let bound=fixture.bind(&context).unwrap();
        let canonical=nominal("java.nio.InvalidMarkException".into());
        let owner=bound.types.iter().find(|ty|ty.name=="NamedLocalTypes").unwrap();
        let field=owner.members.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="field").then_some(f)}else{None}).unwrap();
        assert_eq!(field.ty,canonical);
        let nested=owner.members.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="nested").then_some(f)}else{None}).unwrap();
        assert_eq!(nested.ty,JavaType::Named{name:"List".into(),args:vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(JavaType::Array(Box::new(canonical.clone()))))))]});
        let Member::Method(current)=method(&bound,"named")else{panic!()};
        assert_eq!(current.return_type,canonical);assert_eq!(current.params[0].ty,canonical);
        let types=local_types(method(&bound,"named"));assert_eq!(types.len(),4);
        for ty in &types[..3]{assert_eq!(ty,&canonical);}
        assert_eq!(types[3],JavaType::Named{name:"List".into(),args:vec![JavaType::Wildcard(Some(WildcardBound::Super(Box::new(JavaType::Array(Box::new(canonical.clone()))))))]});
        let ctor=owner.members.iter().find(|m|matches!(m,Member::Constructor(_))).unwrap();
        let Member::Constructor(decl)=ctor else{panic!()};assert_eq!(decl.params[0].ty,canonical);assert_eq!(local_types(ctor),vec![canonical.clone()]);
        let init=owner.members.iter().find_map(|m|if let Member::InstanceInitializer(i)=m{Some(i)}else{None}).unwrap();
        assert!(init.original_initializer_context.is_some(),"actual initializer lease is retained");
        let Stmt::VarDecl{ty,..}=&init.body().statements[0]else{panic!()};assert_eq!(ty,&canonical);
        for member in &owner.members{no_masks(member);}
        // TYPE qualification changes neither null nor actual value expressions.
        let raw=callable_local_snapshots(method(&fixture.parsed.program,"named"));
        let actual=callable_local_snapshots(method(&bound,"named"));
        for(a,b)in raw.iter().zip(&actual){let(Stmt::VarDecl{initializer:a,..},Stmt::VarDecl{initializer:b,..})=(a,b)else{panic!()};assert_eq!(a,b);}
    }
    #[test]
    fn qualified_only_throwable_projection_preserves_source_and_lexical_binders() {
        for source in [
            "class InvalidMarkException {} class NamedLocalTypes {InvalidMarkException field; InvalidMarkException named(InvalidMarkException input){InvalidMarkException local=input;return local;} java.nio.InvalidMarkException exact;}",
            "import java.nio.InvalidMarkException; class NamedLocalTypes<InvalidMarkException> {InvalidMarkException field; InvalidMarkException named(InvalidMarkException input){InvalidMarkException local=input;return local;} <InvalidMarkException> InvalidMarkException other(InvalidMarkException input){return input;} java.nio.InvalidMarkException exact;}",
        ] {
            let fixture=Fixture::new(source);let bound=fixture.bind(&fixture.context()).unwrap();
            let owner=bound.types.iter().find(|ty|ty.name=="NamedLocalTypes").unwrap();
            let field=owner.members.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="field").then_some(f)}else{None}).unwrap();
            assert_ne!(field.ty,nominal("java.nio.InvalidMarkException".into()));
            let Member::Method(current)=method(&bound,"named")else{panic!()};
            assert_eq!(current.return_type,field.ty);assert_eq!(current.params[0].ty,field.ty);assert_eq!(local_types(method(&bound,"named")),vec![field.ty.clone()]);
            let exact=owner.members.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="exact").then_some(f)}else{None}).unwrap();
            assert_eq!(exact.ty,nominal("java.nio.InvalidMarkException".into()));
            if let Some(Member::Method(other))=owner.members.iter().find(|m|matches!(m,Member::Method(v)if v.name=="other")) {assert_eq!(other.return_type,nominal("InvalidMarkException".into()));assert_eq!(other.params[0].ty,other.return_type);}
        }
        // A CLASS graph from another module/name cannot certify the java.base
        // family. This is a refusal test, never a fabricated successful proof.
        let original=nominal("InvalidMarkException".into());
        for(name,module)in [("java.nio.InvalidMarkException","foreign.module"),("foreign.InvalidMarkException","foreign.module")] {
            let graph=OriginalJavaTypeSelection::Declared{binary_name:name.into(),module:module.into(),origin:OriginalSelectedTypeOrigin::Class,enclosing:None,arguments:vec![]};
            let mut current=original.clone();
            assert!(project_platform_declaration_type(&mut current,&original,Some(&graph),"InvalidMarkException",None,&HashMap::new(),"java.nio.InvalidMarkException"));
            assert_eq!(current,original);
        }
    }
    const POSITIVE:&str=r#"/* astral UTF16 boundary: 🌍 */
import java.util.*;
import java.util.function.*;
class NamedLocalTypes {
    NamedLocalTypes(String input) { String local=input; String[] array={input}; HashSet<String> values=null; }
    static String named(String input) {
        String String=input; int string=1;
        Supplier<String> reference=String::trim;
        Object java=input; Supplier<String> head=java::toString;
        if(string==0){String branch=input;}else{String branch="branch";}
        String[] array={input};
        HashSet<String> values=null; java.util.HashSet<String> fully=null;
        return input;
    }
}
"#;
    #[test]
    fn named_method_constructor_locals_bind_exact_slots_and_keep_value_method_references() {
        let fixture=Fixture::new(POSITIVE);let context=fixture.context();
        let bound=fixture.bind(&context).unwrap();
        let raw=method(&fixture.parsed.program,"named");let current=method(&bound,"named");
        let originals=callable_local_snapshots(raw);let selected=callable_local_snapshots(current);assert_eq!(originals.len(),10);assert_eq!(selected.len(),10);
        for(raw,current)in originals.iter().zip(&selected){
            assert!(local_declaration_identity_matches(current,raw));
            let(Stmt::VarDecl{initializer:a,..},Stmt::VarDecl{initializer:b,..})=(current,raw)else{unreachable!()};
            assert_eq!(a,b,"declaration TYPE lease never rewrites initializer/value targets");
        }
        let types=local_types(current);
        assert_eq!(types[0],nominal("java.lang.String".into()));assert_eq!(types[1],JavaType::Primitive(PrimitiveType::Int));
        for index in [2,4]{let JavaType::Named{args,..}=&types[index]else{panic!()};assert_eq!(args,&vec![nominal("java.lang.String".into())]);}
        for index in [5,6]{assert_eq!(types[index],nominal("java.lang.String".into()));}
        assert_eq!(types[7],JavaType::Array(Box::new(nominal("java.lang.String".into()))));
        for index in [8,9]{assert_eq!(types[index],JavaType::Named{name:"java.util.HashSet".into(),args:vec![nominal("java.lang.String".into())]});}
        let ctor=members(&bound).iter().find(|member|matches!(member,Member::Constructor(_))).unwrap();
        assert_eq!(local_types(ctor),vec![nominal("java.lang.String".into()),JavaType::Array(Box::new(nominal("java.lang.String".into()))),JavaType::Named{name:"java.util.HashSet".into(),args:vec![nominal("java.lang.String".into())]}]);
        for member in members(&bound){no_masks(member);}
        let mut default=fixture.parsed.program.clone();assert!(!bind_raw_units(&mut[(&mut default,POSITIVE)]).is_empty(),"owned local receipts never leak into JVM-free wildcard lookup");
    }
    #[test]
    fn named_local_source_shadow_never_acquires_platform_identity() {
        let source="import java.util.*; class String {} class HashSet<T>{} class NamedLocalTypes { NamedLocalTypes(){String text=null;HashSet<String> values=null;} String named(){String text=null;HashSet<String> values=null;return text;} }";
        let fixture=Fixture::new(source);let bound=fixture.bind(&fixture.context()).unwrap();
        for member in members(&bound){
            for ty in local_types(member){match ty{
                JavaType::Named{name,args}if name=="HashSet"=>assert_eq!(args,vec![nominal("String".into())]),
                value=>assert_eq!(value,nominal("String".into())),
            }}no_masks(member);
        }
    }
    #[test]
    fn named_local_receipts_do_not_erase_allocations_casts_qualifiers_or_nested_scope_demands() {
        let source=r#"import java.util.*; class NamedLocalTypes extends java.text.MessageFormat {
            NamedLocalTypes(String input){super(input);String local=input;Object value=new String(input);}
            String allocation(String input){String local=input;return new String(input);}
            Object array(String input){String local=input;return new String[]{input};}
            String cast(String input){String local=input;return (String)input;}
            String qualifier(String input){String local=input;return String.valueOf(input);}
            String lambda(String input){String local=input;Runnable value=()->{String nested=input;};return input;}
            String anonymous(String input){String local=input;Object value=new Object(){String text(){String nested=input;return new String(nested);}};return input;}
        }"#;
        let fixture=Fixture::new(source);let full_context=fixture.context();
        let context=full_context.without_callable_body_type_selections();let identities=[(Some(fixture.path.as_path()),OriginalTypeUnitRole::Primary)];
        let mut current=fixture.parsed.program.clone();
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,source)],Some(OriginalTypeContextBinding{context:&context,units:&identities})).is_err());
        for member in members(&current){
            if matches!(member,Member::Method(_)|Member::Constructor(_)){
                assert!(matches!(local_types(member).first(),Some(JavaType::Unknown(name))if name=="__PendingOriginalStringType"),"unproved body cannot publish isolated local authority: {member:?}");no_masks(member);
            }
        }
        // The same original analysis now has a distinct named-callable
        // channel. Its exact expression sites may complete these bodies;
        // declaration/local receipts alone above still cannot do so.
        let mut full=fixture.parsed.program.clone();
        let full_result=bind_raw_units_with_receipt_and_original_type_context(
            &mut[(&mut full,source)],Some(OriginalTypeContextBinding{context:&full_context,units:&identities}));
        assert!(full_result.is_err(),"unsupported nested scopes remain pending even with authentic named-callable sites");
        for member in members(&full) {
            let supported=match member {
                Member::Constructor(_)=>true,
                Member::Method(method)=>matches!(method.name.as_str(),"allocation"|"array"|"cast"|"qualifier"),
                _=>false,
            };
            if supported {
                assert_eq!(local_types(member).first(),Some(&nominal("java.lang.String".into())),
                    "only independently proved named bodies complete their local scope: {member:?}");
                let body=match member {Member::Method(method)=>method.body.as_ref(),Member::Constructor(ctor)=>ctor.body.as_ref(),_=>None}.unwrap();
                let mut native_site=false;
                crate::semantic_analysis::walk_block_exprs(body,&mut|expr|match expr {
                    Expr::New{ty,..}|Expr::Cast{ty,..}=>native_site|=*ty==nominal("java.lang.String".into()),
                    Expr::ArrayCreation{element_type,..}=>native_site|=*element_type==nominal("java.lang.String".into()),
                    Expr::Call{receiver:Some(receiver),name,..}if name=="value_of"||name=="valueOf"=>native_site|=matches!(receiver.as_ref(),Expr::Var(name, _)if name=="String"),
                    _=>{},
                });
                assert!(native_site,"new/array/cast/qualifier proof must preserve its actual expression site: {member:?}");
            }
            no_masks(member);
        }
        let anonymous=method(&full,"anonymous");
        assert!(matches!(local_types(anonymous).first(),Some(JavaType::Unknown(name))if name=="__PendingOriginalStringType"),
            "named-callable proof never authorizes the anonymous method body");
        // A uniform, proved lexical frame remains an independent route for
        // expression TYPE uses. The negative above needs the actually unknown
        // inherited namespace, not merely another pending member in the file.
        let lexical_source=r#"class NamedLocalTypes {
            NamedLocalTypes(String input){String local=input;Object value=new String(input);}
            String lexical(String input){String local=input;String[] array=new String[]{input};return (String)String.valueOf(local);}
        }"#;
        let lexical=Fixture::new(lexical_source);let bound=lexical.bind(&lexical.context()).unwrap();
        for member in members(&bound){
            if matches!(member,Member::Method(_)|Member::Constructor(_)){
                assert_eq!(local_types(member).first(),Some(&nominal("java.lang.String".into())),"existing lexical expression proof stays valid");no_masks(member);
            }
        }

    }
    #[test]
    fn named_local_plan_preserves_exact_current_census_identity_and_slot_alignment() {
        let fixture=Fixture::new(POSITIVE);let context=fixture.context();let identities=[(Some(fixture.path.as_path()),OriginalTypeUnitRole::Primary)];
        let inputs=[OriginalTypeSelectionInput{path:Some(fixture.path.as_path()),role:OriginalTypeUnitRole::Primary,source:POSITIVE,program:&fixture.parsed.program}];
        let census=context.validate_raw_units(&inputs).unwrap();let unit=census.unit(0).unwrap();let original=method(&fixture.parsed.program,"named");
        let source_names=original_source_type_names(&[fixture.parsed.program.clone()]);
        let mut changed=original.clone();let body=callable_body_mut(&mut changed).unwrap();
        let mut slots=0;visit_callable_local_declarations(&mut body.statements,&mut|statement|{
            if slots==0{if let Stmt::VarDecl{source_name,..}=statement{source_name.push_str("Changed");}}slots+=1;
        });
        let before=changed.clone();let(_,plan,aligned)=prepare_named_local_types(&mut changed,original,Some(&unit),&source_names,NamedLocalTypeFamily::String);
        assert!(!aligned&&plan.is_empty());assert_eq!(changed,before,"an ordinal cannot replace exact local declaration identity");
        for bad in [vec![(Some(fixture.path.as_path()),OriginalTypeUnitRole::Context)],vec![identities[0],identities[0]]]{
            let mut current=fixture.parsed.program.clone();assert!(bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,POSITIVE)],Some(OriginalTypeContextBinding{context:&context,units:&bad})).is_err());
        }
        let mut current=fixture.parsed.program.clone();if let Member::Method(method)=current.types[0].members.iter_mut().find(|member|matches!(member,Member::Method(_))).unwrap(){method.name.push_str("Changed");}
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,POSITIVE)],Some(OriginalTypeContextBinding{context:&context,units:&identities})).is_err());
        std::fs::write(&fixture.path,format!("{POSITIVE}\n// stale")).unwrap();let mut current=fixture.parsed.program.clone();
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,POSITIVE)],Some(OriginalTypeContextBinding{context:&context,units:&identities})).is_err());
    }
}

#[cfg(test)]
mod parent_declaration_owner_transport_contracts {
    use super::*;

    #[test]
    fn authenticated_iterator_header_survives_an_incomplete_sibling_scope() {
        use crate::instantiated_native_ancestry::BoundOwner;
        use crate::original_java_authority::{
            OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
        };

        let source = r#"
import java.util.Iterator;
abstract class Cursor implements Iterator<String>, java.io.Serializable {}
abstract class Raw implements Iterator, java.io.Serializable {}
class Foreign {
    interface Iterator<T> {}
    abstract class Cursor implements Iterator<String>, java.io.Serializable {}
}
"#;
        let root = std::env::temp_dir().join(format!("original-iterator-header-{}-{}",
            std::process::id(), std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("Cursors.java");
        std::fs::write(&path, source).unwrap();
        let jdk_home = std::env::var_os("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
        let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(
            &OwnedOriginalAnalysisRequest {
                jdk_home,
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            },
        ).unwrap());
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let role = OriginalTypeUnitRole::Primary;
        let context = environment.type_selection_context(&[(path.clone(), role, &parsed)]).unwrap();
        let hierarchy = context.validate_raw_units(&[OriginalTypeSelectionInput {
            path: Some(path.as_path()), role, source, program: &parsed.program,
        }]).unwrap().hierarchy_owners();
        assert!(capture_raw_parent_declaration_owners(&[(&mut parsed.program, source)], None).is_empty());
        let records = capture_raw_parent_declaration_owners(
            &[(&mut parsed.program, source)], Some(&hierarchy),
        );
        let [record] = records.as_slice() else { panic!("expected one owned Iterator header: {records:?}"); };
        assert_eq!(record.names.canonical, "Cursor");
        assert_eq!(record.owner, BoundOwner::External("java.util.Iterator".into()));
        assert_eq!((record.position, record.parent_count), (0, 2));
        assert!(record.authenticated_arguments.is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn raw_parent_owner_survives_string_preparation_and_keeps_unit_scope() {
        let source="import java.util.Spliterator; abstract class Cursor implements Spliterator<String> {}";
        let peer="import foreign.Spliterator; class Peer {}";
        let mut first=crate::parser::parse_java_source(source).program;
        let mut second=crate::parser::parse_java_source(peer).program;
        let receipt=bind_raw_units_with_receipt(&mut[(&mut first,source),(&mut second,peer)]).unwrap();
        assert!(first.types[0].implements[0].contains("java.lang.String"),"exercise actual header rewrite");
        let names=first.types[0].source_names.clone().unwrap();
        for(unit,text)in [(&mut first,source),(&mut second,peer)] {crate::prepare_program_after_parse(unit,text);}
        let mut namespace=Program::default();crate::merge_program_context(&mut namespace,first.clone());crate::merge_program_context(&mut namespace,second.clone());
        let saved=receipt.seal_prepared(&namespace,&[&first,&second],PreparedNamespaceMerge::Empty).unwrap();
        assert_eq!(saved.original_parent_declaration_owner(&names,0,1),Some(&crate::instantiated_native_ancestry::BoundOwner::Native(crate::instantiated_native_ancestry::NativeFacet::Object)));
        assert!(saved.original_parent_declaration_owner(&names,1,1).is_none());
        assert!(saved.original_parent_declaration_owner(&names,0,2).is_none());
        let mut foreign=names.clone();foreign.binary.push_str("Foreign");
        assert!(saved.original_parent_declaration_owner(&foreign,0,1).is_none());
        let mut changed=namespace.clone();changed.types[0].implements[0]="foreign.Spliterator<String>".into();
        assert!(crate::resolve::source_symbols_from_prepared_original_types(&changed,saved).is_err(),"carried original owner cannot authorize a changed published namespace");
    }
    #[test]
    fn failed_raw_census_cannot_publish_captured_parent_owners() {
        let source="import java.util.Spliterator; abstract class Cursor implements Spliterator<String> {}";
        let mut stale=crate::parser::parse_java_source(source).program;
        stale.types[0].implements[0]="java.util.Spliterator<Integer>".into();
        assert!(bind_raw_units_with_receipt(&mut[(&mut stale,source)]).is_err(),"atomic original census failure discards candidate parent owners");
    }
}


#[cfg(test)]
mod owned_source_header_namespace_contracts {
    use super::*;
    use crate::original_java_authority::{OwnedOriginalAnalysisRequest, OriginalEncoding,
        VerifiedOriginalEnvironment};
    use std::{path::PathBuf, sync::Arc};

    // Exact bytes from the eleven independently javac/javap-measured A165
    // namespace inputs. Tests execute the real original-authority route.
    const CASES: &[(&str, bool, &[(&str, &str)])] = &[
        ("qualified_source_supplier", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; import java.util.HashSet; public class Outer { public static abstract class Builder implements q.api.Builder<String> { Object make(){ return new HashSet<>(); } } }
"####),
        ]),
        ("qualified_source_generic_array_arg", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; import java.util.HashSet; public class Outer { public static abstract class Child<U extends CharSequence> implements q.api.Builder<U[]> { Object make(){ return new HashSet<>(); } } }
"####),
        ]),
        ("lexical_prefix_selects_member", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; public class Outer { public static class q { public static class api { public interface Builder<T> extends java.util.function.Supplier<T> {} } } public static abstract class Child implements q.api.Builder<String> {} }
"####),
        ]),
        ("lexical_prefix_missing_member_rejects", false, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; public class Outer { public static class q {} public static abstract class Child implements q.api.Builder<String> {} }
"####),
        ]),
        ("type_binder_prefix_rejects", false, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; public class Outer<q> { public abstract class Child implements q.api.Builder<String> {} }
"####),
        ]),
        ("imported_type_prefix_selects_member", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("shadow/q.java", r####"package shadow; public class q { public static class api { public interface Builder<T> extends java.util.function.Supplier<T> {} } }
"####),
            ("p/Outer.java", r####"package p; import shadow.q; public class Outer { public static abstract class Child implements q.api.Builder<String> {} }
"####),
        ]),
        ("imported_type_prefix_missing_member_rejects", false, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("shadow/q.java", r####"package shadow; public class q {}
"####),
            ("p/Outer.java", r####"package p; import shadow.q; public class Outer { public static abstract class Child implements q.api.Builder<String> {} }
"####),
        ]),
        ("inaccessible_source_parent_rejects", false, &[
            ("hidden/Hidden.java", r####"package hidden; interface Hidden<T> extends java.util.function.Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; public abstract class Outer implements hidden.Hidden<String> {}
"####),
        ]),
        ("own_member_not_in_header_scope", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}
"####),
            ("p/Outer.java", r####"package p; import java.util.HashSet; public abstract class Outer implements q.api.Builder<String> { public static class q {} Object make(){ return new HashSet<>(); } }
"####),
        ]),
        ("known_class_unknown_namespace_stays_pending", true, &[
            ("p/Outer.java", r####"package p; import java.util.HashSet; public abstract class Outer extends java.awt.Component { Object make(){ return new HashSet<>(); } }
"####),
        ]),
        ("inherited_source_member_keeps_precedence", true, &[
            ("q/api/Builder.java", r####"package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> { interface HashSet {} }
"####),
            ("p/Outer.java", r####"package p; import java.util.HashSet; public class Outer { public static abstract class Child implements q.api.Builder<String> { HashSet value(){ return null; } } }
"####),
        ]),
    ];
    struct Fixture {
        root: PathBuf, paths: Vec<PathBuf>, sources: Vec<String>,
        parsed: Vec<crate::parser::ParsedProgram>,
    }
    impl Fixture {
        fn new(name: &str) -> Self {
            let (_, _, sources) = CASES.iter().find(|(case, _, _)| *case == name).unwrap();
            let root = std::env::temp_dir().join(format!("owned-source-header-{}-{}",
                std::process::id(), std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir(&root).unwrap();
            let mut paths = Vec::new(); let mut texts = Vec::new(); let mut parsed = Vec::new();
            for (relative, source) in *sources {
                let path = root.join(relative); std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, source).unwrap();
                let unit = crate::parser::parse_java_source(source);
                assert!(!unit.diagnostics.has_errors(), "{name}: {:?}", unit.diagnostics);
                paths.push(path); texts.push((*source).to_string()); parsed.push(unit);
            }
            Self { root, paths, sources: texts, parsed }
        }
        fn role(&self, index: usize) -> OriginalTypeUnitRole {
            if self.paths[index].ends_with("p/Outer.java") { OriginalTypeUnitRole::Primary }
            else { OriginalTypeUnitRole::Context }
        }
        fn environment(&self) -> Result<Arc<VerifiedOriginalEnvironment>, String> {
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
                source_files: self.paths.clone(), encoding: OriginalEncoding::Utf8,
                workspace: self.root.join("analysis"),
            }).map(Arc::new)
        }
        fn context(&self) -> VerifiedOriginalTypeSelectionContext {
            self.environment().expect("original Java accepted this measured input")
                .type_selection_context(&self.parsed.iter().enumerate().map(|(i, unit)|
                    (self.paths[i].clone(), self.role(i), unit)).collect::<Vec<_>>()).unwrap()
        }
        fn inputs(&self) -> Vec<OriginalTypeSelectionInput<'_>> {
            self.parsed.iter().enumerate().map(|(i, unit)| OriginalTypeSelectionInput {
                path: Some(self.paths[i].as_path()), role: self.role(i),
                source: self.sources[i].as_str(), program: &unit.program,
            }).collect()
        }
        fn bind(&self, context: Option<&VerifiedOriginalTypeSelectionContext>) -> Result<Vec<Program>, Vec<String>> {
            let mut current = self.parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
            let identities = self.paths.iter().enumerate().map(|(i, path)|
                (Some(path.as_path()), self.role(i))).collect::<Vec<_>>();
            let result = {
                let mut units = current.iter_mut().zip(&self.sources)
                    .map(|(program, source)|(program, source.as_str())).collect::<Vec<_>>();
                bind_raw_units_with_receipt_and_original_type_context(&mut units,
                    context.map(|context| OriginalTypeContextBinding { context, units: &identities }))
                    .map(|_| ())
            };
            result.map(|_|current)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); }
    }
    fn births(programs: &[Program]) -> Vec<JavaType> {
        let mut types = Vec::new();
        fn visit(ty: &TypeDecl, types: &mut Vec<JavaType>) {
            for member in &ty.members {
                match member {
                    Member::Type(child) => visit(child, types),
                    Member::Method(method) => if let Some(body) = &method.body {
                        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                            if let Expr::New { ty, .. } = expr { types.push(ty.clone()); }
                        });
                    },
                    _ => {},
                }
            }
        }
        for program in programs { for ty in &program.types { visit(ty, &mut types); } }
        types
    }
    fn headers(programs: &[Program]) -> Vec<(String, Option<String>, Vec<String>)> {
        fn visit(ty: &TypeDecl, out: &mut Vec<(String, Option<String>, Vec<String>)>) {
            out.push((ty.source_names.as_ref().unwrap().canonical.clone(),
                ty.extends.clone(), ty.implements.clone()));
            for member in &ty.members { if let Member::Type(child) = member { visit(child, out); } }
        }
        let mut out = Vec::new();
        for program in programs { for ty in &program.types { visit(ty, &mut out); } }
        out
    }

    #[test]
    fn owned_source_header_package_supplier_closes_only_current_raw_namespace() {
        let f = Fixture::new("qualified_source_supplier");
        assert!(f.bind(None).is_err(), "default entry cannot mint package-prefix authority");
        let context = f.context(); let programs = f.bind(Some(&context)).unwrap();
        assert!(births(&programs).iter().any(|ty| matches!(ty,
            JavaType::Named { name, args } if name == "java.util.HashSet" && args.is_empty())));
    }

    #[test]
    fn owned_source_header_generic_arguments_and_original_header_text_survive() {
        let f = Fixture::new("qualified_source_generic_array_arg");
        let before = f.parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let context = f.context(); let after = f.bind(Some(&context)).unwrap();
        assert_eq!(headers(&before), headers(&after));
        assert!(headers(&after).iter().any(|(_, _, parents)|
            parents.iter().any(|header| header.contains("q.api.Builder<U[]>"))));
    }

    #[test]
    fn owned_source_header_lexical_and_imported_type_prefixes_keep_precedence() {
        for name in ["lexical_prefix_selects_member", "imported_type_prefix_selects_member",
            "own_member_not_in_header_scope"] {
            let f = Fixture::new(name); let context = f.context();
            assert!(f.bind(Some(&context)).is_ok(), "{name}");
        }
    }

    #[test]
    fn owned_source_header_inherited_source_member_never_becomes_native_hash_set() {
        let f = Fixture::new("inherited_source_member_keeps_precedence");
        let context = f.context(); let programs = f.bind(Some(&context)).unwrap();
        let outer = programs.iter().find(|program| program.package.as_deref() == Some("p"))
            .unwrap().types.iter().find(|ty| ty.name == "Outer").unwrap();
        let child = outer.members.iter().find_map(|member| match member {
            Member::Type(child) if child.source_names.as_ref().is_some_and(|names|
                names.canonical == "p.Outer.Child") => Some(child), _ => None,
        }).unwrap();
        let value = child.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "value" => Some(method), _ => None,
        }).unwrap();
        assert_eq!(value.return_type, JavaType::Named {
            name: "q.api.Builder$HashSet".into(), args: vec![],
        });
        assert_ne!(value.return_type, JavaType::Named {
            name: "java.util.HashSet".into(), args: vec![],
        });
    }

    #[test]
    fn owned_source_header_class_owner_does_not_grant_external_namespace_inventory() {
        let f = Fixture::new("known_class_unknown_namespace_stays_pending");
        let context = f.context();
        assert!(f.bind(Some(&context)).is_err(), "SOURCE-only bridge cannot admit java.awt.Component");
    }

    #[test]
    fn owned_source_header_measured_invalid_prefix_and_access_inputs_mint_no_context() {
        for (name, accepted, _) in CASES {
            if *accepted { continue; }
            let f = Fixture::new(name);
            assert!(f.environment().is_err(), "invalid original namespace cannot mint authority: {name}");
        }
    }

    #[test]
    fn owned_source_header_stale_foreign_and_incomplete_receipts_are_rejected() {
        let f = Fixture::new("qualified_source_supplier"); let context = f.context();
        let foreign = Fixture::new("qualified_source_supplier");
        assert!(foreign.bind(Some(&context)).is_err(), "foreign paths cannot borrow identical source bytes");
        let inputs = f.inputs(); let census = context.validate_raw_units(&inputs).unwrap();
        let bad_roles = f.paths.iter().map(|path| (Some(path.as_path()), OriginalTypeUnitRole::Context))
            .collect::<Vec<_>>();
        let mut role_current = f.parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let mut role_units = role_current.iter_mut().zip(&f.sources)
            .map(|(program, source)|(program, source.as_str())).collect::<Vec<_>>();
        assert!(bind_raw_units_with_receipt_and_original_type_context(&mut role_units,
            Some(OriginalTypeContextBinding { context: &context, units: &bad_roles })).is_err(),
            "changed original role cannot borrow a validated header census");
        let refs = f.parsed.iter().map(|unit|&unit.program).collect::<Vec<_>>();
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&refs, Some(&census)).is_ok());
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&refs[..1], Some(&census)).is_err());
        let mut reordered = refs.clone(); reordered.reverse();
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&reordered, Some(&census)).is_err());
        let mut changed = f.parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let outer = changed.iter_mut().flat_map(|unit|&mut unit.types)
            .find(|ty|ty.name == "Outer").unwrap();
        let child = outer.members.iter_mut().find_map(|member| match member {
            Member::Type(child) if child.name == "Builder" => Some(child), _ => None,
        }).unwrap();
        child.implements[0] = "q.api.Builder<Object>".into();
        let changed_refs = changed.iter().collect::<Vec<_>>();
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&changed_refs, Some(&census)).is_err(),
            "copied declaration IDs cannot hide changed header arguments");
        std::fs::write(&f.paths[0], format!("{}\n// changed", f.sources[0])).unwrap();
        assert!(f.bind(Some(&context)).is_err(), "stale source file invalidates complete original authority");
    }
}

#[cfg(test)]
#[path = "original_date_type_binding_tests.rs"]
mod original_date_type_binding_contracts;

#[cfg(test)]
#[path = "original_url_type_binding_tests.rs"]
mod original_url_type_binding_contracts;

#[cfg(test)]
mod raw_parser_policy_contracts {
    use super::*;
    #[test]
    fn namespace_census_accepts_both_exact_raw_policies_and_rejects_hybrid() {
        let source = "class Owner { int initial = 1; int copy = initial; int second = initial; }";
        let native = crate::parser::parse_java_source(source).program;
        let jvm = crate::parser::parse_java_source_for_jvm(source).program;
        for program in [&native, &jvm] {
            assert!(OriginalTypeNameScopes::from_original_units(&[program]).is_ok());
            assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&[program], None).is_ok());
        }
        let mut hybrid = jvm.clone();
        let Member::Field(field) = &mut hybrid.types[0].members[1] else { panic!("copy field") };
        let Some(Expr::Var(_, origin)) = field.initializer.as_mut() else { panic!("field variable RHS") };
        *origin = Default::default();
        assert_ne!(hybrid, native, "one remaining stamped use excludes the complete Native image");
        assert_ne!(hybrid, jvm, "one cleared use excludes the complete JVM image");
        assert!(OriginalTypeNameScopes::from_original_units(&[&hybrid]).is_err());
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&[&hybrid], None).is_err());

        let mut changed = jvm.clone();
        let Member::Field(field) = &mut changed.types[0].members[1] else { panic!("copy field") };
        let Some(Expr::Var(name, _)) = field.initializer.as_mut() else { panic!("field variable RHS") };
        *name = "other".into();
        assert!(OriginalTypeNameScopes::from_original_units_with_type_census(&[&changed], None).is_err());
    }

    #[test]
    fn jvm_raw_source_method_and_field_only_units_reach_prepared_source_context() {
        let sources = [
            "class Cell {} class Named<Cell> { Cell item; Cell echo(Cell input){Cell local=input;return local;} }",
            "class FieldOnly { int initial=3; int copy=initial; int second=initial; }",
        ];
        let mut programs = sources.iter().map(|source| crate::parser::parse_java_source_for_jvm(source).program).collect::<Vec<_>>();
        let receipt = {
            let mut units=programs.iter_mut().zip(sources).map(|(program,source)|(program,source)).collect::<Vec<_>>();
            bind_raw_units_with_receipt(&mut units).unwrap()
        };
        for (program,source) in programs.iter_mut().zip(sources) { crate::prepare_program_after_parse(program,source); }
        {
            let mut units=programs.iter_mut().collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units { assert!(binders.normalize(unit).is_empty()); }
        }
        let mut namespace=Program::default();
        for program in &programs { crate::merge_program_context(&mut namespace,program.clone()); }
        let inputs=programs.iter().collect::<Vec<_>>();
        let prepared=receipt.seal_prepared(&namespace,&inputs,PreparedNamespaceMerge::Empty).unwrap();
        assert_eq!(prepared.raw_value_origin_policies(), &sources.map(|source|(source.to_owned(),true)));
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared).unwrap();
        assert!(symbols.prepared_original_type_replay().is_some());
        let mut hybrid=crate::parser::parse_java_source_for_jvm(sources[1]).program;
        let Member::Field(field)=&mut hybrid.types[0].members[1] else { panic!("copy field") };
        let Some(Expr::Var(_,origin))=field.initializer.as_mut() else { panic!("field RHS") };
        *origin=Default::default();
        assert_ne!(hybrid, crate::parser::parse_java_source(sources[1]).program);
        assert_ne!(hybrid, crate::parser::parse_java_source_for_jvm(sources[1]).program);
        assert!(bind_raw_units_with_receipt(&mut[(&mut hybrid,sources[1])]).is_err());
    }

    #[test]
    fn jvm_raw_compatibility_merge_chooses_complete_source_image_before_preparation() {
        // First root has no value expressions; later root must still select the
        // complete stamped product rather than mixing per-declaration policies.
        let sources=["class Empty {} class First { int value=1; int copy=value; }", "class Second { int value=2; int copy=value; }"];
        let mut merged=Program::default();
        for source in sources { crate::merge_program_context(&mut merged,crate::parser::parse_java_source_for_jvm(source).program); }
        assert!(bind_exact_raw_merged_program(&mut merged).unwrap().is_empty());
        for (source, requires_replanning) in [
            ("class Original { static class String {} String field; String echo(String input){return input;} }", true),
            ("class Original { String echo(String input){return input;} }", false),
        ] {
            for raw in [crate::parser::parse_java_source(source).program,crate::parser::parse_java_source_for_jvm(source).program] {
                assert_eq!(raw_type_interpretation_requires_replanning(&raw).is_some(), requires_replanning, "{source}");
            }
        }
    }

    #[test]
    fn field_only_units_capture_actual_exact_raw_parser_policies() {
        let native_source = "class Native { int initial = 1; int copy = initial; }";
        let jvm_source = "class Jvm { int initial = 2; int copy = initial; }";
        let mut native = crate::parser::parse_java_source(native_source).program;
        let mut jvm = crate::parser::parse_java_source_for_jvm(jvm_source).program;
        let receipt = bind_raw_units_with_receipt(&mut [
            (&mut native, native_source),
            (&mut jvm, jvm_source),
        ])
        .unwrap();
        assert_eq!(
            receipt.raw_value_origin_policies,
            vec![(native_source.into(), false), (jvm_source.into(), true)]
        );
        let mut merged = Program::default();
        crate::merge_program_context(&mut merged, native.clone());
        crate::merge_program_context(&mut merged, jvm.clone());
        let prepared = receipt
            .seal_prepared(&merged, &[&native, &jvm], PreparedNamespaceMerge::Empty)
            .unwrap();
        assert_eq!(
            prepared.raw_value_origin_policies(),
            &[(native_source.into(), false), (jvm_source.into(), true)]
        );
    }
}

#[cfg(test)]
#[path = "original_platform_callable_type_contracts.rs"]
mod platform_callable_type_contracts;
