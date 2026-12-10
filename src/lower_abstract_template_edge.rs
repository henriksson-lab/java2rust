//! Post-emission evidence for a flattened, instantiated abstract source base.
use super::*;
use crate::original_java_authority::{ConstructorEdgeKind, OriginalHierarchySelectedOwner};

#[derive(Clone, Debug)]
pub(crate) struct Receipt {
    child: crate::java_ir::SourceTypeNames,
    parent_names: Vec<String>,
    written: String,
}

impl Receipt {
    pub(crate) fn matches(&self, child: &TypeDecl) -> bool {
        child.source_names.as_ref() == Some(&self.child) && child.extends.as_ref() == Some(&self.written)
    }

    pub(crate) fn parent_names(&self) -> impl Iterator<Item = &str> {
        self.parent_names.iter().map(String::as_str)
    }
}

pub(super) fn prove(
    child: &TypeDecl,
    layout: Option<&crate::rust_ir::RustStruct>,
    functions: &[RustFunction],
    callables: Option<&crate::source_emission::SourceCallableEmissionInventory>,
    ctx: LowerCtx<'_>,
) -> Option<Receipt> {
    let (layout, callables) = (layout?, callables?);
    if child.kind != TypeKind::Class || child.modifiers.contains(&Modifier::Abstract)
        || !child.type_params.is_empty()
    { return None; }
    let names = child.source_names.as_ref()?;
    let written = child.extends.as_ref()?;
    let prepared = ctx.prepared_original_types?;
    let OriginalHierarchySelectedOwner::Source { canonical, binary, declaration } =
        prepared.original_selected_string_superclass_owner(names, 1 + child.implements.len())?
    else { return None; };
    let parent = find_context_type_decl_by_erased_name(ctx, canonical)?;
    if !ctx.representations.abstract_owner_is_construction_only(&parent.name)
        || parent.type_params.len() != 1
        || parent.source_names.as_ref()?.original_declaration.as_ref() != Some(declaration)
    { return None; }

    let item_type = RustType::Option(Box::new(RustType::Named("JavaString".into())));
    let binder = &parent.type_params[0];
    let mut defaults = Vec::new();
    let mut selected_methods = Vec::new();
    let mut abstract_count = 0;
    for member in &parent.members {
        match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                let (ty, value) = match &field.ty {
                    JavaType::Named { name, args } if name == binder && args.is_empty()
                        && field.initializer.as_ref().is_none_or(|expr| matches!(expr, Expr::Literal(Literal::Null))) =>
                        (item_type.clone(), "None"),
                    JavaType::Primitive(PrimitiveType::Boolean)
                        if field.initializer.as_ref().is_none_or(|expr| matches!(expr, Expr::Literal(Literal::Bool(false)))) =>
                        (RustType::Bool, "false"),
                    _ => return None,
                };
                let name = crate::parser::to_snake_case(&field.name);
                let mut fields = layout.fields.iter().filter(|field| field.name == name);
                if fields.next()?.ty != ty || fields.next().is_some() { return None; }
                defaults.push((name, value));
            }
            Member::Method(method) if !method.modifiers.contains(&Modifier::Static) => {
                if !method.params.is_empty() || !method.type_params.is_empty() { return None; }
                let (owner, selected) = select_child_slot(child, parent, method)?;
                if method.body.is_none() { abstract_count += 1; }
                let expected = match &method.return_type {
                    JavaType::Void => RustType::Unit,
                    JavaType::Primitive(PrimitiveType::Boolean) => RustType::Bool,
                    JavaType::Named { name, args } if name == binder && args.is_empty() => item_type.clone(),
                    _ => return None,
                };
                let key = crate::java_signature::JavaCallableKey::source_method_for_type(owner, selected);
                let emitted = callables.exact_companion(&key, &[])?;
                if checked_result(emitted.return_type.as_ref()) != &expected { return None; }
                if !functions.iter().any(|function| function.name == emitted.rust_name && !function.body.is_empty()) {
                    return None;
                }
                selected_methods.push((owner, selected));
            }
            Member::Constructor(_) => return None,
            _ => {}
        }
    }
    if defaults.is_empty() || abstract_count == 0 { return None; }

    let constructors = child.members.iter().filter_map(|member| match member {
        Member::Constructor(constructor) => Some((member, constructor)),
        _ => None,
    }).collect::<Vec<_>>();
    let [(member, constructor)] = constructors.as_slice() else { return None; };
    let crate::original_java_authority::OriginalExecutableContext::NamedCallable(caller) =
        crate::original_string_type_binding::named_executable_context(member)?
    else { return None; };
    if ![ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten().is_some_and(|scope| {
            let child_super = scope.chain_selection(&caller, constructor, ConstructorEdgeKind::ImplicitSuper)
                .ok().flatten().is_some_and(|selected| {
                    let original = selected.original_selection();
                    original.target_source_owner() == Some(declaration)
                        && original.target_binary_owner() == binary
                        && original.declared_erasure_descriptor() == "()V"
                });
            let base_super = scope.default_super_selection_for_type(parent).ok().flatten().is_some_and(|selected|
                selected.target_binary_owner() == "java.lang.Object" && selected.target_module() == "java.base"
                    && selected.declared_erasure_descriptor() == "()V");
            child_super && base_super
        })
    }) { return None; }

    let constructor_name = constructor.rust_name.as_deref().unwrap_or("new");
    let mut constructors = functions.iter().filter(|function| function.name == constructor_name);
    let constructor = constructors.next()?;
    if constructors.next().is_some() { return None; }
    let [RustStmt::Return(Some(value))] = constructor.body.as_slice() else { return None; };
    let RustExpr::StructLit { name, fields } = value.unshaped() else { return None; };
    if name != &layout.name || !defaults.iter().all(|(name, expected)| {
        let mut values = fields.iter().filter(|(field, _)| field == name);
        values.next().is_some_and(|(_, value)| emit::emit_expr(value) == *expected) && values.next().is_none()
    }) { return None; }

    let mut helpers_emitted = true;
    for (owner, selected) in selected_methods {
        crate::semantic_analysis::walk_block_exprs(selected.body.as_ref()?, &mut |expression| {
            let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expression else { return; };
            if !matches!(receiver.as_ref(), Expr::Super) { return; }
            helpers_emitted &= lexical_source_super_implementation(owner, name, resolved.as_ref(), args.len(), ctx)
                .is_some_and(|(declaring, method)| {
                    let name = emitted_super_body_helper_name_for_rust_name(
                        declaring, &crate::java_signature::source_method_rust_name(method));
                    let companion = crate::java_naming::outer_handle_companion_name(&name);
                    functions.iter().any(|function| function.name == companion
                        && function.receiver.is_none() && !function.body.is_empty())
                });
        });
    }
    if !helpers_emitted { return None; }

    let JavaType::Named { name: written_parent, .. } = crate::parser::parse_hierarchy_type(written)
    else { return None; };
    Some(Receipt {
        child: names.clone(),
        parent_names: vec![canonical.clone(), binary.clone(), parent.name.clone(), written_parent, written.clone()],
        written: written.clone(),
    })
}

fn select_child_slot<'a>(
    child: &'a TypeDecl, parent: &'a TypeDecl, method: &'a MethodDecl,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    let mut overrides = child.members.iter().filter_map(|member| match member {
        Member::Method(child_method) if child_method.name == method.name && child_method.params.is_empty()
            && !child_method.modifiers.contains(&Modifier::Static) => Some(child_method),
        _ => None,
    });
    let selected = overrides.next().map_or((parent, method), |overridden| (child, overridden));
    (overrides.next().is_none() && selected.1.body.is_some()).then_some(selected)
}

fn checked_result(ty: Option<&RustType>) -> &RustType {
    match ty {
        Some(RustType::Generic { base, args }) if base == "Result"
            && matches!(args.as_slice(), [_, RustType::Named(error)] if error == "JavaException") => &args[0],
        Some(ty) => ty,
        None => &RustType::Unit,
    }
}
