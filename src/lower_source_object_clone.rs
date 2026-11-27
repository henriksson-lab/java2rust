//! Native Object.clone creates a new SOURCE owner after a proved shallow copy.
//! Its result is a physical producer, never an erased payload inferred by name.
use super::*;

struct FieldShallowCopy {
    _owner: String,
    _field: String,
    _shape: RustSlotShape,
    _physical: RustType,
}
struct Plan {
    owner: String,
    source_lineage: Vec<String>,
    shape: RustSlotShape,
    placement: crate::storage_strategy::StoragePlacement,
    cloneable: bool,
    hierarchy: bool,
    _fields: Vec<FieldShallowCopy>,
}
fn selection(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<crate::resolve::NativeObjectSuperCloneSelection> {
    let dynamic = ctx.current_type?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|ty| ty.name.as_str())
        .unwrap_or(dynamic);
    ctx.source_symbols.native_object_super_clone_selection(
        expr,
        lexical,
        dynamic,
        env.type_env(),
        ctx.facts,
    )
}
fn declared_primitive(field: &JavaType, shape: &RustSlotShape) -> bool {
    matches!(field, JavaType::Primitive(_))
        && field == &shape.java_ty
        && matches!(
            shape.ownership,
            OwnershipShape::Owned | OwnershipShape::CopyValue
        )
        && shape.view == ViewShape::Native
        && shape.dispatch == DispatchShape::Concrete
        && !shape.native_allocation.shared()
        && shape.nested_native_allocations.is_empty()
}
fn field_copy(
    owner: &TypeDecl,
    field: &crate::java_ir::FieldDecl,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<FieldShallowCopy> {
    let shape = ctx
        .signatures
        .field_shape_for_declared_field(owner, field)?
        .clone();
    field_copy_with_shape(owner, field, shape, env, ctx)
}
fn field_copy_with_shape(
    owner: &TypeDecl,
    field: &crate::java_ir::FieldDecl,
    shape: RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<FieldShallowCopy> {
    let physical =
        rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations);
    if matches!(field.ty, JavaType::Primitive(_)) {
        if !declared_primitive(&field.ty, &shape) {
            return None;
        }
    } else {
        if shape.ownership != OwnershipShape::Owned {
            return None;
        }
        // A reference projected onto a scalar is not a shallow reference copy.
        if matches!(
            crate::types::without_nullable(&shape.java_ty),
            JavaType::Primitive(_)
        ) {
            return None;
        }
        let mut nonnull = shape.clone();
        nonnull.java_ty = crate::types::without_nullable(&shape.java_ty).clone();
        if let Some(nominal) = &nonnull.nominal_java_ty {
            nonnull.nominal_java_ty = Some(crate::types::without_nullable(nominal).clone());
        }
        if let JavaType::Named { name, .. } = &nonnull.java_ty
            && let Some(declaration) = find_context_type_decl_by_erased_name(ctx, name)
            && declaration.kind == TypeKind::Interface
        {
            if !ctx.source_emission.contains_declaration(declaration) {
                return None;
            }
            crate::source_interface_projection::current_header_copy_contract(
                &nonnull,
                Some(ctx.support_local_type_program),
                Some(ctx.signatures),
                ctx.facts,
                ctx.representations,
            )?;
        }
        if !class_reference::retained_capture(&shape, env, ctx)
            && !captured_assignment_copy_is_header(&shape, env, ctx)
        {
            return None;
        }
    }
    Some(FieldShallowCopy {
        _owner: owner.name.clone(),
        _field: field.name.clone(),
        _shape: shape,
        _physical: physical,
    })
}
/// Declared fields do not describe generated enclosing-instance/monitor state.
/// Keep those layouts outside this proof until their copy/reset operation is
/// explicitly represented. This gate applies even to ancestors with no fields.
fn synthetic_scope(owner: &TypeDecl, ctx: LowerCtx) -> Result<(), &'static str> {
    if owner.compiler_anonymous_origin.is_some()
        || ctx
            .facts
            .captures
            .outer_this_type_for_type(&owner.name)
            .is_some()
    {
        return Err(
            "native Object.clone synthetic enclosing capture has no shallow header-copy certificate",
        );
    }
    if crate::item_assembly::type_declares_synchronized_instance_method(owner) {
        return Err(
            "native Object.clone synthetic monitor requires a fresh monitor construction receipt",
        );
    }
    Ok(())
}
fn plan(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<Result<Plan, &'static str>> {
    let selected = match selection(expr, env, ctx) {
        Some(selected) => selected,
        None => {
            // A previously selected native declaration is not permission to
            // reuse stale storage/owner authority after replay declines.
            if matches!(expr,Expr::Call{receiver:Some(receiver),name,args,resolved:Some(call),..}
                if matches!(receiver.as_ref(),Expr::Super) && name=="clone" && args.is_empty()
                && call.declaring_type=="java.lang.Object" && call.rust_name=="clone")
            {
                return Some(Err(
                    "selected native Object.clone current SOURCE selection cannot be replayed",
                ));
            }
            return None;
        }
    };
    // A proven non-Cloneable receiver always throws before shallow copying;
    // absence of a successful-allocation recipe cannot change that behavior.
    if !selected.native_cloneable {
        return Some(Ok(Plan {
            owner: selected.dynamic_owner,
            source_lineage: vec![],
            shape: crate::shape_projection::storage_shape_for_java_type(
                ctx.representations,
                JavaType::Named {
                    name: "java.lang.Object".into(),
                    args: vec![],
                },
            ),
            placement: Default::default(),
            cloneable: false,
            hierarchy: false,
            _fields: vec![],
        }));
    }
    Some((|| {
        let owner = find_context_type_decl_by_erased_name(ctx, &selected.dynamic_owner)
            .ok_or("native Object.clone dynamic SOURCE declaration is unavailable")?;
        if owner.kind != TypeKind::Class
            || !owner.type_params.is_empty()
            || !ctx.source_emission.contains_declaration(owner)
            || ctx.representations.current_source_owner_in_program(
                &owner.name,
                ctx.facts,
                ctx.support_local_type_program,
            ) != Some(owner.name.as_str())
        {
            return Err(
                "native Object.clone requires an exact emitted nongeneric dynamic SOURCE owner",
            );
        }
        let mut lineage = Vec::new();
        let mut seen = BTreeSet::new();
        if selected.dynamic_source_owners.first() != Some(&owner.name) {
            return Err("native Object.clone dynamic SOURCE lineage does not match its owner");
        }
        for name in &selected.dynamic_source_owners {
            if !seen.insert(name.clone()) {
                return Err("native Object.clone SOURCE lineage is ambiguous");
            }
            let declaration = find_context_type_decl_by_erased_name(ctx, name)
                .ok_or("native Object.clone SOURCE ancestor is unavailable")?;
            if declaration.kind != TypeKind::Class
                || !declaration.type_params.is_empty()
                || !ctx.source_emission.contains_declaration(declaration)
                || ctx.representations.current_source_owner_in_program(
                    &declaration.name,
                    ctx.facts,
                    ctx.support_local_type_program,
                ) != Some(declaration.name.as_str())
            {
                return Err(
                    "native Object.clone SOURCE ancestor has no exact emitted nongeneric context",
                );
            }
            synthetic_scope(declaration, ctx)?;
            lineage.push(declaration);
        }
        if !crate::inherited_members::external_inherited_instance_fields_for_type(owner, ctx.facts)
            .is_empty()
        {
            return Err("native Object.clone external synthetic field inventory is unsupported");
        }
        let inherited = crate::inherited_members::inherited_instance_fields_for_type(
            owner,
            ctx.support_local_type_program,
        );
        let expected: Vec<_> = lineage
            .iter()
            .skip(1)
            .flat_map(|declaration| {
                declaration
                    .members
                    .iter()
                    .filter_map(move |member| match member {
                        Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                            Some((*declaration, field))
                        }
                        _ => None,
                    })
            })
            .collect();
        if expected.len() != inherited.len()
            || expected.iter().any(|(declaration, field)| {
                inherited
                    .iter()
                    .filter(|actual| {
                        actual.declaring_type() == declaration.name && actual.field() == *field
                    })
                    .count()
                    != 1
            })
        {
            return Err("native Object.clone inherited field inventory is incomplete or stale");
        }
        let placement = source_shared_storage_placement(&owner.name, ctx);
        if !placement.is_implemented()
            || (!placement.shared() && (placement.interior_mutable() || placement.sync()))
        {
            return Err("native Object.clone SOURCE storage has no exact owning representation");
        }
        // A settled plain SOURCE value is valid when identity does not escape.
        // Copying it creates the fresh object value; this grants no Arc/header
        // erasure capability. Observed aliases already demand shared storage.
        let mut shape = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            JavaType::Named {
                name: owner.name.clone(),
                args: vec![],
            },
        );
        shape.ownership = OwnershipShape::Owned;
        shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let rendered = rust_type_for_slot_with_facts_and_representations(
            &shape,
            ctx.facts,
            ctx.representations,
        );
        let emitted = ctx
            .source_emission
            .rust_owner(&owner.name)
            .ok_or("native Object.clone SOURCE owner is not emitted")?;
        let concrete = placement.wrap(emitted.to_string());
        let hierarchy = if emit::emit_type(&rendered) == concrete {
            false
        } else {
            let (carrier,_)=ctx.representations.source_hierarchy_carrier_parts_for_variant(&owner.name)
                .ok_or("native Object.clone final owner has no exact concrete or closed dynamic header")?;
            if emit::emit_type(&rendered) != carrier {
                return Err("native Object.clone closed owner does not match its produced slot");
            }
            true
        };
        let mut fields = Vec::new();
        if selected.native_cloneable {
            for member in &owner.members {
                if let Member::Field(field) = member
                    && !field.modifiers.contains(&Modifier::Static)
                {
                    fields.push(field_copy(owner,field,env,ctx).ok_or("native Object.clone reference field has no current shallow header-copy certificate")?);
                }
            }
            for inherited in inherited {
                let declaring =
                    find_context_type_decl_by_erased_name(ctx, inherited.declaring_type())
                        .ok_or("native Object.clone inherited field owner is unavailable")?;
                if !declaring.type_params.is_empty() {
                    return Err(
                        "native Object.clone generic inherited fields require exact substituted storage proof",
                    );
                }
                let actual=ctx.signatures.field_shape(&owner.name,inherited.rust_name())
                    .ok_or("native Object.clone inherited field is missing its settled dynamic-owner storage slot")?.clone();
                fields.push(field_copy_with_shape(declaring,inherited.field(),actual,env,ctx)
                    .ok_or("native Object.clone inherited reference field has no current shallow header-copy certificate")?);
            }
        }
        Ok(Plan {
            owner: owner.name.clone(),
            source_lineage: selected.dynamic_source_owners,
            shape,
            placement,
            cloneable: selected.native_cloneable,
            hierarchy,
            _fields: fields,
        })
    })())
}
fn current_support_declaration<'a>(selected: &str, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    let owner = ctx.representations.current_source_owner_in_program(
        selected,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    // This exact support census was authenticated above. Separate primary and
    // summary products must not turn its declaration into a cross-role ambiguity.
    let mut declarations = ctx
        .support_local_type_program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .filter(|declaration| declaration.name == owner);
    let declaration = declarations.next()?;
    declarations.next().is_none().then_some(declaration)
}

/// Resolve a SOURCE class in the current type namespace; never guess a
/// target by an erased leaf or by its Rust rendering.
fn selected_class_target<'a>(
    ty: &JavaType,
    env: &ShapeEnv,
    ctx: LowerCtx<'a>,
) -> Option<&'a TypeDecl> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(ty, ctx) {
        return None;
    }
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let selected =
        ctx.source_symbols
            .selected_source_type_in_body(name, lexical, env.type_env())?;
    let declaration = current_support_declaration(&selected, ctx)?;
    if declaration.kind != TypeKind::Class
        || !declaration.type_params.is_empty()
        || !ctx.source_emission.contains_declaration(declaration)
        || crate::native_jdk_string::replacement_backend_selected(
            &selected,
            &crate::effective_facts::EffectiveFacts::new(ctx.facts),
        )
    {
        return None;
    }
    Some(declaration)
}

fn selected_native_object_target(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return false;
    };
    if !args.is_empty()
        || !matches!(name.as_str(), "Object" | "java.lang.Object")
        || !native_object_erasure_uses_default_backend(ty, ctx)
        || java_type_is_in_scope_type_parameter(ty, ctx)
    {
        return false;
    }
    let prefix = name.split('.').next().unwrap();
    let types = env.type_env();
    if types.is_type_parameter_name(name)
        || types.is_type_parameter_name(prefix)
        || types.local_type_prefix_blocks(prefix)
        || types
            .static_type_alias(name)
            .is_some_and(|owner| !matches!(owner, "Object" | "java.lang.Object"))
        || crate::call_plan::java_type_owner_is_parsed_source(name, types, ctx.facts)
    {
        return false;
    }
    if let Some(scope) = types.scoped_type_prefix_bindings() {
        if name.contains('.') && scope.get(prefix).is_some() {
            return false;
        }
        if scope.get(name).is_some_and(|owner| {
            owner
                .as_deref()
                .is_none_or(|owner| !matches!(owner, "Object" | "java.lang.Object"))
        }) {
            return false;
        }
    }
    true
}

/// Complete the Java checkcast before independent destination erasure. Only
/// this producer's exact successful owner/complete class lineage can prove a
/// negative. A general SOURCE slot says nothing about its dynamic subclass.
pub(super) fn cast(
    ty: &JavaType,
    source: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    let plan = match plan(source, env, ctx)? {
        Ok(plan) => plan,
        Err(reason) => {
            return Some((
                crate::unsupported::compile_error_expr(reason),
                value_shape(ty.clone()),
            ));
        }
    };
    let mut target =
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty.clone());
    target = ctx
        .representations
        .current_source_slot_view(&target, ctx.facts)
        .unwrap_or(target);
    target.ownership = OwnershipShape::Owned;
    target.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if !plan.cloneable {
        // This operation has no successful value. Discharge CNSE first and use
        // a never-valued tail, rather than fabricating a typed owner for it.
        let (failed, _) = lower(source, env, ctx)?;
        let value = RustExpr::Block {
            stmts: vec![RustStmt::Expr(failed)],
            tail: Some(Box::new(RustExpr::MacroCall {
                macro_name: "unreachable".into(),
                args: vec![rust_string_literal_projection(
                    "non-Cloneable native Object.clone cannot complete normally",
                )],
            })),
        };
        return Some((
            RustExpr::shaped_as(RustExprShape::PlainValue, Some(target.clone()), value),
            target,
        ));
    }
    let declaration = match selected_class_target(ty, env, ctx) {
        Some(declaration) => declaration,
        None if selected_native_object_target(ty, env, ctx) => return None,
        None => {
            return Some((
                crate::unsupported::compile_error_expr(
                    "exact SOURCE producer reference cast requires a current selected SOURCE class or checked runtime facet",
                ),
                target,
            ));
        }
    };
    if plan.source_lineage.contains(&declaration.name) {
        return None;
    }
    // Every possible superclass is in the selected complete lineage; an exact
    // fresh instance cannot be an unrelated SOURCE class. Still execute its
    // producer first, with all exceptions/effects and exactly one fresh birth.
    let (produced, _) = lower(source, env, ctx)?;
    let name = env.fresh_local_name("__java_checked_source_cast_owner");
    let failure = function_call_projection(
        RustExpr::raw_leaf(format!(
            "Result::<{}, JavaException>::Err",
            emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                &target,
                ctx.facts,
                ctx.representations
            ))
        )),
        vec![java_class_cast_exception_expr()],
    );
    let failure = apply_result_value_policy_from_ctx(failure, ctx);
    let value = RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&name, produced)],
        tail: Some(Box::new(failure)),
    };
    Some((
        RustExpr::shaped_as(RustExprShape::PlainValue, Some(target.clone()), value),
        target,
    ))
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    plan(expr, env, ctx)?.ok().map(|plan| plan.shape)
}
pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    let plan = match plan(expr, env, ctx)? {
        Ok(plan) => plan,
        Err(reason) => {
            return Some((
                crate::unsupported::compile_error_expr(reason),
                value_shape(JavaType::Named {
                    name: "java.lang.Object".into(),
                    args: vec![],
                }),
            ));
        }
    };
    let value = if !plan.cloneable {
        let Some(owner) = current_support_declaration(&plan.owner, ctx) else {
            return Some((
                crate::unsupported::compile_error_expr(
                    "selected native Object.clone receiver binary class metadata cannot be replayed",
                ),
                plan.shape,
            ));
        };
        let message = crate::java_naming::source_binary_class_name(
            owner,
            ctx.support_local_type_program.package.as_deref(),
        );
        let error = function_call_projection(
            RustExpr::path(["JavaException", "new"]),
            vec![
                rust_string_literal_projection("CloneNotSupportedException"),
                receiver_method_call_projection_exact(
                    rust_string_literal_projection(&message),
                    "to_string",
                    vec![],
                ),
            ],
        );
        let result = function_call_projection(
            RustExpr::raw_leaf(format!(
                "Result::<{}, JavaException>::Err",
                emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                    &plan.shape,
                    ctx.facts,
                    ctx.representations
                ))
            )),
            vec![error],
        );
        apply_result_value_policy_from_ctx(result, ctx)
    } else {
        let receiver = if let Some(handle) = ctx.current_self_handle {
            let payload = shared_storage_receiver_projection(
                RustExpr::Var(handle.into()),
                plan.placement,
                false,
            );
            let payload = if plan.placement.interior_mutable() {
                deref_borrowed_projection(payload)
            } else {
                payload
            };
            force_shared_borrow_projection(payload)
        } else {
            this_expr()
        };
        let copied = function_call_projection(
            RustExpr::path(["std", "clone", "Clone", "clone"]),
            vec![receiver],
        );
        // The statement boundary ends any original-owner loan before birth.
        let name = env.fresh_local_name("__java_shallow_clone_payload");
        let fresh = if plan.hierarchy {
            wrap_source_hierarchy_carrier_variant_value(
                RustExpr::Var(name.clone()),
                &plan.owner,
                ctx.representations,
            )
        } else {
            crate::slot_render::storage_placement_construction_expr(
                plan.placement,
                RustExpr::Var(name.clone()),
            )
        };
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(&name, copied)],
            tail: Some(Box::new(fresh)),
        }
    };
    let _ = plan.owner;
    Some((
        RustExpr::shaped_as(RustExprShape::PlainValue, Some(plan.shape.clone()), value),
        plan.shape,
    ))
}

#[cfg(test)]
mod contracts {
    use super::*;
    #[test]
    fn primitive_shallow_copy_permission_requires_declared_primitive_not_projected_reference() {
        let primitive = JavaType::Primitive(PrimitiveType::Int);
        let shape = RustSlotShape::for_storage(primitive.clone());
        assert!(declared_primitive(&primitive, &shape));
        assert!(!declared_primitive(
            &JavaType::Named {
                name: "java.lang.Integer".into(),
                args: vec![]
            },
            &shape
        ));
        let mut borrowed = shape;
        borrowed.ownership = OwnershipShape::SharedBorrow;
        assert!(!declared_primitive(&primitive, &borrowed));
    }
}

#[cfg(test)]
mod prepared_contracts {
    use super::*;
    fn input(source: &str) -> (&'static Expr, ShapeEnv, LowerCtx<'static>) {
        let base = generic_return_carrier_contracts::prepared(source);
        let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "copy" => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("direct selected native clone")
        };
        let ctx = LowerCtx {
            current_method_decl: Some(method),
            ..base
        };
        let env = actual_method_env(owner, method, ctx);
        (expr, env, ctx)
    }
    fn actual_method_env(owner: &TypeDecl, method: &MethodDecl, ctx: LowerCtx) -> ShapeEnv {
        let signature = ctx.signatures.required_method_signature(owner, method);
        let mut env = shape_env_for_method(owner, method, signature, ctx.signatures);
        seed_imported_static_type_aliases(&mut env, ctx.program);
        seed_context_imported_static_type_aliases(&mut env, ctx.support_local_type_program);
        seed_context_imported_static_type_aliases(&mut env, ctx.source_summary_type_program);
        seed_context_static_type_aliases(&mut env, ctx);
        seed_support_type_fields(&mut env, ctx.support_local_type_program, ctx.signatures);
        seed_primary_type_fields(&mut env, ctx.program, ctx.signatures);
        seed_inherited_instance_fields(
            &mut env,
            owner,
            ctx.signatures,
            ctx.support_local_type_program,
        );
        seed_inherited_method_declaring_fields(&mut env, owner, ctx);
        assert!(
            env.type_env().scoped_type_prefix_bindings().is_some(),
            "actual method TYPE namespace must be installed"
        );
        env
    }
    #[test]
    fn native_clone_publishes_fresh_source_header_before_checked_cast() {
        let (expr, env, ctx) = input(
            "class P implements Cloneable {int n; Object copy() throws CloneNotSupportedException{return super.clone();} static int run() throws CloneNotSupportedException{P original=new P();P alias=original;alias.n=3;P copied=(P)original.copy();copied.n=9;return original.n;}}",
        );
        let expected = shape(expr, &env, ctx).expect("actual solved clone output");
        assert!(!matches!(expected.dispatch, DispatchShape::ErasedObject));
        assert_eq!(physical_call_value_shape(expr, &env, ctx), expected);
        let (value, actual) = lower(expr, &env, ctx).unwrap();
        assert_eq!(actual, expected);
        let text = emit::emit_expr(&value);
        assert!(text.contains("__java_shallow_clone_payload"), "{text}");
        assert!(
            text.contains("Rc::new") || text.contains("Arc::new"),
            "{text}"
        );
        assert_eq!(
            text.matches("std::clone::Clone::clone(self)").count(),
            1,
            "{text}"
        );
        assert!(!text.contains("downcast"), "{text}");
        let wrapper = Expr::Cast { origin: Default::default(),
            ty: JavaType::Named {
                name: "Other".into(),
                args: vec![],
            },
            expr: Box::new(expr.clone()),
        };
        assert!(
            selection(&wrapper, &env, ctx).is_none(),
            "a checked cast must never be stripped by clone selection"
        );
    }
    #[test]
    fn settled_plain_source_clone_keeps_exact_value_abi_without_fabricating_header() {
        let (expr, env, ctx) = input(
            "class P implements Cloneable {int n; P copy() throws CloneNotSupportedException{return (P)super.clone();} P duplicate() throws CloneNotSupportedException{return copy();} static int run(){return 0;}}",
        );
        let Expr::Cast { expr: call, .. } = expr else {
            panic!("typed native clone cast")
        };
        let expected = shape(call, &env, ctx).expect("settled SOURCE clone representation");
        let (value, actual) = lower(call, &env, ctx).unwrap();
        assert_eq!(actual, expected);
        let rendered = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &actual,
            ctx.facts,
            ctx.representations,
        ));
        assert_eq!(rendered, "P");
        let text = emit::emit_expr(&value);
        assert!(text.contains("Clone::clone(self)"), "{text}");
        assert!(
            !text.contains("Rc::new") && !text.contains("Arc::new"),
            "{text}"
        );
    }
    #[test]
    fn specialized_hierarchy_cast_uses_current_fresh_producer_shape_for_root_and_child() {
        let (cast, env, base) = input(
            "class P implements Cloneable,Comparable<P>{int value; public int compareTo(P other){return Integer.compare(value,other.value);} P copy() throws CloneNotSupportedException{return(P)super.clone();} static int run(){return 0;}} class Child extends P{int extra;}",
        );
        let root = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let child = base
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Child")
            .unwrap();
        let Expr::Cast { expr: producer, .. } = cast else {
            panic!("selected clone inside hierarchy cast")
        };
        let target = crate::shape_projection::storage_shape_for_java_type(
            base.representations,
            JavaType::Named {
                name: root.name.clone(),
                args: vec![],
            },
        );
        assert!(
            matches!(target.dispatch, DispatchShape::ClosedEnum { .. }),
            "actual closed SOURCE target"
        );
        for ctx in [
            base,
            LowerCtx {
                current_type: Some(&child.name),
                inherited_method_declaring_type: Some(root),
                ..base
            },
        ] {
            let produced =
                shape(producer, &env, ctx).expect("authentic final native producer result");
            assert!(!matches!(produced.dispatch, DispatchShape::ErasedObject));
            let value = lower_expr_for_slot_with_refinements(
                cast,
                &env,
                Slot::Return(target.clone()),
                ctx,
                &ExprRefinements::default(),
            );
            let text = emit::emit_expr(&value);
            assert!(text.contains("__java_shallow_clone_payload"), "{text}");
            assert_eq!(
                text.matches("std::clone::Clone::clone(self)").count(),
                1,
                "{text}"
            );
            assert!(
                !text.contains("java_erased_object_downcast_ref")
                    && !text.contains("invalid Java cast"),
                "{text}"
            );
        }
    }
    #[test]
    fn exact_owner_wrong_class_cast_completes_once_before_catchable_failure_and_erasure() {
        let (expression, env, ctx) = input(
            "class P implements Cloneable{int n; Object copy() throws CloneNotSupportedException{return(Other)super.clone();}static int run(){P original=new P();P alias=original;alias.n=3;return original.n;}}class Other{}",
        );
        let Expr::Cast { ty, expr: source, .. } = expression else {
            panic!("actual unrelated source cast")
        };
        assert!(selected_class_target(ty, &env, ctx).is_some());
        let ordinary = lower_cast_expr_variant_with_refinements(
            expression,
            &env,
            ctx,
            &ExprRefinements::default(),
        );
        let destination = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            },
        );
        let erased = lower_expr_for_slot_with_refinements(
            expression,
            &env,
            Slot::Return(destination),
            ctx,
            &ExprRefinements::default(),
        );
        for value in [ordinary, erased] {
            let text = emit::emit_expr(&value);
            assert_eq!(
                text.matches("std::clone::Clone::clone(self)").count(),
                1,
                "{text}"
            );
            assert!(text.contains("ClassCastException"), "{text}");
            assert!(
                text.find("__java_shallow_clone_payload").unwrap()
                    < text.find("ClassCastException").unwrap(),
                "{text}"
            );
            assert!(
                text.contains("Result::<") && text.contains("Err("),
                "{text}"
            );
        }
        let mut shadow = env.clone();
        shadow.insert_type_param_bound(
            "Other",
            JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            },
        );
        assert!(selected_class_target(ty, &shadow, ctx).is_none());
        let (refused, _) = cast(ty, source, &shadow, ctx).unwrap();
        assert!(emit::emit_expr(&refused).contains("compile_error"));
    }
    #[test]
    fn non_cloneable_checked_cast_throws_native_failure_before_class_cast() {
        let (expression, env, ctx) = input(
            "class P{Object copy() throws CloneNotSupportedException{return(Other)super.clone();}static int run(){return 0;}}class Other{}",
        );
        let value = lower_cast_expr_variant_with_refinements(
            expression,
            &env,
            ctx,
            &ExprRefinements::default(),
        );
        let text = emit::emit_expr(&value);
        assert!(text.contains("CloneNotSupportedException"), "{text}");
        assert!(
            !text.contains("ClassCastException") && !text.contains("Clone::clone"),
            "{text}"
        );
        assert!(
            text.contains("unreachable!"),
            "no fabricated success owner: {text}"
        );
    }
    #[test]
    fn actual_method_type_namespace_selects_own_and_nested_class_across_context_roles() {
        let (_, mut env, base) = input(
            "class P implements Cloneable{static class Child{} P copy() throws CloneNotSupportedException{return(P)super.clone();}static int run(){return 0;}}",
        );
        // Real lowering keeps separate primary/body-summary/support products.
        let primary = Box::leak(Box::new(base.program.clone()));
        let summary = Box::leak(Box::new(base.program.clone()));
        let ctx = LowerCtx {
            program: primary,
            source_summary_type_program: summary,
            ..base
        };
        assert!(!std::ptr::eq(ctx.program, ctx.support_local_type_program));
        assert!(
            SourceContextOwnerKey::new("P")
                .find_context_type(ctx)
                .is_none(),
            "cross-role generic lookup is intentionally ambiguous"
        );
        // Java VALUE bindings do not shadow TYPE names in a cast.
        env.insert_local("P", JavaType::Primitive(PrimitiveType::Int));
        env.insert_local("Child", JavaType::Primitive(PrimitiveType::Int));
        for (written, owner) in [("P", "P"), ("P.Child", "P.Child"), ("Child", "P.Child")] {
            let selected = selected_class_target(
                &JavaType::Named {
                    name: written.into(),
                    args: vec![],
                },
                &env,
                ctx,
            )
            .expect("actual current TYPE selection");
            assert_eq!(selected.name, owner);
            assert!(
                ctx.support_local_type_program
                    .types
                    .iter()
                    .flat_map(type_decl_and_nested_types)
                    .any(|candidate| std::ptr::eq(candidate, selected))
            );
        }
        env.insert_type_param_bound(
            "P",
            JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            },
        );
        assert!(
            selected_class_target(
                &JavaType::Named {
                    name: "P.Child".into(),
                    args: vec![]
                },
                &env,
                ctx
            )
            .is_none()
        );
    }
    #[test]
    fn source_target_ambiguity_and_replacement_keep_their_negative_authority() {
        let (_, env, ctx) = input(
            "interface A{class Target{}}interface B{class Target{}}class P implements Cloneable,A,B{P copy() throws CloneNotSupportedException{return(P)super.clone();}static int run(){return 0;}}",
        );
        let ambiguous = JavaType::Named {
            name: "Target".into(),
            args: vec![],
        };
        // The real lexical ambiguity is rejected even when no positive alias
        // was published for this unused name in the method prefix table.
        assert!(selected_class_target(&ambiguous, &env, ctx).is_none());
        // Explicitly exercise an ambiguity stored in the TYPE-prefix receipt.
        // This constructs only a negative namespace product, not Java source
        // or a permission to select either competing class.
        let imports = [
            ImportDecl {
                path: "A".into(),
                is_static: true,
                is_wildcard: true,
            },
            ImportDecl {
                path: "B".into(),
                is_static: true,
                is_wildcard: true,
            },
        ];
        let bindings = ctx
            .source_symbols
            .scoped_type_prefix_bindings("P", &imports)
            .unwrap();
        assert_eq!(bindings.get("Target"), Some(None));
        let mut explicit = env.clone();
        explicit.set_scoped_type_prefix_bindings(bindings);
        assert!(selected_class_target(&ambiguous, &explicit, ctx).is_none());
        let own = JavaType::Named {
            name: "P".into(),
            args: vec![],
        };
        assert!(selected_class_target(&own, &env, ctx).is_some());
        let mut replaced = ctx.facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "P".into(),
                rust_type_name: "P".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        let changed = LowerCtx {
            facts: &replaced,
            ..ctx
        };
        assert!(
            selected_class_target(&own, &env, changed).is_none(),
            "a stale source lease cannot borrow a replacement provider"
        );
    }
    #[test]
    fn non_cloneable_messages_use_original_binary_owner_across_real_context_roles() {
        let (_, _, base) = input(
            "class P{Object copy() throws CloneNotSupportedException{return super.clone();}static class Nested{Object copy() throws CloneNotSupportedException{return super.clone();}}static int run(){return 0;}}",
        );
        let primary = Box::leak(Box::new(base.program.clone()));
        let summary = Box::leak(Box::new(base.program.clone()));
        for (binary, expected) in [("P", "\"P\""), ("P$Nested", "\"P$Nested\"")] {
            let owner = base
                .support_local_type_program
                .types
                .iter()
                .flat_map(type_decl_and_nested_types)
                .find(|ty| {
                    ty.source_names
                        .as_ref()
                        .is_some_and(|names| names.binary == binary)
                })
                .unwrap();
            let method = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == "copy" => Some(method),
                    _ => None,
                })
                .unwrap();
            let Stmt::Return(Some(source)) = &method.body.as_ref().unwrap().statements[0] else {
                panic!("actual native clone")
            };
            let ctx = LowerCtx {
                program: primary,
                source_summary_type_program: summary,
                current_type: Some(&owner.name),
                current_method_decl: Some(method),
                ..base
            };
            let env = actual_method_env(owner, method, ctx);
            let (value, _) = lower(source, &env, ctx).unwrap();
            let text = emit::emit_expr(&value);
            assert!(
                text.contains("CloneNotSupportedException") && text.contains(expected),
                "{text}"
            );
            if binary.contains('$') {
                assert!(
                    !text.contains("\"P.Nested\""),
                    "canonical dots are not a JVM binary class name: {text}"
                );
            }
        }
    }
    #[test]
    fn selected_non_cloneable_throws_without_successful_header_or_field_copy_permission() {
        let (expr, env, ctx) = input(
            "class P {String text; synchronized void touch(){} Object copy() throws CloneNotSupportedException{return super.clone();} static int run(){return 0;}}",
        );
        let (value, _) = lower(expr, &env, ctx)
            .expect("selected failure is representable without successful allocation");
        let text = emit::emit_expr(&value);
        assert!(text.contains("CloneNotSupportedException"), "{text}");
        assert!(
            !text.contains("compile_error")
                && !text.contains("Clone::clone")
                && !text.contains("Rc::new"),
            "{text}"
        );
    }
    #[test]
    fn monitor_synthetic_state_is_not_certified_by_declared_field_inventory() {
        let ctx = generic_return_carrier_contracts::prepared(
            "class P implements Cloneable { synchronized void touch(){} static int run(){return 0;} }",
        );
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        assert!(
            synthetic_scope(owner, ctx)
                .unwrap_err()
                .contains("fresh monitor")
        );
    }
    #[test]
    fn actual_enclosing_instance_capture_requires_separate_copy_receipt() {
        let ctx = generic_return_carrier_contracts::prepared(
            "class P {int n; class Inner implements Cloneable {int read(){return P.this.n;} Object copy() throws CloneNotSupportedException{return super.clone();}} static int run(){return 0;}}",
        );
        let owner = ctx
            .program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .find(|ty| {
                ctx.facts
                    .captures
                    .outer_this_type_for_type(&ty.name)
                    .is_some()
            })
            .expect("real semantic enclosing-instance capture");
        assert!(
            synthetic_scope(owner, ctx)
                .unwrap_err()
                .contains("synthetic enclosing capture")
        );
    }
    #[test]
    fn legacy_string_reference_field_does_not_acquire_shallow_clone_from_rust_clone() {
        // The prepared production pipeline deliberately selects managed text.
        // Test the compatibility backend at its field-proof kernel instead,
        // without changing permissions after a signature solve.
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        assert!(!facts.java_string_identity_representation);
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let parsed = crate::parser::parse_java_source("class Legacy {String text;}");
        let owner = &parsed.program.types[0];
        let Member::Field(field) = &owner.members[0] else {
            panic!("actual reference declaration")
        };
        let actual = RustSlotShape::for_storage(JavaType::String);
        assert_eq!(
            rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            ),
            RustType::String
        );
        assert!(field_copy_with_shape(owner, field, actual, &ShapeEnv::new(), ctx).is_none());
    }
    #[test]
    fn managed_prepared_string_field_has_current_shallow_header_copy_permission() {
        let (expr, env, ctx) = input(
            "class P implements Cloneable {String text=\"x\"; Object copy() throws CloneNotSupportedException{return super.clone();} static int run() throws CloneNotSupportedException{P original=new P();P alias=original;alias.text=\"y\";Object copied=original.copy();return original.text.length();}}",
        );
        assert!(ctx.facts.java_string_identity_representation);
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let field = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Field(field) if field.name == "text" => Some(field),
                _ => None,
            })
            .unwrap();
        let actual = ctx
            .signatures
            .field_shape_for_declared_field(owner, field)
            .unwrap();
        let mut nonnull = actual.clone();
        nonnull.java_ty = crate::types::without_nullable(&actual.java_ty).clone();
        assert_eq!(
            rust_type_for_slot_with_facts_and_representations(
                &nonnull,
                ctx.facts,
                ctx.representations
            ),
            RustType::Named("JavaString".into())
        );
        assert!(field_copy(owner, field, &env, ctx).is_some());
        assert!(shape(expr, &env, ctx).is_some());
    }
}
