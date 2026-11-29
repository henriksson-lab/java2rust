//! Complete positive parent-carrier to owning SOURCE interface conversion.
//! Every executable variant reuses its already authenticated owning adapter.
use super::*;

struct Selected {
    carrier: String,
    actual: RustSlotShape,
    target: RustSlotShape,
    target_rust: String,
    arms: Vec<(String, String)>,
}
fn select(parent: &TypeDecl, target: &RustSlotShape, ctx: LowerCtx) -> Option<Selected> {
    if ctx.representations.world_plan().is_jvm()
        || parent.kind != TypeKind::Class
        || !parent.type_params.is_empty()
        || ctx
            .representations
            .anonymous_class_base_requires_virtual_carrier(&parent.name)
        || !ctx.source_emission.contains_exact_named_declaration(parent)
    {
        return None;
    }
    ctx.representations.current_source_owner_in_program(
        &parent.name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    let target_java = crate::types::without_nullable(target.nominal_java_type());
    let JavaType::Named { name, args } = target_java else {
        return None;
    };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(target_java, ctx) {
        return None;
    }
    let interface = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    if interface.kind != TypeKind::Interface
        || !interface.type_params.is_empty()
        || !ctx
            .source_emission
            .contains_exact_named_declaration(interface)
    {
        return None;
    }
    let crate::representation::ObjectRepresentation::SourceHierarchyCarrier {
        carrier_name,
        variants,
    } = ctx
        .representations
        .type_representation(&parent.name)?
        .representation()
    else {
        return None;
    };
    if variants.is_empty() {
        return None;
    }
    let _lease = crate::source_interface_projection::acquire_catalog_lease_with_source_context(
        ctx.facts,
        ctx.representations,
        ctx.support_local_type_program,
        ctx.signatures,
        ctx.source_emission,
    )?;
    let mut owned = target.clone();
    owned.java_ty = crate::types::without_nullable(&owned.java_ty).clone();
    owned.nominal_java_ty = Some(target_java.clone());
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let catalog = crate::source_interface_projection::selected_capability_plan(&owned, ctx.facts)?;
    if catalog.canonical_copy_contract.is_none()
        || !catalog.target_aliases.contains(&owned.java_ty)
        || !catalog.target_aliases.contains(owned.nominal_java_type())
    {
        return None;
    }
    let mut canonical = owned.clone();
    canonical.java_ty = catalog.owned_shape.java_ty.clone();
    canonical.nominal_java_ty = catalog.owned_shape.nominal_java_ty.clone();
    if canonical != catalog.owned_shape {
        return None;
    }
    crate::source_interface_projection::current_header_copy_contract(
        &owned,
        Some(ctx.support_local_type_program),
        Some(ctx.signatures),
        ctx.facts,
        ctx.representations,
    )?;
    let target_rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &owned,
        ctx.facts,
        ctx.representations,
    ));
    if target_rust != catalog.owned_rust_type
        || !matches!(
            owned.dispatch,
            DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. }
        )
    {
        return None;
    }
    let confirmed = source_parent_projection::confirmed(ctx);
    let mut arms = Vec::new();
    let mut seen = BTreeSet::new();
    for variant in variants {
        if !seen.insert(variant.clone()) {
            return None;
        }
        let mut leaves = ctx
            .support_local_type_program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .filter(|ty| crate::java_naming::rust_name_for_java_named_type(&ty.name) == *variant);
        let leaf = leaves.next()?;
        if leaves.next().is_some()
            || leaf.kind != TypeKind::Class
            || !leaf.type_params.is_empty()
            || leaf.modifiers.contains(&Modifier::Abstract)
            || leaf.compiler_anonymous_origin.is_some()
            || !ctx.source_emission.contains_exact_named_declaration(leaf)
        {
            return None;
        }
        let mut copies = confirmed.iter().filter(|proof| {
            proof.source_owner() == leaf.name && proof.target_owner() == parent.name
        });
        let copy = copies.next()?;
        if copies.next().is_some() {
            return None;
        }
        let header=crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
            leaf,ctx.support_local_type_program,ctx.source_summary_type_program,ctx.facts,ctx.representations,ctx.signatures)?;
        let mut adapters = catalog
            .arms
            .iter()
            .filter(|arm| arm.carrier == header.physical_header);
        let adapter = adapters.next()?;
        if adapters.next().is_some() {
            return None;
        }
        if copy.target_rust_type() != carrier_name {
            return None;
        }
        // owned_value is selected catalogue data, not parsed/guessed Rust text.
        // Its `value` denotes a borrowed owning leaf header in the match below.
        arms.push((variant.clone(), adapter.owned_value.clone()));
    }
    let mut actual = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        JavaType::Named {
            name: parent.name.clone(),
            args: vec![],
        },
    );
    actual.ownership = OwnershipShape::Owned;
    actual.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &actual,
        ctx.facts,
        ctx.representations,
    )) != *carrier_name
    {
        return None;
    }
    Some(Selected {
        carrier: carrier_name.clone(),
        actual,
        target: owned,
        target_rust,
        arms,
    })
}

pub(super) fn impls_for_type(ty: &TypeDecl, ctx: LowerCtx) -> Vec<RustItem> {
    let mut out = Vec::new();
    let mut emitted = BTreeSet::new();
    for target in ctx
        .support_local_type_program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .filter(|ty| ty.kind == TypeKind::Interface && ty.type_params.is_empty())
    {
        let shape = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            JavaType::Named {
                name: target.name.clone(),
                args: vec![],
            },
        );
        let Some(selected) = select(ty, &shape, ctx) else {
            continue;
        };
        if !emitted.insert(selected.target_rust.clone()) {
            continue;
        }
        let arms = selected
            .arms
            .iter()
            .map(|(variant, value)| format!("{}::{variant}(value) => {value},", selected.carrier))
            .collect::<String>();
        out.push(RustItem::Raw(format!(
            "impl From<{}> for {} {{ fn from(value: {}) -> Self {{ match &value {{ {arms} }} }} }}",
            selected.carrier, selected.target_rust, selected.carrier
        )));
    }
    out
}

pub(super) fn lower_cast(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Cast {
        ty, expr: source, ..
    } = expr
    else {
        return None;
    };
    if java_type_is_in_scope_type_parameter(ty, ctx) {
        return None;
    }
    let actual = physical_call_value_shape(source, env, ctx);
    let JavaType::Named { name, args } = crate::types::without_nullable(actual.nominal_java_type())
    else {
        return None;
    };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(actual.nominal_java_type(), ctx) {
        return None;
    }
    let parent = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    let target =
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty.clone());
    let selected = select(parent, &target, ctx)?;
    let mut actual_owned = actual.clone();
    actual_owned.ownership = OwnershipShape::Owned;
    let rendered = rust_type_for_slot_with_facts_and_representations(
        &actual_owned,
        ctx.facts,
        ctx.representations,
    );
    let expected = RustType::Named(selected.carrier.clone());
    let expected = if actual.optional_element_type().is_some() {
        RustType::Option(Box::new(expected))
    } else {
        expected
    };
    // Nominal Base alone is not physical ParentCarrier authority.
    if rendered != expected {
        return None;
    }
    let mut required = selected.actual.clone();
    let mut produced = selected.target.clone();
    let nullable = actual.optional_element_type().is_some();
    if nullable {
        required.java_ty = crate::types::optional_java_type(required.java_ty);
        produced.java_ty = crate::types::optional_java_type(produced.java_ty);
    }
    // Lower the operand, never the cast, so this hook cannot call itself on
    // the same expression. Existing slot transport supplies the owned carrier.
    let value = lower_expr_for_slot_with_refinements(
        source,
        env,
        Slot::Argument(required),
        ctx,
        refinements,
    );
    let value = apply_result_propagation_policy_from_ctx(value, source, env, ctx);
    // Conversion consumes the carrier, but Java casts retain source aliases.
    // Reuse the ordinary hierarchy-cast recovery rule after proving this
    // carrier consists of the same existing owning concrete headers.
    let value = if source_argument_needs_clone_before_subtype_conversion(source, &value, env, ctx) {
        apply_clone_projection(value)
    } else { value };
    let convert = |value| {
        function_call_projection(
            RustExpr::Raw(format!(
                "std::convert::Into::<{}>::into",
                selected.target_rust
            )),
            vec![value],
        )
    };
    let converted = if nullable {
        receiver_method_call_projection_exact(
            value,
            "map",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![crate::rust_ir::RustClosureParam {
                    pattern: "__java_parent_value".into(),
                    ty: None,
                }],
                return_type: None,
                body: crate::rust_ir::RustClosureBody::Expr(Box::new(convert(RustExpr::Var(
                    "__java_parent_value".into(),
                )))),
            }],
        )
    } else {
        convert(value)
    };
    Some(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(produced),
        converted,
    ))
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
interface API { int read(); }
abstract class Base implements API { int value; public int read(){return value;} }
class Child extends Base { Child(){} void set(int n){value=n;} }
class OtherChild extends Base { OtherChild(){} public int read(){return value+1;} }
interface Factory { Base make(); }
interface Narrow extends Factory { Child make(); }
class Use {
 static Object erase(Child c){return c;}
 static API implicit(Base b){return b;}
 static API explicit(Base b){return (API)b;}
 static int reuse(Base b){API alias=(API)b;return alias.read()+b.read();}
 static API absent(){Base b=null;return (API)b;}
 static Base readBase(boolean fail, boolean missing) throws Exception {
  if(fail) throw new Exception("checked");
  return missing ? null : new Child();
 }
 static API checkedCast(boolean fail, boolean missing) throws Exception {return (API)readBase(fail,missing);}
 static int run(){Child c=new Child();Base b=c;c.set(4);return ((API)b).read();}
}
"#;
    fn context(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("Use.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "Use", name)
    }
    #[test]
    fn original_parent_interface_cast_preserves_reused_source_carrier() {
        let (ctx, _, method) = context("reuse");
        let owner = find_context_type_decl_by_erased_name(ctx, "Use").unwrap();
        let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(
            lower_method(ctx.program, owner, method, ctx))] });
        assert!(text.contains("Into::<") && text.contains("Clone::clone(&b)"), "{text}");
        assert!(text.contains("b.read("), "the original parent alias remains used: {text}");
    }

    #[test]
    fn original_abstract_parent_type_emission_retains_owning_interface_conversion() {
        let (ctx, _, _) = context("run");
        let parent = find_context_type_decl_by_erased_name(ctx, "Base").unwrap();
        assert!(parent.modifiers.contains(&Modifier::Abstract));
        let mut file = RustFile::default();
        let mut diagnostics = DiagnosticBag::default();
        let mut equals = Vec::new();
        lower_type(ctx.program, parent, &mut file, &mut diagnostics, ctx,
            &HashSet::new(), &mut equals);
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        let text = emit::emit_file(&file);
        assert!(text.contains("impl From<BaseValue> for"), "{text}");
        assert!(text.contains("match &value") && text.contains("::Child(value)")
            && text.contains("::OtherChild(value)"), "{text}");
        assert!(!text.contains("impl API for Base {"), "raw abstract payload is not a reference: {text}");
    }

    #[test]
    fn original_parent_carrier_interface_conversion_reuses_every_owning_leaf_adapter() {
        let (ctx, _, _) = context("run");
        let parent = find_context_type_decl_by_erased_name(ctx, "Base").unwrap();
        let items = impls_for_type(parent, ctx);
        let text = emit::emit_file(&RustFile { items });
        assert!(text.contains("impl From<"), "{text}");
        assert!(
            text.contains("match &value")
                && text.contains("::Child(value)")
                && text.contains("::OtherChild(value)"),
            "{text}"
        );
        assert!(text.contains("Clone::clone(value)"), "{text}");
        assert!(
            !text.contains("_ =>") && !text.contains("borrow()"),
            "{text}"
        );
        let (ctx, env, method) = context("explicit");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("actual cast")
        };
        let value = lower_cast(expr, &env, ctx, &ExprRefinements::default())
            .expect("positive complete carrier cast");
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("Into::<") && !text.contains("unsupported Java cast"),
            "{text}"
        );
    }
    #[test]
    fn original_parent_interface_cast_preserves_nullable_fallible_source_completion_once() {
        let (ctx, env, method) = context("checked_cast");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("actual getter cast")
        };
        let value = lower_cast(expr, &env, ctx, &ExprRefinements::default())
            .expect("actual nullable checked getter carrier");
        let text = emit::emit_expr(&value);
        assert_eq!(
            text.matches("::read_base(").count(),
            1,
            "getter evaluated once: {text}"
        );
        assert!(
            text.contains('?'),
            "actual checked result must complete: {text}"
        );
        assert!(!text.contains("??"), "no double completion: {text}");
        assert!(
            text.contains(".map(|__java_parent_value|"),
            "actual nullable carrier must remain optional: {text}"
        );
        assert!(
            !text.contains("NullPointerException") && !text.contains("expect("),
            "a null cast is null, not dereference: {text}"
        );
        assert!(!text.contains("compile_error!"), "{text}");
        let (ctx, _, method) = context("absent");
        let owner = find_context_type_decl_by_erased_name(ctx, "Use").unwrap();
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(
            text.contains(".map(|__java_parent_value|"),
            "naturally solved null local cast: {text}"
        );
        assert!(
            !text.contains("NullPointerException") && !text.contains("compile_error!"),
            "{text}"
        );
    }
    #[test]
    fn original_parent_carrier_interface_conversion_refuses_stale_catalogue_and_missing_variant() {
        let (ctx, _, _) = context("run");
        let parent = find_context_type_decl_by_erased_name(ctx, "Base").unwrap();
        assert!(!impls_for_type(parent, ctx).is_empty());
        let mut facts = ctx.facts.clone();
        facts.invalidate_source_interface_projection_catalog();
        assert!(
            impls_for_type(
                parent,
                LowerCtx {
                    facts: &facts,
                    ..ctx
                }
            )
            .is_empty()
        );
        let mut program = ctx.support_local_type_program.clone();
        program.types.retain(|ty| ty.name != "Child");
        assert!(
            impls_for_type(
                parent,
                LowerCtx {
                    support_local_type_program: &program,
                    ..ctx
                }
            )
            .is_empty()
        );
    }
}
