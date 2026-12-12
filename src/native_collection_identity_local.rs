//! Retain a selected SOURCE result in a List local observed only by identity.
use crate::{
    diagnostics::Span,
    facts::FactSet,
    java_ir::{BinaryOp, CallKind, Expr, JavaType, Literal, Member, MethodDecl, Stmt, TypeDecl},
    original_java_authority::{
        FieldSiteKind, InvocationMode, OriginalExecutableContext, OriginalFieldSiteId,
        OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, source_declaration_sites,
    },
    original_string_type_binding::{PreparedConstructorBodyScope, PreparedOriginalTypeReplay},
    representation::RepresentationPlan,
    rust_ir::RustType,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};

pub(crate) fn is_stock_string_list(graph: &OriginalJavaTypeSelection) -> bool {
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        module,
        origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None,
        arguments,
    } = graph
    else {
        return false;
    };
    binary_name == "java.util.List"
        && module == "java.base"
        && matches!(arguments.as_slice(), [element] if element.is_jdk_string())
}

/// Keep the concrete owning carrier supplied by normal call lowering. The
/// caller lowers the original expression in that output slot before publishing
/// the returned local shape. This grants no List operation or general upcast.
pub(crate) fn select(
    owner: &TypeDecl,
    method: &MethodDecl,
    local: &Stmt,
    source_result: &RustSlotShape,
    prepared: &PreparedOriginalTypeReplay,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let Stmt::VarDecl {
        ty,
        name,
        source_name,
        original_span,
        binding: Some(_),
        initializer: Some(initializer),
        ..
    } = local
    else {
        return None;
    };
    let Expr::Call {
        resolved: Some(call),
        ..
    } = initializer
    else {
        return None;
    };
    if representations.world_plan().is_jvm()
        || source_result.ownership != OwnershipShape::Owned
        || source_result.dispatch != DispatchShape::Concrete
        || source_result.view != ViewShape::Native
        || call.kind != CallKind::Static
        || call.invocation.is_none()
        || !call.invocation_is_consistent()
        || !crate::native_operation_backend::default_owner("java.util.List", facts)
    {
        return None;
    }

    let types = prepared.member_type_transport_scope(prepared.namespace())?;
    let graph = types.local_declaration_graph(scope, owner, method, local)?;
    if !is_stock_string_list(graph) {
        return None;
    }
    let origin = method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    let context = OriginalExecutableContext::NamedCallable(origin.clone());
    let original_source = origin.original_source_arc();
    let raw_name = crate::parser::original_local_declarator_name(&original_source, *original_span)?;
    if crate::parser::expression_identifier_name(&raw_name) != *source_name {
        return None;
    }
    let selected = scope.method_selection(owner, initializer).ok().flatten()?;
    let selected = selected.original_selection();
    let (target_owner, target_method) = crate::java_signature::resolved_source_method_decl(
        scope.current_program(),
        &owner.name,
        call,
    )?;
    let target_owner_id = target_owner
        .source_names
        .as_ref()?
        .original_declaration
        .as_ref()?;
    let target_method_id = target_method
        .original_type_context
        .as_ref()?
        .named_declaration_at(target_method.span, "method_declaration")?;
    if selected.context() != &context
        || selected.invocation_mode() != InvocationMode::Static
        || selected.declared_varargs()
        || selected.target_origin() != "SOURCE_DECLARED"
        || selected.target_source_owner() != Some(target_owner_id)
        || selected.target_source_declaration() != Some(target_method_id)
        || !target_method_id.is_direct_method_of(target_owner_id)
    {
        return None;
    }

    let declarations = source_declaration_sites(scope.current_program());
    let mut result_owners = declarations
        .iter()
        .map(|site| site.owner())
        .filter(|candidate| {
            let Some(names) = &candidate.source_names else {
                return false;
            };
            let descriptor = format!("L{};", names.binary.replace('.', "/"));
            selected.invocation_result_descriptor() == descriptor
                && names_original_source_result(candidate, &source_result.java_ty)
                && names_original_source_result(candidate, &call.return_type)
        });
    let result_owner = result_owners.next()?;
    if result_owners.next().is_some() || !scope.contains_current_type(result_owner) {
        return None;
    }
    facts
        .native_array_list_parent_layouts
        .lookup(result_owner, facts)?;
    let result_binary = &result_owner.source_names.as_ref()?.binary;
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        source_result,
        facts,
        representations,
    );
    let payload = match &rendered {
        RustType::Option(inner) => inner.as_ref(),
        value => value,
    };
    if !matches!(payload, RustType::Generic { base, args }
        if matches!(base.as_str(), "std::rc::Rc" | "std::sync::Arc") && args.len() == 1)
    {
        return None;
    }

    let body = method.body.as_ref()?;
    let site = |expr: &Expr| -> Option<(String, OriginalFieldSiteId)> {
        let Expr::Var(current_name, origin) = expr else {
            return None;
        };
        let site = origin.field_selection_site()?;
        (site.kind() == FieldSiteKind::Name
            && site.executable_context() == &context
            && site.original_source() == original_source.as_ref())
        .then(|| (current_name.clone(), site.clone()))
    };
    let local_site = |expr: &Expr| -> Option<OriginalFieldSiteId> {
        let (current_name, site) = site(expr)?;
        (current_name.as_str() == name
            && site.original_name() == raw_name.as_str()
            && site.source_span().start() >= original_span.end())
        .then_some(site)
    };
    let mut occurrences = Vec::new();
    let mut complete = true;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        let Expr::Binary {
            op: BinaryOp::Eq | BinaryOp::Ne,
            left,
            right,
        } = expr
        else {
            return;
        };
        for (candidate, peer) in [
            (left.as_ref(), right.as_ref()),
            (right.as_ref(), left.as_ref()),
        ] {
            let Some(candidate_site) = local_site(candidate) else {
                continue;
            };
            if occurrences.contains(&candidate_site) {
                complete = false;
                continue;
            }
            if !matches!(peer, Expr::Literal(Literal::Null)) && local_site(peer).is_none() {
                let Some((peer_name, peer_site)) = site(peer) else {
                    complete = false;
                    continue;
                };
                let Some(peer_local) = original_local_before_use(
                    &body.statements,
                    &original_source,
                    &peer_name,
                    peer_site.original_name(),
                    peer_site.source_span(),
                ) else {
                    complete = false;
                    continue;
                };
                if !matches!(types.local_declaration_graph(scope, owner, method, peer_local),
                    Some(OriginalJavaTypeSelection::Declared {
                        binary_name, origin: OriginalSelectedTypeOrigin::Source,
                        enclosing: None, arguments, ..
                    }) if binary_name == result_binary && arguments.is_empty())
                {
                    complete = false;
                    continue;
                }
            }
            occurrences.push(candidate_site);
        }
    });
    // The local is in the callable's top-level lexical scope. Count even
    // unseen or opaque source name occurrences so escape, ordinary calls and
    // reassignment cannot borrow this finite identity-only contract.
    if !complete
        || occurrences.is_empty()
        || crate::parser::original_source_identifier_count(&original_source, &raw_name)
            != Some(occurrences.len() + 1)
    {
        return None;
    }
    let mut shape = source_result.clone();
    shape.retain_nominal_java_type(ty);
    Some(shape)
}

fn names_original_source_result(owner: &TypeDecl, ty: &JavaType) -> bool {
    let Some(names) = &owner.source_names else {
        return false;
    };
    matches!(crate::types::without_nullable(ty), JavaType::Named { name, args }
        if args.is_empty() && (name == &owner.name || name == &names.canonical || name == &names.binary))
}

fn original_local_before_use<'a>(
    statements: &'a [Stmt],
    source: &str,
    current_name: &str,
    original_name: &str,
    span: Span,
) -> Option<&'a Stmt> {
    let mut candidates = statements.iter().filter(|stmt| {
        matches!(stmt, Stmt::VarDecl { name, original_span, binding: Some(_), .. }
            if name == current_name && original_span.end() <= span.start()
                && crate::parser::original_local_declarator_name(source, *original_span)
                    .as_deref() == Some(original_name))
    });
    let local = candidates.next()?;
    candidates.next().is_none().then_some(local)
}
