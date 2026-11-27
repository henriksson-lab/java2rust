//! Exact scaffold callback -> prepared fragment selection. This is a component
//! request, not executable body authority. BodyPlan must still consume the
//! controlled prepared-program provenance; unselected sites stay Unbound.
use crate::{
    java_ir::*,
    jvm_constructor_actions::{self as actions, Action, Phase},
    jvm_operation_plan::{BodyFragment, Frontier},
    jvm_source_scaffold::{CallbackKind, CallbackSite, ExpectedDefinitionClosure, SourceUnit},
    original_java_authority::{
        OriginalDeclarationId, OriginalExecutableContext, OriginalSyntaxIndex,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
#[derive(Debug)]
pub(crate) struct SelectedCallback<'p, 'c> {
    pub(crate) site: &'c CallbackSite,
    pub(crate) unit: &'c Path,
    pub(crate) owner: &'p TypeDecl,
    pub(crate) context: OriginalExecutableContext,
    pub(crate) fragment: BodyFragment<'p>,
}
fn fail(message: impl Into<String>) -> Frontier {
    Frontier::new("jvm_callback_selection", message)
}
fn unique<T>(mut items: impl Iterator<Item = T>, message: &str) -> Result<T, Frontier> {
    let value = items.next().ok_or_else(|| fail(message))?;
    if items.next().is_some() {
        return Err(fail(format!("ambiguous {message}")));
    }
    Ok(value)
}
fn owner_id(owner: &TypeDecl) -> Option<&OriginalDeclarationId> {
    owner
        .source_names
        .as_ref()?
        .original_declaration
        .as_ref()
        .filter(|id| id.matches_type_declaration(owner))
}
fn owners<'a>(types: &'a [TypeDecl], id: &OriginalDeclarationId, out: &mut Vec<&'a TypeDecl>) {
    for owner in types {
        if owner_id(owner) == Some(id) {
            out.push(owner);
        }
        for m in &owner.members {
            if let Member::Type(child) = m {
                owners(std::slice::from_ref(child), id, out);
            }
        }
    }
}
fn one_owner<'a>(
    types: &'a [TypeDecl],
    id: &OriginalDeclarationId,
) -> Result<&'a TypeDecl, Frontier> {
    let mut out = vec![];
    owners(types, id, &mut out);
    unique(out.into_iter(), "exact original declaring owner")
}
fn callable_id<'a>(
    index: &'a Option<std::sync::Arc<OriginalSyntaxIndex>>,
    span: crate::diagnostics::Span,
    kind: &str,
) -> Option<&'a OriginalDeclarationId> {
    index.as_ref()?.named_declaration_at(span, kind)
}
fn field_id(field: &FieldDecl) -> Option<&OriginalDeclarationId> {
    field.original_type_use.as_ref().map(|u| u.declaration())
}
fn same_lane(raw: &JavaType, current: &JavaType) -> bool {
    match raw {
        JavaType::Void => *current == JavaType::Void,
        JavaType::Primitive(p) => *current == JavaType::Primitive(*p),
        _ => {
            crate::execution_world::is_java_reference(raw)
                && !matches!(crate::types::without_nullable(raw), JavaType::Unknown(_))
                && crate::execution_world::is_java_reference(current)
                && !matches!(
                    crate::types::without_nullable(current),
                    JavaType::Unknown(_)
                )
        }
    }
}
fn parameters(raw: &[Param], current: &[Param], names: &[String]) -> Result<(), Frontier> {
    if raw.len() != current.len() || raw.len() != names.len() {
        return Err(fail(
            "callback parameter count differs from original callable",
        ));
    }
    for ((raw, current), name) in raw.iter().zip(current).zip(names) {
        if raw.source_name != crate::parser::expression_identifier_name(name)
            || current.source_name != raw.source_name
            || current.is_varargs != raw.is_varargs
            || !same_lane(&raw.ty, &current.ty)
        {
            return Err(fail(
                "callback parameter identity/physical ABI differs from original callable",
            ));
        }
    }
    Ok(())
}
fn syntax(source: &str) -> Result<tree_sitter::Tree, Frontier> {
    let normalized =
        crate::java_literal::normalize_unicode_escape_spelling(source).map_err(fail)?;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|e| fail(e.to_string()))?;
    let mut tree = parser
        .parse(normalized.source.as_ref(), None)
        .ok_or_else(|| fail("missing original syntax tree"))?;
    normalized.restore_tree_ranges(&mut tree);
    if tree.root_node().has_error() {
        return Err(fail("invalid original syntax"));
    }
    Ok(tree)
}
fn node_at<'a>(
    root: tree_sitter::Node<'a>,
    span: crate::diagnostics::Span,
    kind: &str,
) -> Result<tree_sitter::Node<'a>, Frontier> {
    fn visit<'a>(
        node: tree_sitter::Node<'a>,
        span: crate::diagnostics::Span,
        kind: &str,
        out: &mut Vec<tree_sitter::Node<'a>>,
    ) {
        if node.kind() == kind && node.start_byte() == span.start() && node.end_byte() == span.end()
        {
            out.push(node);
        }
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            visit(child, span, kind, out);
        }
    }
    let mut out = vec![];
    visit(root, span, kind, &mut out);
    unique(out.into_iter(), "exact original syntax node")
}
fn text<'a>(source: &'a str, node: tree_sitter::Node<'_>) -> Result<&'a str, Frontier> {
    source
        .get(node.byte_range())
        .ok_or_else(|| fail("original syntax outside unit"))
}
fn typed_text(
    source: &str,
    node: tree_sitter::Node<'_>,
    ty: tree_sitter::Node<'_>,
) -> Result<String, Frontier> {
    let mut value = text(source, ty)?.to_string();
    if let Some(dim) = node.child_by_field_name("dimensions") {
        value.push_str(text(source, dim)?);
    }
    Ok(value)
}
fn field_result(
    source: &str,
    root: tree_sitter::Node<'_>,
    field: &FieldDecl,
) -> Result<String, Frontier> {
    let n = node_at(root, field.span, "variable_declarator")?;
    let declaration = n
        .parent()
        .filter(|n| matches!(n.kind(), "field_declaration" | "constant_declaration"))
        .ok_or_else(|| fail("field is not direct declared syntax"))?;
    typed_text(
        source,
        n,
        declaration
            .child_by_field_name("type")
            .ok_or_else(|| fail("missing field type syntax"))?,
    )
}
fn result(site: &CallbackSite, expected: &str) -> Result<(), Frontier> {
    if site.java_result_type() != expected {
        return Err(fail(
            "callback result codec differs from exact original type syntax",
        ));
    }
    Ok(())
}
fn context(
    index: &OriginalSyntaxIndex,
    test: impl Fn(&OriginalExecutableContext) -> bool,
) -> Result<OriginalExecutableContext, Frontier> {
    unique(
        index
            .executable_contexts()
            .iter()
            .filter(|c| test(c))
            .cloned(),
        "original executable context",
    )
}
fn action_layout(raw: &[Action<'_>], current: &[Action<'_>]) -> Result<(), Frontier> {
    if raw.len() != current.len() {
        return Err(fail(
            "prepared constructor/initializer action count changed",
        ));
    }
    for (raw, current) in raw.iter().zip(current) {
        let same = match (raw, current) {
            (Action::Statements { phase: a, .. }, Action::Statements { phase: b, .. }) => a == b,
            (
                Action::FinalStore {
                    phase: a, field: x, ..
                },
                Action::FinalStore {
                    phase: b, field: y, ..
                },
            ) => a == b && field_id(x).is_some() && field_id(x) == field_id(y),
            (
                Action::FieldInitializer { field: x, .. },
                Action::FieldInitializer { field: y, .. },
            ) => field_id(x).is_some() && field_id(x) == field_id(y),
            _ => false,
        };
        if !same {
            return Err(fail(
                "prepared action phase/field identity sequence changed",
            ));
        }
    }
    Ok(())
}
fn raw_field<'a>(
    owner: &'a TypeDecl,
    id: &OriginalDeclarationId,
) -> Result<&'a FieldDecl, Frontier> {
    unique(
        owner.members.iter().filter_map(|m| match m {
            Member::Field(f) if field_id(f) == Some(id) => Some(f),
            _ => None,
        }),
        "original field declaration",
    )
}
fn check_field(raw: &FieldDecl, current: &FieldDecl) -> Result<(), Frontier> {
    if field_id(raw) != field_id(current)
        || raw.span != current.span
        || !same_lane(&raw.ty, &current.ty)
        || raw.modifiers.contains(&Modifier::Static)
            != current.modifiers.contains(&Modifier::Static)
        || raw.modifiers.contains(&Modifier::Final) != current.modifiers.contains(&Modifier::Final)
    {
        return Err(fail(
            "current field identity/physical ABI differs from original",
        ));
    }
    Ok(())
}
fn select_site<'p, 'c>(
    program: &'p Program,
    unit: &'c SourceUnit,
    parsed: &crate::parser::ParsedProgram,
    tree: &tree_sitter::Tree,
    site: &'c CallbackSite,
    manifest: &crate::jvm_source_scaffold::ForwardingHeaderPlan,
) -> Result<SelectedCallback<'p, 'c>, Frontier> {
    let index = &parsed.original_syntax;
    let raw = one_owner(&parsed.program.types, site.owner())?;
    let current = one_owner(&program.types, site.owner())?;
    if site.owner().original_source_arc().as_ref() != unit.source() {
        return Err(fail("callback owner belongs to another original unit"));
    }
    if site.kind() == CallbackKind::ConstructorArgument {
        if manifest
            .frontiers()
            .contains(&crate::jvm_source_scaffold::Frontier::ConstructorArgumentState(site.id()))
        {
            return Err(Frontier::new(
                "jvm_constructor_argument_fragment",
                "requested dynamic this/super argument lacks a proved read-only chain adaptation",
            ));
        }
    } else if site.argument_index().is_some() || site.chain_kind().is_some() {
        return Err(fail("ordinary callback has constructor argument metadata"));
    }
    if site.kind() != CallbackKind::ConstructorArgument && site.constructor_descriptor().is_some() {
        return Err(fail(
            "unexpected constructor-edge descriptor on ordinary callback",
        ));
    }
    let root = tree.root_node();
    let range = site.original_range();
    let mut context_out = None;
    let fragment = match site.kind() {
        CallbackKind::MethodBody => {
            if site.action_index().is_some() {
                return Err(fail("method callback has action index"));
            }
            let id = site
                .declaration()
                .filter(|id| id.is_direct_method_of(site.owner()))
                .ok_or_else(|| fail("method callback lacks direct original declaration"))?;
            let raw_method = unique(
                raw.members.iter().filter_map(|m| match m {
                    Member::Method(m)
                        if callable_id(&m.original_type_context, m.span, "method_declaration")
                            == Some(id) =>
                    {
                        Some(m)
                    }
                    _ => None,
                }),
                "raw method declaration",
            )?;
            let method = unique(
                current.members.iter().filter_map(|m| match m {
                    Member::Method(m)
                        if callable_id(&m.original_type_context, m.span, "method_declaration")
                            == Some(id) =>
                    {
                        Some(m)
                    }
                    _ => None,
                }),
                "prepared method declaration",
            )?;
            let node = node_at(root, raw_method.span, "method_declaration")?;
            let body = node
                .child_by_field_name("body")
                .ok_or_else(|| fail("method has no original body"))?;
            if body.byte_range() != range
                || method.body.is_none()
                || raw_method.modifiers.contains(&Modifier::Static)
                    != method.modifiers.contains(&Modifier::Static)
                || !same_lane(&raw_method.return_type, &method.return_type)
            {
                return Err(fail("method callback body/staticness/result ABI differs"));
            }
            parameters(&raw_method.params, &method.params, site.parameter_names())?;
            let ty = node
                .child_by_field_name("type")
                .ok_or_else(|| fail("missing original return type"))?;
            result(site, &typed_text(unit.source(), node, ty)?)?;
            context_out = Some(context(
                index,
                |c| matches!(c,OriginalExecutableContext::NamedCallable(actual)if actual==id),
            )?);
            BodyFragment::Method(method)
        }
        CallbackKind::FieldInitializerRhs => {
            if site.action_index().is_some() || !site.parameter_names().is_empty() {
                return Err(fail("field callback has callable arguments/action"));
            }
            let id = site
                .declaration()
                .filter(|id| id.is_direct_field_of(site.owner()))
                .ok_or_else(|| fail("field callback lacks direct original identity"))?;
            let original = raw_field(raw, id)?;
            let field = raw_field(current, id)?;
            check_field(original, field)?;
            let value = field
                .initializer
                .as_ref()
                .ok_or_else(|| fail("prepared field lost initializer"))?;
            if original.initializer.is_none() {
                return Err(fail("original field has no initializer"));
            }
            result(site, &field_result(unit.source(), root, original)?)?;
            context_out = Some(context(
                index,
                |c| matches!(c,OriginalExecutableContext::FieldInitializer{field,span}if field==id&&span.start()==range.start&&span.end()==range.end),
            )?);
            BodyFragment::FieldRhs { field, value }
        }
        CallbackKind::ConstructorStatements | CallbackKind::ConstructorFinalRhs
            if site.declaration().is_some() =>
        {
            let id = site
                .declaration()
                .filter(|id| id.is_direct_constructor_of(site.owner()))
                .ok_or_else(|| fail("constructor callback lacks direct original declaration"))?;
            let raw_ctor = unique(
                raw.members.iter().filter_map(|m| match m {
                    Member::Constructor(c)
                        if callable_id(
                            &c.original_type_context,
                            c.span,
                            "constructor_declaration",
                        ) == Some(id) =>
                    {
                        Some(c)
                    }
                    _ => None,
                }),
                "raw constructor declaration",
            )?;
            let ctor = unique(
                current.members.iter().filter_map(|m| match m {
                    Member::Constructor(c)
                        if callable_id(
                            &c.original_type_context,
                            c.span,
                            "constructor_declaration",
                        ) == Some(id) =>
                    {
                        Some(c)
                    }
                    _ => None,
                }),
                "prepared constructor declaration",
            )?;
            parameters(&raw_ctor.params, &ctor.params, site.parameter_names())?;
            let node = node_at(root, raw_ctor.span, "constructor_declaration")?;
            if node.child_by_field_name("body").map(|b| b.byte_range()) != Some(range.clone()) {
                return Err(fail("constructor callback has wrong original body range"));
            }
            let raw_plan = actions::plan(raw, raw_ctor)
                .map_err(|e| fail(format!("raw constructor actions: {e:?}")))?;
            let plan = actions::plan(current, ctor)
                .map_err(|e| fail(format!("prepared constructor actions: {e:?}")))?;
            action_layout(raw_plan.actions(), plan.actions())?;
            let action_index = site
                .action_index()
                .ok_or_else(|| fail("constructor callback lacks action index"))?;
            context_out = Some(context(
                index,
                |c| matches!(c,OriginalExecutableContext::NamedCallable(actual)if actual==id),
            )?);
            match (
                site.kind(),
                raw_plan.actions().get(action_index),
                plan.actions().get(action_index),
            ) {
                (
                    CallbackKind::ConstructorStatements,
                    Some(Action::Statements {
                        phase: Phase::Body, ..
                    }),
                    Some(Action::Statements {
                        phase: Phase::Body,
                        statements,
                    }),
                ) => {
                    result(site, "void")?;
                    BodyFragment::ConstructorStatements {
                        constructor: ctor,
                        action_index,
                        statements: *statements,
                    }
                }
                (
                    CallbackKind::ConstructorFinalRhs,
                    Some(Action::FinalStore {
                        phase: Phase::Body,
                        field: raw_field,
                        ..
                    }),
                    Some(Action::FinalStore {
                        phase: Phase::Body,
                        field,
                        value,
                    }),
                ) => {
                    check_field(raw_field, field)?;
                    result(site, &field_result(unit.source(), root, raw_field)?)?;
                    BodyFragment::ConstructorFinalRhs {
                        constructor: ctor,
                        action_index,
                        field: *field,
                        value: *value,
                    }
                }
                _ => {
                    return Err(fail(
                        "constructor callback kind/index differs from original action",
                    ));
                }
            }
        }
        CallbackKind::InitializerStatements | CallbackKind::ConstructorFinalRhs => {
            if site.declaration().is_some() || !site.parameter_names().is_empty() {
                return Err(fail("initializer callback has named callable frame"));
            }
            let ctx = context(
                index,
                |c| matches!(c,OriginalExecutableContext::InitializerBlock{owner,span,..}if owner==site.owner()&&(span.start()<=range.start&&range.end<=span.end())),
            )?;
            let OriginalExecutableContext::InitializerBlock {
                span, is_static, ..
            } = &ctx
            else {
                return Err(fail("not initializer context"));
            };
            if *is_static {
                if site.kind() != CallbackKind::InitializerStatements
                    || site.action_index().is_some()
                {
                    return Err(fail("static block has unsupported final/action callback"));
                }
                let node = node_at(root, *span, "static_initializer")?;
                let block_node = {
                    let mut c = node.walk();
                    unique(
                        node.named_children(&mut c).filter(|n| n.kind() == "block"),
                        "static body syntax",
                    )?
                };
                if block_node.byte_range() != range {
                    return Err(fail("static callback does not match exact block body"));
                }
                let mut contexts=index.executable_contexts().iter().filter(|c|matches!(c,OriginalExecutableContext::InitializerBlock{owner,is_static:true,..}if owner==site.owner())).collect::<Vec<_>>();
                contexts.sort_by_key(|c| c.source_span().start());
                let ordinal = contexts
                    .iter()
                    .position(|c| *c == &ctx)
                    .ok_or_else(|| fail("missing original static ordinal"))?;
                if raw.static_init_blocks.len() != contexts.len()
                    || current.static_init_blocks.len() != contexts.len()
                {
                    return Err(fail("prepared static block census changed"));
                }
                let raw_block = &raw.static_init_blocks[ordinal];
                let block = &current.static_init_blocks[ordinal];
                if raw_block.member_index != block.member_index {
                    return Err(fail("prepared static block declaration position changed"));
                }
                result(site, "void")?;
                context_out = Some(ctx);
                BodyFragment::StaticBlock { block, ordinal }
            } else {
                if span.start() != range.start || span.end() != range.end {
                    return Err(fail("instance callback has wrong exact block range"));
                }
                let raw_init = unique(
                    raw.members.iter().filter_map(|m| match m {
                        Member::InstanceInitializer(i)
                            if i.span() == *span
                                && i.original_initializer
                                    .as_ref()
                                    .is_some_and(|id| id.named_owner() == Some(site.owner())) =>
                        {
                            Some(i)
                        }
                        _ => None,
                    }),
                    "original instance initializer",
                )?;
                let initializer = unique(
                    current.members.iter().filter_map(|m| match m {
                        Member::InstanceInitializer(i)
                            if i.span() == *span
                                && i.original_initializer == raw_init.original_initializer =>
                        {
                            Some(i)
                        }
                        _ => None,
                    }),
                    "prepared instance initializer",
                )?;
                let raw_actions = actions::initializer_actions(raw, raw_init)
                    .map_err(|e| fail(format!("raw initializer actions: {e:?}")))?;
                let current_actions = actions::initializer_actions(current, initializer)
                    .map_err(|e| fail(format!("prepared initializer actions: {e:?}")))?;
                action_layout(&raw_actions, &current_actions)?;
                let action_index = site
                    .action_index()
                    .ok_or_else(|| fail("initializer callback lacks action index"))?;
                let fragment = match (
                    site.kind(),
                    raw_actions.get(action_index),
                    current_actions.get(action_index),
                ) {
                    (
                        CallbackKind::InitializerStatements,
                        Some(Action::Statements {
                            phase: Phase::Initializers,
                            ..
                        }),
                        Some(Action::Statements {
                            phase: Phase::Initializers,
                            statements,
                        }),
                    ) => {
                        result(site, "void")?;
                        BodyFragment::InitializerStatements {
                            initializer,
                            action_index,
                            statements: *statements,
                        }
                    }
                    (
                        CallbackKind::ConstructorFinalRhs,
                        Some(Action::FinalStore {
                            phase: Phase::Initializers,
                            field: raw_field,
                            ..
                        }),
                        Some(Action::FinalStore {
                            phase: Phase::Initializers,
                            field,
                            value,
                        }),
                    ) => {
                        check_field(raw_field, field)?;
                        result(site, &field_result(unit.source(), root, raw_field)?)?;
                        BodyFragment::InitializerFinalRhs {
                            initializer,
                            action_index,
                            field: *field,
                            value: *value,
                        }
                    }
                    _ => {
                        return Err(fail(
                            "initializer callback kind/index differs from original action",
                        ));
                    }
                };
                context_out = Some(ctx);
                fragment
            }
        }
        CallbackKind::ConstructorArgument => {
            if site.action_index().is_some() {
                return Err(fail("constructor argument is not a body action"));
            }
            let argument_index = site
                .argument_index()
                .ok_or_else(|| fail("constructor argument lacks original index"))?;
            let chain_kind = site
                .chain_kind()
                .ok_or_else(|| fail("constructor argument lacks original chain kind"))?;
            let descriptor = site
                .constructor_descriptor()
                .ok_or_else(|| fail("constructor argument lacks selected target ABI"))?;
            let declared =
                crate::jvm_class_metadata::method_descriptor(descriptor).map_err(fail)?;
            if !matches!(
                declared.result(),
                crate::jvm_class_metadata::ValueType::Void
            ) {
                return Err(fail("constructor target descriptor has nonvoid result"));
            }
            let id = site
                .declaration()
                .filter(|id| id.is_direct_constructor_of(site.owner()))
                .ok_or_else(|| fail("constructor argument lacks direct original constructor"))?;
            let find_constructor = |owner: &'p TypeDecl| -> Result<&'p ConstructorDecl, Frontier> {
                unique(
                    owner.members.iter().filter_map(|member| match member {
                        Member::Constructor(ctor)
                            if callable_id(
                                &ctor.original_type_context,
                                ctor.span,
                                "constructor_declaration",
                            ) == Some(id) =>
                        {
                            Some(ctor)
                        }
                        _ => None,
                    }),
                    "exact constructor argument declaration",
                )
            };
            // Raw parser data is owned by the selection cache, not the
            // prepared-program lifetime. Keep its lookup independent.
            let raw_ctor = unique(
                raw.members.iter().filter_map(|member| match member {
                    Member::Constructor(ctor)
                        if callable_id(
                            &ctor.original_type_context,
                            ctor.span,
                            "constructor_declaration",
                        ) == Some(id) =>
                    {
                        Some(ctor)
                    }
                    _ => None,
                }),
                "original constructor argument declaration",
            )?;
            let ctor = find_constructor(current)?;
            parameters(&raw_ctor.params, &ctor.params, site.parameter_names())?;
            let original_phase = crate::constructor_plan::constructor_phases(raw, raw_ctor)
                .map_err(|e| fail(format!("original constructor phases: {e:?}")))?;
            let current_phase = crate::constructor_plan::constructor_phases(current, ctor)
                .map_err(|e| fail(format!("prepared constructor phases: {e:?}")))?;
            let (raw_args, args) = match (original_phase.chain, current_phase.chain) {
                (
                    crate::constructor_plan::ConstructorChainEntry::Explicit {
                        kind: raw_kind,
                        args: raw_args,
                        ..
                    },
                    crate::constructor_plan::ConstructorChainEntry::Explicit { kind, args, .. },
                ) if raw_kind == chain_kind
                    && kind == chain_kind
                    && raw_args.len() == args.len() =>
                {
                    (raw_args, args)
                }
                _ => {
                    return Err(fail(
                        "constructor argument does not belong to same first this/super chain",
                    ));
                }
            };
            if raw_args.len() != declared.parameters().len() || argument_index >= args.len() {
                return Err(fail("constructor argument index/target arity differs"));
            }
            let node = node_at(root, raw_ctor.span, "constructor_declaration")?;
            let body = node
                .child_by_field_name("body")
                .ok_or_else(|| fail("constructor has no original syntax body"))?;
            let mut cursor = body.walk();
            let invocation = body
                .named_children(&mut cursor)
                .find(|node| !matches!(node.kind(), "line_comment" | "block_comment"))
                .filter(|node| node.kind() == "explicit_constructor_invocation")
                .ok_or_else(|| fail("constructor argument lacks first original invocation"))?;
            let syntax_args = invocation
                .child_by_field_name("arguments")
                .ok_or_else(|| fail("constructor invocation lacks original arguments"))?;
            let mut cursor = syntax_args.walk();
            let syntax_args = syntax_args
                .named_children(&mut cursor)
                .filter(|node| !matches!(node.kind(), "line_comment" | "block_comment"))
                .collect::<Vec<_>>();
            if syntax_args.len() != raw_args.len()
                || syntax_args[argument_index].byte_range() != range
            {
                return Err(fail(
                    "constructor argument range/index differs from original syntax",
                ));
            }
            context_out = Some(context(
                index,
                |ctx| matches!(ctx,OriginalExecutableContext::NamedCallable(actual)if actual==id),
            )?);
            BodyFragment::ConstructorArgument {
                constructor: ctor,
                chain_kind,
                argument_index,
                value: &args[argument_index],
            }
        }
        _ => return Err(fail("unsupported callback kind/declaration combination")),
    };
    Ok(SelectedCallback {
        site,
        unit: unit.path(),
        owner: current,
        context: context_out.ok_or_else(|| fail("missing selected context"))?,
        fragment,
    })
}
/// A selector row always retains its actual manifest identity, including when
/// no executable fragment can be selected. Selection alone is not body authority.
pub(crate) struct CallbackSelection<'p, 'c> {
    pub(crate) site: &'c CallbackSite,
    pub(crate) result: Result<SelectedCallback<'p, 'c>, Frontier>,
}
struct CachedOriginal<'c> {
    unit: &'c SourceUnit,
    syntax: Result<(crate::parser::ParsedProgram, tree_sitter::Tree), Frontier>,
}
/// Checked once per immutable expected-definition/current-program selection
/// transaction. No references into the owned parser cache escape: contexts are
/// cloned values, fragments borrow program and site/unit references borrow closure.
/// A selected result STILL requires CurrentBodyProvenance/BodyPlan and final input
/// bookends before executable use; cached syntax is never a disk freshness grant.
pub(crate) struct SelectorSession<'p, 'c> {
    program: &'p Program,
    closure: &'c ExpectedDefinitionClosure,
    originals: Vec<CachedOriginal<'c>>,
    ids: BTreeMap<u32, usize>,
    unit_indices: Vec<usize>,
}
fn manifest_index(
    sites: &[CallbackSite],
    units: &[SourceUnit],
) -> Result<(BTreeMap<u32, usize>, Vec<usize>), Frontier> {
    let mut paths = BTreeMap::new();
    for (index, unit) in units.iter().enumerate() {
        if paths.insert(unit.path(), index).is_some() {
            return Err(fail("duplicate callback original source unit"));
        }
    }
    let mut ids = BTreeMap::new();
    let mut unit_indices = Vec::with_capacity(sites.len());
    for (index, site) in sites.iter().enumerate() {
        if ids.insert(site.id(), index).is_some() {
            return Err(fail("duplicate callback manifest ID"));
        }
        unit_indices.push(
            *paths
                .get(site.source())
                .ok_or_else(|| fail("callback original source unit absent"))?,
        );
    }
    Ok((ids, unit_indices))
}
impl<'p, 'c> SelectorSession<'p, 'c> {
    pub(crate) fn new(
        program: &'p Program,
        closure: &'c ExpectedDefinitionClosure,
    ) -> Result<Self, Frontier> {
        closure.plan().validate_unchanged().map_err(fail)?;
        let (ids, unit_indices) =
            manifest_index(closure.plan().callbacks(), closure.plan().original_units())?;
        let originals = closure
            .plan()
            .original_units()
            .iter()
            .map(|unit| {
                let parsed = crate::parser::parse_java_source_for_jvm(unit.source());
                let syntax = if parsed.diagnostics.has_errors() {
                    Err(fail("original callback unit does not parse"))
                } else {
                    syntax(unit.source()).map(|tree| (parsed, tree))
                };
                CachedOriginal { unit, syntax }
            })
            .collect();
        Ok(Self {
            program,
            closure,
            originals,
            ids,
            unit_indices,
        })
    }
    fn select_at(&self, index: usize) -> Result<SelectedCallback<'p, 'c>, Frontier> {
        let site = &self.closure.plan().callbacks()[index];
        let cached = &self.originals[self.unit_indices[index]];
        let (parsed, tree) = cached.syntax.as_ref().map_err(Clone::clone)?;
        select_site(
            self.program,
            cached.unit,
            parsed,
            tree,
            site,
            self.closure.plan(),
        )
    }
    /// Original manifest order is preserved; one failed row cannot hide later
    /// rows. Store this complete vector before borrowing its owned contexts for
    /// BodyPlans; do not push more selections while such borrows are live.
    pub(crate) fn select_each(&self) -> Vec<CallbackSelection<'p, 'c>> {
        self.closure
            .plan()
            .callbacks()
            .iter()
            .enumerate()
            .map(|(index, site)| CallbackSelection {
                site,
                result: self.select_at(index),
            })
            .collect()
    }
    fn select_requested(
        &self,
        callback_ids: &[u32],
    ) -> Result<Vec<SelectedCallback<'p, 'c>>, Frontier> {
        let mut requested = BTreeSet::new();
        let mut out = Vec::with_capacity(callback_ids.len());
        for id in callback_ids {
            if !requested.insert(*id) {
                return Err(fail("duplicate requested callback ID"));
            }
            let index = *self
                .ids
                .get(id)
                .ok_or_else(|| fail("requested callback ID"))?;
            out.push(self.select_at(index)?);
        }
        Ok(out)
    }
}
fn select_checked<'p, 'c>(
    program: &'p Program,
    closure: &'c ExpectedDefinitionClosure,
    callback_ids: &[u32],
) -> Result<Vec<SelectedCallback<'p, 'c>>, Frontier> {
    SelectorSession::new(program, closure)?.select_requested(callback_ids)
}
pub(crate) fn select<'p, 'c>(
    program: &'p Program,
    closure: &'c ExpectedDefinitionClosure,
    callback_ids: &[u32],
) -> Result<Vec<SelectedCallback<'p, 'c>>, String> {
    select_checked(program, closure, callback_ids)
        .map_err(|error| format!("{}: {}", error.code(), error.detail()))
}
#[cfg(test)]
#[path = "jvm_callback_selection_tests.rs"]
mod tests;
