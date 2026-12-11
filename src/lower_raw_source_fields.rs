//! Finite field reads from a binder-independent SOURCE Object header.
use super::*;
use std::collections::BTreeMap;
use crate::original_java_authority::{
    FieldReceiverRole, OriginalExecutableContext, OriginalJavaTypeSelection as Selected,
    OriginalSelectedTypeOrigin, TypeOperationKind,
};

enum Projection {
    GenericReference,
    Independent(RustSlotShape),
    CheckedMap { value_codec: String, key_binder: Option<String> },
}

struct Field<'a> {
    declaration: &'a FieldDecl,
    projection: Projection,
}

fn context(method: &MethodDecl) -> Option<OriginalExecutableContext> {
    let declaration = method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    Some(OriginalExecutableContext::NamedCallable(
        declaration.clone(),
    ))
}

fn supported_owner(owner: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    let placement = source_shared_storage_placement(&owner.name, ctx);
    owner.kind == TypeKind::Class
        && !owner.type_params.is_empty()
        && owner.extends.is_none()
        && owner.compiler_anonymous_origin.is_none()
        && ctx.source_emission.contains_exact_named_declaration(owner)
        && ctx.representations.current_source_owner_in_program(
            &owner.name,
            ctx.facts,
            ctx.support_local_type_program,
        ) == Some(owner.name.as_str())
        && placement.is_implemented()
        && placement.shared()
        && !placement.sync()
        && matches!(
            ctx.representations.representation_for(&JavaType::Named {
                name: owner.name.clone(),
                args: vec![],
            }),
            crate::representation::ObjectRepresentation::ConcreteStruct
        )
}

fn raw_or_exact_lexical_owner(selected: &Selected, owner: &TypeDecl) -> bool {
    let Some(names) = owner.source_names.as_ref() else {
        return false;
    };
    let Selected::Declared {
        binary_name,
        origin: OriginalSelectedTypeOrigin::Source,
        arguments,
        ..
    } = selected
    else {
        return false;
    };
    binary_name == &names.binary
        && (arguments.is_empty()
            || arguments.len() == owner.type_params.len()
                && arguments
                    .iter()
                    .zip(&owner.type_params)
                    .all(|(argument, binder)| {
                        matches!(argument, Selected::TypeVariable { identity }
                    if identity == &format!("{}:{binder}", names.binary))
                    }))
}

fn selected_class_operation(
    expr: &Expr,
    owner: &TypeDecl,
    method: &MethodDecl,
    kind: TypeOperationKind,
    ctx: LowerCtx<'_>,
) -> bool {
    let origin = match expr {
        Expr::Cast { origin, .. }
        | Expr::InstanceOf {
            origin,
            binding: None,
            ..
        } => origin,
        _ => return false,
    };
    let Some(site) = origin.original_site() else {
        return false;
    };
    if site.kind() != kind || context(method).as_ref() != Some(site.executable_context()) {
        return false;
    }
    let Some(prepared) = ctx.prepared_original_types else {
        return false;
    };
    [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .is_some_and(|scope| {
                    scope
                        .written_type_operation_target(owner, expr)
                        .is_some_and(|selected| raw_or_exact_lexical_owner(&selected, owner))
                })
        })
}

fn selected_field<'a>(
    expr: &Expr,
    owner: &'a TypeDecl,
    method: &MethodDecl,
    ctx: LowerCtx<'_>,
) -> Option<Field<'a>> {
    let Expr::FieldAccess(_, _, _) = expr else {
        return None;
    };
    let names = owner.source_names.as_ref()?;
    let emitting = context(method)?;
    let prepared = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else {
            continue;
        };
        let Some(selected) = scope
            .field_selection_in_context(owner, &emitting, expr)
            .ok()
            .flatten()
        else {
            continue;
        };
        let original = selected.original_selection();
        if original.target_origin() != "SOURCE_DECLARED"
            || original.caller_binary_owner() != names.binary
            || original.target_source_owner() != names.original_declaration.as_ref()
            || original.is_static()
            || original.is_volatile()
            || original.receiver_role() != FieldReceiverRole::Value
            || !original.can_view_as_declared_storage()
            || !original
                .receiver_type()
                .is_some_and(|ty| raw_or_exact_lexical_owner(ty, owner))
            || original.declared_erasure_descriptor() != original.use_erasure_descriptor()
            || !original.modifiers().iter().any(|flag| flag == "PRIVATE")
        {
            return None;
        }
        let declaration = owner.members.iter().find_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            (field.modifiers.contains(&Modifier::Private)
                && original.target_source_declaration().is_some()
                && original.target_source_declaration()
                    == field
                        .original_type_use
                        .as_ref()
                        .map(|use_id| use_id.declaration()))
            .then_some(field)
        })?;
        let stored = ctx
            .signatures
            .field_shape_for_declared_field(owner, declaration)?;
        let owned_reference = stored.ownership == OwnershipShape::Owned;
        let projection = match (
            &declaration.ty,
            original.declared_type(),
            original.use_type(),
        ) {
            (JavaType::Primitive(_), Selected::Primitive(declared), Selected::Primitive(used))
                if declared == used && stored.java_ty == declaration.ty
                    && matches!(stored.ownership, OwnershipShape::CopyValue | OwnershipShape::Owned) =>
            {
                Projection::Independent(stored.clone())
            }
            (_, declared, used)
                if owned_reference && declared.is_jdk_string()
                    && used.is_jdk_string()
                    && stored.optional_element_type().as_ref() == Some(&declaration.ty) =>
            {
                Projection::Independent(stored.clone())
            }
            (JavaType::Named { name, args }, Selected::TypeVariable { identity }, used)
                if owned_reference && args.is_empty()
                    && owner.type_params.contains(name)
                    && identity == &format!("{}:{name}", names.binary)
                    && used == original.declared_type()
                    && declaration.modifiers.contains(&Modifier::Final)
                    && original.modifiers().iter().any(|flag| flag == "FINAL")
                    && stored.optional_element_type().as_ref() == Some(&declaration.ty) =>
            {
                Projection::GenericReference
            }
            (
                _,
                Selected::Declared {
                    binary_name,
                    module,
                    origin: OriginalSelectedTypeOrigin::Class,
                    arguments: declared,
                    ..
                },
                Selected::Declared {
                    binary_name: raw,
                    module: raw_module,
                    origin: OriginalSelectedTypeOrigin::Class,
                    arguments: used,
                    ..
                },
            ) if owned_reference && binary_name == "java.util.NavigableMap"
                && module == "java.base"
                && raw == binary_name
                && raw_module == module
                && declared.len() == 2
                && used.is_empty() =>
            {
                let layout = ctx.facts.native_checked_tree_map_fields.field(owner, declaration, ctx.facts)?;
                let value_codec = checked_hash_map::tree_object_value_codec(stored, ctx)?;
                let key_binder = match layout.key_type() {
                    JavaType::Named { name, args } if args.is_empty() && owner.type_params.contains(name) => Some(name.clone()),
                    _ => None,
                };
                Projection::CheckedMap { value_codec, key_binder }
            }
            _ => return None,
        };
        return Some(Field {
            declaration,
            projection,
        });
    }
    None
}

/// First slice: explicitly read Class operands in original Java method calls.
/// An assignment target or update operand cannot enter this set.
fn original_field_operands(method: &MethodDecl) -> Vec<Expr> {
    let mut operands = Vec::new();
    if let Some(body) = &method.body {
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            if let Expr::Call {
                origin,
                args,
                receiver,
                ..
            } = expr
            {
                if origin.original_site().is_some() {
                    operands.extend(
                        receiver
                            .iter()
                            .map(Box::as_ref)
                            .chain(args)
                            .filter(|operand| matches!(operand, Expr::FieldAccess(..)))
                            .cloned(),
                    );
                }
            }
        });
    }
    operands
}

fn top_level_cast_locals<'a>(
    owner: &TypeDecl,
    method: &'a MethodDecl,
    ctx: LowerCtx<'_>,
) -> Vec<(&'a Stmt, Vec<Expr>)> {
    let Some(body) = &method.body else {
        return vec![];
    };
    let operands = original_field_operands(method);
    let mut candidates = Vec::new();
    for statement in &body.statements {
        let Stmt::VarDecl {
            name,
            is_final: true,
            binding: Some(_),
            initializer: Some(cast),
            ..
        } = statement
        else {
            continue;
        };
        if !selected_class_operation(cast, owner, method, TypeOperationKind::Cast, ctx) {
            continue;
        }
        let reads: Vec<_> = operands
            .iter()
            .filter(|expr| {
                matches!(expr, Expr::FieldAccess(receiver, _, _)
                if matches!(receiver.as_ref(), Expr::Var(used, _) if used == name))
                    && selected_field(expr, owner, method, ctx)
                        .is_some_and(|field| !matches!(field.projection, Projection::CheckedMap { .. }))
            })
            .cloned()
            .collect();
        let mut occurrence_count = 0;
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            if matches!(expr, Expr::Var(used, _) if used == name) {
                occurrence_count += 1;
            }
        });
        // The global alpha-resolved local name is only a negative use census.
        // Each read was independently attributed to its exact field clause.
        if occurrence_count > 0 && occurrence_count == reads.len() {
            candidates.push((statement, reads));
        }
    }
    candidates
}

fn field_sites<'a>(owner: &'a TypeDecl, ctx: LowerCtx<'_>) -> BTreeMap<String, Field<'a>> {
    let mut demands = BTreeMap::new();
    if !supported_owner(owner, ctx) {
        return demands;
    }
    for member in &owner.members {
        let Member::Method(method) = member else {
            continue;
        };
        let locals = top_level_cast_locals(owner, method, ctx);
        for expr in original_field_operands(method) {
            let Expr::FieldAccess(receiver, _, _) = &expr else {
                continue;
            };
            if !selected_class_operation(receiver, owner, method, TypeOperationKind::Cast, ctx)
                && !locals.iter().any(|(_, reads)| reads.contains(&expr))
            {
                continue;
            }
            let Some(field) = selected_field(&expr, owner, method, ctx) else {
                continue;
            };
            demands.insert(tag(owner, field.declaration), field);
        }
    }
    demands
}

pub(super) struct FieldReferenceFactory {
    pub(super) name: String,
    pub(super) where_bounds: Vec<String>,
}

fn field_reference_factory_name(owner: &TypeDecl, program: &Program) -> String {
    source_java_canonical_reference_factory_name(owner, program, "__java_erased_reference_with_raw_fields")
}

fn tag(owner: &TypeDecl, field: &FieldDecl) -> String {
    let ordinal = owner
        .members
        .iter()
        .position(|member| matches!(member, Member::Field(known) if std::ptr::eq(known, field)))
        .expect("selected field belongs to its original declaration");
    format!(
        "__JavaRawField{}_{ordinal}",
        crate::java_naming::rust_name_for_java_named_type(&owner.name)
    )
}

fn view_type(field: &Field<'_>, ctx: LowerCtx<'_>) -> RustType {
    match &field.projection {
        Projection::GenericReference => RustType::Raw("Option<JavaErasedValue>".into()),
        Projection::Independent(slot) => {
            rust_type_for_slot_with_facts_and_representations(slot, ctx.facts, ctx.representations)
        }
        Projection::CheckedMap { .. } => RustType::Raw("std::rc::Rc<dyn JavaCheckedMapObjectQuery>".into()),
    }
}

pub(super) fn append(owner: &TypeDecl, ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory, file: &mut RustFile,
) -> Option<FieldReferenceFactory> {
    let fields = field_sites(owner, ctx);
    if fields.is_empty() {
        return None;
    }
    let placement = source_shared_storage_placement(&owner.name, ctx);
    let header = placement.wrap(rust_use_name_for_source_type(owner));
    let binary = &owner
        .source_names
        .as_ref()
        .expect("authenticated SOURCE owner")
        .binary;
    let bounds = crate::item_assembly::rust_impl_params_for_source_type(
        owner,
        ctx.support_local_type_program,
        Some(ctx.representations),
    )
    .join(", ");
    let mut declarations = String::new();
    let mut attachments = String::new();
    let mut map_key_bounds = BTreeSet::new();
    for (tag, field) in fields {
        let rust_field = source_instance_field_rust_name_for_type(owner, &field.declaration.name);
        let ty = emit::emit_type(&view_type(&field, ctx));
        let read = match field.projection {
            Projection::GenericReference => {
                source_class_views::capture_field_read(placement, "header", &rust_field)
            }
            Projection::Independent(_) if placement.interior_mutable() => {
                format!("{{ let guard = header.borrow(); guard.{rust_field}.clone() }}")
            }
            Projection::Independent(_) => format!("header.{rust_field}.clone()"),
            Projection::CheckedMap { value_codec, key_binder } => {
                if let Some(binder) = key_binder {
                    map_key_bounds.insert(format!("{binder}: Clone"));
                }
                let map = if placement.interior_mutable() {
                    format!("{{ let guard = header.borrow(); guard.{rust_field}.clone() }}")
                } else {
                    format!("header.{rust_field}.clone()")
                };
                format!("({map}).retained_object_view({value_codec})")
            },
        };
        declarations.push_str(&format!("pub(crate) struct {tag};\n"));
        attachments.push_str(&format!(
            r#"
    let erased = {{
        let header = std::clone::Clone::clone(&header);
        erased.with_source_interface_projection::<JavaSourceFieldView<{tag}, {ty}>, _>(move || {{
            let header = std::clone::Clone::clone(&header);
            JavaSourceFieldView::from_reader(move || {read})
        }})
    }};
"#
        ));
    }
    let publish = source_java_canonical_reference_factory_name(
        owner,
        ctx.support_local_type_program,
        "__java_publish_raw_fields",
    );
    let factory = FieldReferenceFactory {
        name: field_reference_factory_name(owner, ctx.support_local_type_program),
        where_bounds: map_key_bounds.into_iter().collect(),
    };
    let where_clause = if factory.where_bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", factory.where_bounds.join(", "))
    };
    let source_type = rust_use_name_for_source_type(owner);
    let name = &factory.name;
    let code = format!(
        r#"
{declarations}
impl<{bounds}> {source_type} {{
    fn {publish}(header: {header}, erased: JavaErasedValue) -> JavaErasedValue{where_clause} {{
        let erased = erased.with_java_runtime_class(JavaClass::<()>::literal({binary:?}));
{attachments}
        erased
    }}

    /// Retain this original Java allocation and publish its admitted field views.
    pub fn {name}(original: {header}) -> JavaErasedValue{where_clause} {{
        let erased = JavaErasedValue::from_unprojected_source_reference(std::clone::Clone::clone(&original));
        Self::{publish}(original, erased)
    }}
}}
"#
    );
    let mut code = code;
    if let Some(factory) = generic_source_object::append(owner, &header, &publish, ctx, inventory) {
        code.push_str(&factory);
    }
    let expression = with_runtime(RustExpr::Raw(code));
    let fragment = ctx
        .runtime_frame
        .map(|frame| frame.render_expr(&expression))
        .unwrap_or_else(|| crate::runtime_support::render_conversion_expr(&expression));
    file.items.push(fragment.into_item());
    Some(factory)
}

fn with_runtime(expression: RustExpr) -> RustExpr {
    crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::ErasedObjectCore)
        .preserve(expression)
}

fn emitting_owner_and_method(ctx: LowerCtx<'_>) -> Option<(&TypeDecl, &MethodDecl)> {
    let owner = ctx
        .inherited_method_declaring_type
        .or_else(|| find_context_type_decl_by_erased_name(ctx, ctx.current_type?))?;
    let method = ctx
        .current_inherited_method_decl
        .or(ctx.current_method_decl)?;
    supported_owner(owner, ctx).then_some((owner, method))
}

fn erased_shape(nullable: bool) -> RustSlotShape {
    let object = crate::parser::parse_type("java.lang.Object");
    let mut shape = RustSlotShape::for_storage(if nullable {
        crate::types::nullable_java_type(object)
    } else {
        object
    });
    shape.ownership = OwnershipShape::Owned;
    shape.dispatch = DispatchShape::ErasedObject;
    shape.erased_reference_storage.require_canonical_at(&[]);
    shape
}

#[derive(Clone, Copy)]
enum InputHeader {
    Canonical,
    LegacyBox,
}

impl InputHeader {
    fn rust_type(self) -> &'static str {
        match self {
            Self::Canonical => "JavaErasedValue",
            Self::LegacyBox => "Box<dyn std::any::Any>",
        }
    }

    fn retain(self) -> &'static str {
        match self {
            Self::Canonical => "JavaErasedValue::clone(present)",
            Self::LegacyBox => "java_erased_reference_header_from_transport(present.as_ref()).expect(\"unsupported SOURCE field cast: complete original reference is unavailable\")",
        }
    }
}

fn input(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, bool, InputHeader)> {
    let shape = physical_call_value_shape(expr, env, ctx);
    let shape = refined_non_null_erased_source_shape(shape.clone(), expr, refinements, ctx.facts)
        .unwrap_or(shape);
    if shape.dispatch != DispatchShape::ErasedObject {
        return None;
    }
    let nullable = shape.optional_element_type().is_some();
    let header = if crate::erased_reference_storage::canonical_header_slot(&shape, ctx.facts) {
        InputHeader::Canonical
    } else {
        let mut payload = shape.clone();
        payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
        payload.ownership = OwnershipShape::Owned;
        if rust_type_for_slot_with_facts_and_representations(
            &payload, ctx.facts, ctx.representations,
        ) != crate::slot_render::erased_object_rust_type() {
            return None;
        }
        InputHeader::LegacyBox
    };
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    Some((value, nullable, header))
}

fn completed(value: RustExpr, shape: &RustSlotShape, ctx: LowerCtx<'_>) -> RustExpr {
    let value = apply_result_value_policy_from_ctx(value, ctx);
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    RustExpr::shaped_as(completion, Some(shape.clone()), with_runtime(value))
}

fn cast(
    expr: &Expr,
    owner: &TypeDecl,
    method: &MethodDecl,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Cast { expr: object, .. } = expr else {
        return None;
    };
    if !selected_class_operation(expr, owner, method, TypeOperationKind::Cast, ctx) {
        return None;
    }
    let (value, nullable, input_header) = input(object, env, ctx, refinements)?;
    let value = emit::emit_expr(&value);
    let binary = &owner.source_names.as_ref()?.binary;
    let ty = input_header.rust_type();
    let operation = format!("java_check_original_source_field_class::<{ty}>(present, {binary:?})");
    let retain = input_header.retain();
    let code = if nullable {
        format!("({value}).as_ref().map(|present| {operation}.map(|()| {retain})).transpose()")
    } else {
        format!("{{ let present = &({value}); {operation}.map(|()| {retain}) }}")
    };
    let shape = erased_shape(nullable);
    Some((completed(RustExpr::raw_leaf(code), &shape, ctx), shape))
}

pub(super) fn lower_local(
    statement: &Stmt,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let (owner, method) = emitting_owner_and_method(ctx)?;
    let Stmt::VarDecl {
        initializer: Some(initializer),
        ..
    } = statement
    else {
        return None;
    };
    if !top_level_cast_locals(owner, method, ctx)
        .iter()
        .any(|(local, _)| *local == statement)
    {
        return None;
    }
    cast(initializer, owner, method, env, ctx, refinements)
}

pub(super) fn lower_field(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::FieldAccess(receiver, _, _) = expr else {
        return None;
    };
    let (owner, method) = emitting_owner_and_method(ctx)?;
    if !original_field_operands(method).contains(expr) {
        return None;
    }
    let field = selected_field(expr, owner, method, ctx)?;
    if matches!(field.projection, Projection::CheckedMap { .. }) {
        return None;
    }
    let (value, nullable) =
        if let Some((cast, shape)) = cast(receiver, owner, method, env, ctx, refinements) {
            (cast, shape.optional_element_type().is_some())
        } else {
            if !top_level_cast_locals(owner, method, ctx)
                .iter()
                .any(|(_, reads)| reads.contains(expr))
            {
                return None;
            }
            let (value, nullable, InputHeader::Canonical) = input(receiver, env, ctx, refinements)? else {
                return None;
            };
            (value, nullable)
        };
    let value = emit::emit_expr(&value);
    let input = if nullable {
        format!("({value}).as_ref()")
    } else {
        format!("Some(&({value}))")
    };
    let tag = tag(owner, field.declaration);
    let ty = emit::emit_type(&view_type(&field, ctx));
    let code = format!("java_read_original_source_field::<{tag}, {ty}, JavaErasedValue>({input})");
    let shape = match field.projection {
        Projection::GenericReference => erased_shape(true),
        Projection::Independent(slot) => slot,
        Projection::CheckedMap { .. } => unreachable!(),
    };
    Some((completed(RustExpr::raw_leaf(code), &shape, ctx), shape))
}

pub(super) fn lower_checked_map_view(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let (owner, method) = emitting_owner_and_method(ctx)?;
    let Expr::FieldAccess(receiver, _, _) = expr else { return None; };
    let field = selected_field(expr, owner, method, ctx)?;
    if !matches!(field.projection, Projection::CheckedMap { .. })
        || !original_field_operands(method).contains(expr)
    {
        return None;
    }
    let (cast, shape) = cast(receiver, owner, method, env, ctx, refinements)?;
    let arg = emit::emit_expr(&cast);
    let arg = if shape.optional_element_type().is_some() {
        format!("({arg}).as_ref()")
    } else {
        format!("Some(&({arg}))")
    };
    let tag = tag(owner, field.declaration);
    let ty = emit::emit_type(&view_type(&field, ctx));
    let read = RustExpr::raw_leaf(format!("java_read_original_source_field::<{tag}, {ty}, JavaErasedValue>({arg})"));
    Some(with_runtime(apply_result_value_policy_from_ctx(read, ctx)))
}

pub(super) fn lower_instanceof(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::InstanceOf {
        expr: object,
        binding: None,
        ..
    } = expr
    else {
        return None;
    };
    let (owner, method) = emitting_owner_and_method(ctx)?;
    if !selected_class_operation(expr, owner, method, TypeOperationKind::InstanceOf, ctx)
        || field_sites(owner, ctx).is_empty()
    {
        return None;
    }
    let (value, nullable, input_header) = input(object, env, ctx, refinements)?;
    let ty = input_header.rust_type();
    let value = emit::emit_expr(&value);
    let binary = &owner.source_names.as_ref()?.binary;
    let text = if nullable {
        format!(
            "({value}).as_ref().is_some_and(|present| java_original_source_class_matches::<{ty}>(present, {binary:?}))"
        )
    } else {
        format!("java_original_source_class_matches::<{ty}>(&({value}), {binary:?})")
    };
    Some(with_runtime(RustExpr::raw_leaf(text)))
}

pub(super) fn lower_erasure(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let target = slot_target_shape(slot)?;
    if target.ownership != OwnershipShape::Owned
        || target.dispatch != DispatchShape::ErasedObject
        || !context_param_is_declared_java_object(crate::types::without_nullable(&target.java_ty))
        || !native_object_erasure_uses_default_backend(&target.java_ty, ctx)
        || (matches!(expr, Expr::New { .. }) && !crate::call_plan::new_expression_has_source_constructor_proof(expr))
    {
        return None;
    }
    let legacy = !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts);
    if legacy {
        let mut payload = target.clone();
        payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
        if rust_type_for_slot_with_facts_and_representations(
            &payload, ctx.facts, ctx.representations,
        ) != crate::slot_render::erased_object_rust_type() {
            return None;
        }
    }
    let actual = physical_call_value_shape(expr, env, ctx);
    let payload = crate::types::without_nullable(&actual.java_ty);
    let JavaType::Named { name, args } = payload else {
        return None;
    };
    if actual.dispatch != DispatchShape::Concrete
        || args.is_empty()
        || args
            .iter()
            .any(|arg| matches!(arg, JavaType::Unknown(_) | JavaType::Wildcard(_)))
    {
        return None;
    }
    let owner = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    if field_sites(owner, ctx).is_empty() || args.len() != owner.type_params.len() {
        return None;
    }
    let mut physical = actual.clone();
    physical.java_ty = payload.clone();
    physical.ownership = OwnershipShape::Owned;
    let header = rust_type_for_slot_with_facts_and_representations(
        &physical,
        ctx.facts,
        ctx.representations,
    );
    if !rust_type_is_top_level_shared_handle(&header) {
        return None;
    }
    let nullable_input = actual.optional_element_type().is_some();
    let nullable_target = target.optional_element_type().is_some();
    if nullable_input && !nullable_target {
        return None;
    }
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let value = emit::emit_expr(&value);
    let source = crate::java_naming::rust_name_for_java_named_type(&owner.name);
    let factory = field_reference_factory_name(owner, ctx.support_local_type_program);
    let header = emit::emit_type(&header);
    let retained = format!("{source}::{factory}(<{header} as Clone>::clone(present))");
    let retained = if legacy {
        format!("Box::new({retained}) as Box<dyn std::any::Any>")
    } else {
        retained
    };
    let code = if nullable_input {
        format!("({value}).as_ref().map(|present| {retained})")
    } else if nullable_target {
        format!("{{ let present = &({value}); Some({retained}) }}")
    } else {
        format!("{{ let present = &({value}); {retained} }}")
    };
    Some(RustExpr::shaped_as(
        RustExprShape::SlotAdapted,
        Some(target.clone()),
        with_runtime(RustExpr::raw_leaf(code)),
    ))
}
