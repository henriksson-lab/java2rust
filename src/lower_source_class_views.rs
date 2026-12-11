//! Completion and consumption of one owning SOURCE class existential frame.
use super::*;
use std::collections::BTreeMap;
use crate::source_class_views::{ClassViewLayout, mentions};

struct Operation<'a>{method:&'a MethodDecl,name:String,result:Option<RustType>}
struct Completed<'a> {
    layout: &'a ClassViewLayout,
    owner: &'a TypeDecl,
    header: RustType,
    placement: crate::storage_strategy::StoragePlacement,
    operations: Vec<Operation<'a>>,
}
fn wildcard_type(owner:&TypeDecl)->JavaType{JavaType::Named{name:owner.name.clone(),args:owner.type_params.iter().map(|_|JavaType::Wildcard(None)).collect()}}
fn complete<'a>(java:&JavaType,ctx:LowerCtx<'a>)->Result<Completed<'a>,String>{
    let layout=ctx.representations.source_class_view_layout(java).ok_or("no SOURCE class view layout")?;
    let owner=crate::source_class_views::declaration(ctx.support_local_type_program,&layout.owner).ok_or("SOURCE class view owner is absent")?;
    if !layout.matches(owner)
        || ctx.representations.current_source_owner_in_program(
            &layout.owner, ctx.facts, ctx.support_local_type_program,
        ) != Some(owner.name.as_str())
        ||!ctx.source_emission.contains_declaration(owner){return Err("stale or omitted SOURCE class view declaration/body".into());}
    let placement=source_shared_storage_placement(&owner.name,ctx);
    if !placement.is_implemented()||!placement.shared()||placement.sync(){return Err("SOURCE class view requires an admitted LOCAL owning header".into());}
    let header=RustType::Raw(placement.wrap(rust_use_name_for_source_type(owner)));
    let mut operations=vec![];
    for member in &owner.members{
        let Member::Method(method)=member else{continue};
        if method.modifiers.contains(&Modifier::Static)||method.modifiers.contains(&Modifier::Private){continue;}
        // Bounded operations are independent of hidden binders. Fields and
        // dependent callable inputs/outputs stay inside the original Cell<A>.
        if method.body.is_none()||!method.params.is_empty()||!method.type_params.is_empty()
            ||mentions(&method.return_type,&owner.type_params){continue;}
        let signature=ctx.signatures.method_signature(owner,method).ok_or("SOURCE class view has no solved operation signature")?;
        if !signature.params().is_empty()||signature.return_shape().is_some_and(|s|mentions(&s.java_ty,&owner.type_params)){continue;}
        let mut result=signature.return_shape().map(|s|rust_type_for_slot_with_facts_and_representations(s,ctx.facts,ctx.representations));
        if ctx.exceptions.method_plan(owner,method).wrap_returns_in_result(){result=Some(exception_result_type(result.unwrap_or(RustType::Unit)));}
        operations.push(Operation{method,name:crate::java_signature::source_method_rust_name(method),result});
    }
    if operations.is_empty(){return Err("SOURCE class view has no completed independent operation".into());}
    Ok(Completed{layout,owner,header,placement,operations})
}

pub(super) fn local_storage_shape(
    shape: &RustSlotShape,
    declared: &JavaType,
    ctx: LowerCtx<'_>,
) -> Option<RustSlotShape> {
    ctx.representations.source_class_view_layout_with_facts(declared, ctx.facts)?;
    let plan = complete(declared, ctx).ok()?;
    let mut local = shape.clone();
    local.java_ty = if shape.optional_element_type().is_some() {
        crate::types::nullable_java_type(declared.clone())
    } else {
        declared.clone()
    };
    crate::shape_projection::apply_required_dispatch(&mut local, DispatchShape::SourceClassView {
        owner: plan.layout.owner.clone(),
        view_name: plan.layout.view_name.clone(),
    });
    Some(local)
}

fn captured_field<'a>(
    expr: &Expr,
    owner: &'a TypeDecl,
    caller: &TypeDecl,
    method: &MethodDecl,
    ctx: LowerCtx<'_>,
) -> Option<&'a FieldDecl> {
    use crate::original_java_authority::{
        FieldReceiverRole, OriginalExecutableContext, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin,
    };
    let Expr::FieldAccess(_, _, _) = expr else { return None };
    let names = owner.source_names.as_ref()?;
    let caller_names = caller.source_names.as_ref()?;
    let lexical = method.original_type_context.as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    let emitting = OriginalExecutableContext::NamedCallable(lexical.clone());
    let prepared = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else { continue };
        let Some(selected) = scope.field_selection_in_context(caller, &emitting, expr).ok().flatten() else { continue };
        let original = selected.original_selection();
        let private = caller_names == names && original.modifiers().iter().any(|flag| flag == "PRIVATE");
        let public_final = ["PUBLIC", "FINAL"].iter().all(|wanted|
            original.modifiers().iter().any(|flag| flag == wanted));
        if original.target_origin() != "SOURCE_DECLARED"
            || original.caller_binary_owner() != caller_names.binary
            || original.target_source_owner() != names.original_declaration.as_ref()
            || original.is_static() || original.is_volatile()
            || !(private || public_final)
            || original.receiver_role() != FieldReceiverRole::Value
            || original.declared_erasure_descriptor() != "Ljava/lang/Object;"
            || original.use_erasure_descriptor() != "Ljava/lang/Object;"
            || original.can_view_as_declared_storage()
        {
            return None;
        }
        let OriginalJavaTypeSelection::TypeVariable { identity: capture } = original.use_type() else {
            return None;
        };
        let OriginalJavaTypeSelection::TypeVariable { identity: binder } = original.declared_type() else {
            return None;
        };
        let Some(OriginalJavaTypeSelection::Declared {
            binary_name, origin: OriginalSelectedTypeOrigin::Source, arguments, ..
        }) = original.receiver_type() else { return None };
        if binary_name != &names.binary || arguments.len() != owner.type_params.len()
            || !arguments.iter().all(|arg|
                matches!(arg, OriginalJavaTypeSelection::Wildcard { upper: None, lower: None }))
            || capture != "#OTHER::<captured wildcard>"
        {
            return None;
        }
        return owner.members.iter().find_map(|member| {
            let Member::Field(field) = member else { return None };
            let JavaType::Named { name, args } = &field.ty else { return None };
            let stored = ctx.signatures.field_shape_for_declared_field(owner, field)?;
            let slot = stored.optional_element_type()?;
            let access = private && field.modifiers.contains(&Modifier::Private)
                || public_final && field.modifiers.contains(&Modifier::Public)
                    && field.modifiers.contains(&Modifier::Final);
            (access && args.is_empty() && owner.type_params.contains(name)
                && binder == &format!("{}:{name}", names.binary)
                && stored.ownership == OwnershipShape::Owned && slot == field.ty
                && original.target_source_declaration()
                    == field.original_type_use.as_ref().map(|use_id| use_id.declaration()))
                .then_some(field)
        });
    }
    None
}

fn captured_field_accessor(field: &FieldDecl, owner: &TypeDecl) -> String {
    let field_ordinal = owner.members.iter()
        .position(|member| matches!(member, Member::Field(other) if std::ptr::eq(field, other)))
        .expect("authenticated SOURCE field belongs to its owner");
    let mut name = format!("__java_capture_read_field_{field_ordinal}");
    while owner.members.iter().any(|member| matches!(member,
        Member::Method(method) if crate::java_signature::source_method_rust_name(method) == name
    )) {
        name.push('_');
    }
    name
}

fn captured_field_demands<'a>(owner: &'a TypeDecl, ctx: LowerCtx<'_>) -> BTreeMap<String, &'a FieldDecl> {
    let mut demanded = BTreeMap::new();
    for declaration in crate::original_java_authority::source_declaration_sites(ctx.support_local_type_program) {
        let caller = declaration.owner();
        for member in &caller.members {
            let Member::Method(method) = member else { continue; };
            let Some(body) = &method.body else { continue; };
            crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                if let Some(field) = captured_field(expr, owner, caller, method, ctx) {
                    demanded.insert(captured_field_accessor(field, owner), field);
                }
            });
        }
    }
    demanded
}

pub(super) fn physical_field_name(
    owner: &TypeDecl,
    field: &FieldDecl,
    emitted: &TypeDecl,
    ctx: LowerCtx<'_>,
) -> Option<String> {
    if emitted.source_names == owner.source_names && emitted.name == owner.name {
        return Some(source_instance_field_rust_name_for_type(owner, &field.name));
    }
    let program = ctx.support_local_type_program;
    let declaration = field.original_type_use.as_ref()?.declaration();
    let inherited = crate::inherited_members::inherited_instance_field_refs_for_type(emitted, program)
        .into_iter().find(|candidate| candidate.field().original_type_use.as_ref()
            .is_some_and(|origin| origin.declaration() == declaration))?;
    Some(crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
        emitted, &inherited, &[program],
    ))
}

pub(super) fn capture_field_read(
    placement: crate::storage_strategy::StoragePlacement,
    handle: &str,
    rust_field: &str,
) -> String {
    let read = format!("{rust_field}.as_ref().map(|value| java_retain_source_capture_field(value))");
    if placement.interior_mutable() {
        // The returned header owns the retained reference. The payload loan
        // must end before a consumer can enter user code through that header.
        format!("{{ let guard = {handle}.borrow(); guard.{read} }}")
    } else {
        format!("{handle}.{read}")
    }
}

pub(super) fn lower_captured_field(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(value) = raw_source_fields::lower_field(expr, env, ctx, refinements) {
        return Some(value);
    }
    let Expr::FieldAccess(receiver, _, _) = expr else { return None };
    let shape = infer_expr_shape_with_context(receiver, env, ctx.expr_shape_context());
    let DispatchShape::SourceClassView { .. } = shape.dispatch else { return None };
    let plan = complete(&shape.java_ty, ctx).ok()?;
    let method = ctx.current_inherited_method_decl.or(ctx.current_method_decl)?;
    let caller = lexical_capture_owner(ctx)?;
    let field = captured_field(expr, plan.owner, caller, method, ctx)?;
    let accessor = captured_field_accessor(field, plan.owner);
    let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let value = if shape.optional_element_type().is_some() {
        make_java_null_expect_catchable_in_propagating_ctx(
            unwrap_java_null_receiver_projection(receiver_method_call_projection_exact(value, "as_ref", vec![])),
            ctx,
        )
    } else {
        value
    };
    let value = receiver_method_call_projection_exact(value, &accessor, vec![]);
    Some(captured_reference_value(value))
}

fn captured_reference_value(value: RustExpr) -> (RustExpr, RustSlotShape) {
    let mut produced = RustSlotShape::for_storage(crate::types::nullable_java_type(
        crate::parser::parse_type("java.lang.Object"),
    ));
    produced.dispatch = DispatchShape::ErasedObject;
    produced.ownership = OwnershipShape::Owned;
    produced.erased_reference_storage.require_canonical_at(&[]);
    (RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), value), produced)
}

pub(super) fn snapshot_lexical_capture_field(
    expr: &Expr,
    captured_peer: &Expr,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustSlotShape)> {
    let owner = lexical_capture_owner(ctx)?;
    let method = ctx.current_inherited_method_decl.or(ctx.current_method_decl)?;
    let field = captured_field(captured_peer, owner, owner, method, ctx)?;
    snapshot_lexical_generic_field(expr, owner, Some(field), ctx)
}

pub(super) fn snapshot_current_generic_field(
    expr: &Expr,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustSlotShape)> {
    let owner = lexical_capture_owner(ctx)?;
    snapshot_lexical_generic_field(expr, owner, None, ctx)
}

fn lexical_capture_owner(ctx: LowerCtx<'_>) -> Option<&TypeDecl> {
    ctx.inherited_method_declaring_type.or_else(|| find_context_type_decl_by_erased_name(ctx, ctx.current_type?))
}

fn snapshot_lexical_generic_field(
    expr: &Expr,
    owner: &TypeDecl,
    expected_field: Option<&FieldDecl>,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustSlotShape)> {
    use crate::original_java_authority::{FieldReceiverRole, OriginalExecutableContext, OriginalJavaTypeSelection};

    let receiver_role = match expr {
        Expr::Var(_, _) => FieldReceiverRole::Implicit,
        Expr::FieldAccess(receiver, _, _) if is_this_receiver_expr(receiver) => FieldReceiverRole::Value,
        _ => return None,
    };
    let names = owner.source_names.as_ref()?;
    let method = ctx.current_inherited_method_decl.or(ctx.current_method_decl)?;
    let lexical = method.original_type_context.as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    let emitting = OriginalExecutableContext::NamedCallable(lexical.clone());
    let prepared = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else { continue };
        let Some(selected) = scope.field_selection_in_context(owner, &emitting, expr).ok().flatten() else { continue };
        let original = selected.original_selection();
        if original.target_origin() != "SOURCE_DECLARED"
            || original.caller_binary_owner() != names.binary
            || original.target_source_owner() != names.original_declaration.as_ref()
            || original.is_static() || original.is_volatile()
            || original.receiver_role() != receiver_role
            || original.declared_type() != original.use_type()
            || !matches!(original.declared_erasure_descriptor(), "Ljava/lang/Object;"
                | crate::native_generic_field_object::COMPARABLE_ERASURE)
            || original.use_erasure_descriptor() != original.declared_erasure_descriptor()
            || (original.declared_erasure_descriptor() == crate::native_generic_field_object::COMPARABLE_ERASURE
                && !["PRIVATE", "FINAL"].iter().all(|wanted| original.modifiers().iter().any(|flag| flag == wanted)))
            || !original.can_view_as_declared_storage()
        {
            return None;
        }
        let declaration = original.target_source_declaration()?;
        let field = owner.members.iter().find_map(|member| {
            let Member::Field(field) = member else { return None };
            (field.original_type_use.as_ref()?.declaration() == declaration).then_some(field)
        })?;
        if original.declared_erasure_descriptor() == crate::native_generic_field_object::COMPARABLE_ERASURE
            && (!field.modifiers.contains(&Modifier::Private) || !field.modifiers.contains(&Modifier::Final)) {
            return None;
        }
        if expected_field.is_some_and(|expected| !std::ptr::eq(expected, field)) {
            return None;
        }
        let JavaType::Named { name: binder, args } = &field.ty else { return None };
        let stored = ctx.signatures.field_shape_for_declared_field(owner, field)?;
        if !args.is_empty() || !owner.type_params.contains(binder)
            || !matches!(original.declared_type(), OriginalJavaTypeSelection::TypeVariable { identity }
                if identity == &format!("{}:{binder}", names.binary))
            || stored.ownership != OwnershipShape::Owned
            || stored.optional_element_type().as_ref() != Some(&field.ty)
        {
            return None;
        }
        let emitted = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
        let rust_field = physical_field_name(owner, field, emitted, ctx)?;
        let value = if let Some(handle) = ctx.current_self_handle {
            let placement = source_shared_storage_placement(&emitted.name, ctx);
            if !placement.is_implemented() || !placement.shared() || placement.sync() {
                return None;
            }
            capture_field_read(placement, handle, &rust_field)
        } else {
            format!("self.{rust_field}.as_ref().map(|value| java_retain_source_capture_field(value))")
        };
        let value = RustExpr::Raw(value);
        return Some(captured_reference_value(value));
    }
    None
}

fn erased_factory_name(layout: &ClassViewLayout, owner: &TypeDecl) -> String {
    let mut name = format!("{}_erased", layout.factory_name);
    while owner.members.iter().any(|member| matches!(member,
        Member::Method(method) if crate::java_signature::source_method_rust_name(method) == name
    )) {
        name.push('_');
    }
    name
}

fn capture_carrier_variant<'a>(variant: &str, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    // Support and summary copies share a canonical declaration. Resolve that
    // declaration before applying the batch's exact emitted ownership guard.
    let owner = find_preferred_emitted_context_type_by_key(ctx, variant)?;
    ctx.source_emission.contains_exact_named_declaration(owner).then_some(owner)
}

fn capture_carrier<'a>(
    owner: &TypeDecl,
    ctx: LowerCtx<'a>,
) -> Option<(&'a str, &'a [String])> {
    use crate::representation::ObjectRepresentation;
    let entry = ctx.representations.type_representation(&owner.name)?;
    let ObjectRepresentation::SourceHierarchyCarrier { carrier_name, variants } =
        entry.representation() else { return None; };
    if variants.is_empty() || ctx.representations.anonymous_class_base_requires_virtual_carrier(&owner.name) {
        return None;
    }
    variants.iter().all(|variant| {
        let Some(owner) = capture_carrier_variant(variant, ctx) else {
            return false;
        };
        let placement = source_shared_storage_placement(&owner.name, ctx);
        placement.shared() && placement.is_implemented() && !placement.sync()
    }).then_some((carrier_name, variants))
}

fn attach_parameterized_comparison(
    variant: &str,
    parent: &TypeDecl,
    view: &str,
    owner_arguments: &str,
    ctx: LowerCtx<'_>,
) -> Option<String> {
    let owner = find_preferred_emitted_context_type_by_key(ctx, variant)?;
    let parent_names = parent.source_names.as_ref()?;
    let owner_names = owner.source_names.as_ref()?;
    if owner.type_params.len() != parent.type_params.len()
        || !ctx.source_emission.contains_declaration(owner)
        || source_shared_storage_placement(&owner.name, ctx).sync()
    {
        return None;
    }
    let bridge = owner.members.iter().find_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        ctx.facts
            .native_generic_field_comparable
            .source_bridge(owner, method, ctx.facts)
    })?;
    if &bridge.parent != parent_names {
        return None;
    }
    let mut arms = Vec::new();
    for (index, declaration) in bridge.fields.iter().enumerate() {
        let field = parent.members.iter().find_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            (field.original_type_use.as_ref()?.declaration() == declaration).then_some(field)
        })?;
        let getter = captured_field_accessor(field, parent);
        arms.push(format!("{index} => Ok(right.{getter}()),"));
    }
    let binary = &owner_names.binary;
    let entry = super::source_comparable::PARAMETERIZED_COMPARISON;
    Some(format!(
        r#"
{{
    let captured = std::clone::Clone::clone(&value);
    JavaErasedValue::from_unprojected_source_reference(value)
       .with_java_canonical_comparable_projection(move || {{
           let left = std::clone::Clone::clone(&captured);
           Box::new(JavaCanonicalComparableOperation::from_fn(move |candidate: Option<&JavaErasedValue>| {{
               let right = if let Some(candidate) = candidate {{
                   let original_class = java_erased_any_class_known(candidate)
                       .expect("erased Comparable argument needs its original runtime class");
                   let accepted = JavaClass::<()>::literal({binary:?}).is_assignable_from(&original_class)
                       .expect("erased Comparable argument needs its original class relation");
                   if !accepted {{
                       return Err(JavaException::new("ClassCastException", format!("{{}} cannot be cast to {{}}", original_class.get_name(), {binary:?})));
                   }}
                   Some(java_source_interface_projection::<{view}, _>(candidate)
                       .expect("compiled Comparable argument is missing its original field view"))
               }} else {{ None }};
               let mut read = |index| {{
                   let right = right.as_ref().ok_or_else(|| JavaException::new("NullPointerException", "Comparable argument is null"))?;
                   match index {{ {} _ => unreachable!("checked comparison field index") }}
               }};
               {variant}::<{owner_arguments}>::{entry}(std::clone::Clone::clone(&left), &mut read)
           }})) as Box<dyn JavaCanonicalComparable>
       }})
}}
"#,
        arms.join("\n")
    ))
}

fn carrier_erased_factory_name(layout: &ClassViewLayout, owner: &TypeDecl) -> String {
    format!("{}_carrier", erased_factory_name(layout, owner))
}

pub(super) fn append(owner:&TypeDecl,ctx:LowerCtx<'_>,inventory:&crate::source_emission::SourceCallableEmissionInventory,file:&mut RustFile)->Result<(),String>{
    if ctx.representations.source_class_view_layout(&wildcard_type(owner)).is_none(){return Ok(());}
    let plan=complete(&wildcard_type(owner),ctx)?;
    let mut signatures=vec![];let mut methods=vec![];let mut forwarders=vec![];
    let mut clone_bounds = BTreeSet::new();
    let mut carrier_bounds = BTreeSet::new();
    let mut carrier_methods = Vec::new();
    let captured_fields = captured_field_demands(owner, ctx);
    let publishes_erased_capture = !captured_fields.is_empty();
    let carrier = publishes_erased_capture.then(|| capture_carrier(owner, ctx)).flatten();
    for (accessor, field) in captured_fields {
        let ty = "Option<JavaErasedValue>";
        let rust_field = source_instance_field_rust_name_for_type(owner, &field.name);
        signatures.push(format!("fn {accessor}(&self) -> {ty};"));
        let value = capture_field_read(plan.placement, "self.original", &rust_field);
        methods.push(format!("fn {accessor}(&self) -> {ty} {{ {value} }}"));
        if let Some((carrier_name, variants)) = carrier {
            if field.modifiers.contains(&Modifier::Public) && field.modifiers.contains(&Modifier::Final) {
                let mut arms = Vec::new();
                for variant in variants {
                    let emitted = capture_carrier_variant(variant, ctx)
                        .ok_or("SOURCE class capture carrier lacks its selected variant")?;
                    let field_name = physical_field_name(owner, field, emitted, ctx)
                        .ok_or("SOURCE class capture carrier lacks inherited storage for the selected field")?;
                    let value = capture_field_read(source_shared_storage_placement(&emitted.name, ctx), "value", &field_name);
                    arms.push(format!("{carrier_name}::{variant}(value, ..) => {value},"));
                }
                let marker = crate::representation_lowering::source_hierarchy_type_marker_name(variants);
                arms.push(format!("{carrier_name}::{marker}(never, _) => match *never {{}}"));
                let arms = arms.join("\n");
                carrier_methods.push(format!("fn {accessor}(&self) -> {ty} {{ match &self.original {{ {arms} }} }}"));
            } else {
            let getter = crate::representation_lowering::source_hierarchy_carrier_field_access_name(
                owner,
                crate::representation_lowering::SourceCarrierFieldName::Java(&field.name),
                ctx.support_local_type_program,
            ).ok_or("SOURCE class capture carrier lacks its selected field")?;
            carrier_methods.push(format!(
                "fn {accessor}(&self) -> {ty} {{ self.original.{getter}().as_ref().map(|value| java_retain_source_capture_field(value)) }}"
            ));
            }
        }
        forwarders.push(format!("pub(crate) fn {accessor}(&self) -> {ty} {{ self.operations.{accessor}() }}"));
    }
    for operation in &plan.operations{
        let key=crate::java_signature::JavaCallableKey::source_method_for_type(owner,operation.method);
        let actual=inventory.exact_companion(&key,&[]).ok_or_else(||format!("SOURCE class view lacks actual owning companion {}",operation.name))?;
        if actual.return_type!=operation.result {return Err(format!("SOURCE class view operation physical/effect ABI differs: {}",operation.name));}
        for bound in &actual.where_bounds {
            let Some(param) = owner.type_params.iter().find(|param|
                bound == &format!("{param}: Clone") || bound == &format!("{param}: std::clone::Clone")
            ) else { return Err(format!("unsupported SOURCE class view operation bound: {bound}")); };
            clone_bounds.insert(param.clone());
        }
        let result=operation.result.as_ref().map(|t|format!(" -> {}",emit::emit_type(t))).unwrap_or_default();
        signatures.push(format!("fn {}(&self){result};",operation.name));
        let type_arguments=owner.type_params.join(", ");
        methods.push(format!("fn {}(&self){result} {{ {}::<{type_arguments}>::{}(std::clone::Clone::clone(&self.original)) }}",operation.name,crate::java_naming::rust_name_for_java_named_type(&owner.name),actual.rust_name));
        if let Some((_, variants)) = carrier {
            carrier_bounds.extend(crate::representation_lowering::source_hierarchy_selected_method_bounds(
                owner, operation.method, variants, ctx.support_local_type_program,
                ctx.facts, ctx.representations, ctx.signatures,
            ));
            carrier_methods.push(format!(
                "fn {}(&self){result} {{ self.original.{}() }}", operation.name, operation.name,
            ));
        }
        forwarders.push(format!("pub fn {}(&self){result} {{self.operations.{}()}}",operation.name,operation.name));
    }
    let view=&plan.layout.view_name;let ops=format!("{view}Ops");let adapter=format!("{view}Header");let factory=&plan.layout.factory_name;let identity=&plan.layout.identity_name;
    let params=owner.type_params.join(", ");let bounds = owner.type_params.iter().map(|p| {
        let clone_bound = if clone_bounds.contains(p) { " + Clone" } else { "" };
        format!("{p}: std::any::Any{clone_bound}")
    }).collect::<Vec<_>>().join(", ");let header=emit::emit_type(&plan.header);
    let erased_forwarder = if publishes_erased_capture {
        let binary = &owner.source_names.as_ref().expect("authenticated SOURCE owner").binary;
        let erased_factory = erased_factory_name(plan.layout, owner);
        format!(r#"
pub fn {erased_factory}<{bounds}>(original: {header}) -> JavaErasedValue {{
    let retained = std::clone::Clone::clone(&original);
    JavaErasedValue::from_unprojected_source_reference(original)
        .with_java_runtime_class(JavaClass::<()>::literal({binary:?}))
        .with_source_interface_projection::<Self, _>(move || Self::{factory}(std::clone::Clone::clone(&retained)))
}}
"#)
    } else {
        String::new()
    };
    let carrier_forwarder = if let Some((carrier, variants)) = carrier {
        carrier_bounds.extend(clone_bounds.iter().map(|p| format!("{p}: Clone")));
        let carrier_where = if carrier_bounds.is_empty() {
            String::new()
        } else {
            format!(" where {}", carrier_bounds.into_iter().collect::<Vec<_>>().join(", "))
        };
        let carrier_adapter = format!("{adapter}Carrier");
        let factory = carrier_erased_factory_name(plan.layout, owner);
        let marker = crate::representation_lowering::source_hierarchy_type_marker_name(variants);
        let arms = variants.iter().map(|variant| {
            let reference = attach_parameterized_comparison(variant, owner, view, &params, ctx)
                .or_else(|| {
                    let child = capture_carrier_variant(variant, ctx)?;
                    super::source_comparable::attach_fixed_argument_override(child, ctx)
                })
                .unwrap_or_else(|| "JavaErasedValue::from_unprojected_source_reference(value)".into());
            format!("{carrier}::{variant}(value, ..) => {reference},")
        }).collect::<Vec<_>>().join("\n");
        let methods = carrier_methods.join("\n");
        format!(r#"
struct {carrier_adapter}<{params}> {{ original: {carrier}<{params}> }}
impl<{bounds}> {ops} for {carrier_adapter}<{params}>{carrier_where} {{
{methods}
fn {identity}(&self) -> *const () {{ JavaReferenceIdentity::java_reference_identity(&self.original) }}
}}
impl {view} {{
pub fn {factory}<{bounds}>(original: {carrier}<{params}>) -> JavaErasedValue{carrier_where} {{
    let runtime_class = original.get_class();
    let retained = std::clone::Clone::clone(&original);
    let erased = match original {{
        {arms}
        {carrier}::{marker}(never, _) => match never {{}},
    }};
    erased.with_java_runtime_class(runtime_class).with_source_interface_projection::<Self, _>(move || {{
        let original = std::clone::Clone::clone(&retained);
        Self {{ operations: std::rc::Rc::new({carrier_adapter} {{ original }}) }}
    }})
}}
}}
"#)
    } else {
        String::new()
    };
    let code=format!(r#"
trait {ops} {{
{signatures}
fn {identity}(&self)->*const ();
}}
struct {adapter}<{params}> {{ original: {header} }}
impl<{bounds}> {ops} for {adapter}<{params}> {{
{methods}
fn {identity}(&self)->*const () {{ JavaReferenceIdentity::java_reference_identity(&self.original) }}
}}
#[derive(Clone)]
pub struct {view} {{ operations: std::rc::Rc<dyn {ops}> }}
impl {view} {{
pub fn {factory}<{bounds}>(original:{header})->Self {{ Self {{ operations:std::rc::Rc::new({adapter} {{original}}) }} }}
{erased_forwarder}
{forwarders}
}}
impl JavaReferenceIdentity for {view} {{fn java_reference_identity(&self)->*const () {{self.operations.{identity}()}}}}
{carrier_forwarder}
"#,signatures=signatures.join("\n"),methods=methods.join("\n"),forwarders=forwarders.join("\n"));
    let committed=crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::ErasedObjectCore).preserve(RustExpr::Raw(code));
    let fragment=ctx.runtime_frame.map(|frame|frame.render_expr(&committed)).unwrap_or_else(||crate::runtime_support::render_conversion_expr(&committed));
    file.items.push(fragment.into_item());Ok(())
}

pub(super) fn lower_conversion(expression:&RustExpr,actual:&RustSlotShape,target:&RustSlotShape,ctx:LowerCtx<'_>,env:&ShapeEnv)->Option<RustExpr>{
    let DispatchShape::SourceClassView{owner,view_name}=&target.dispatch else{return None};
    let plan=complete(&target.java_ty,ctx).ok()?;
    if plan.owner.name!=*owner||plan.layout.view_name!=*view_name{return None;}
    if actual.ownership!=OwnershipShape::Owned||target.ownership!=OwnershipShape::Owned{return None;}
    if actual==target{return Some(expression.clone());}
    if let Some(element)=target.optional_element_type(){
        let payload=optional_element_slot_shape_with_facts(target,element,ctx.facts);
        let value=if let Some(element)=actual.optional_element_type(){
            let from=optional_element_slot_shape_with_facts(actual,element,ctx.facts);
            let name=env.fresh_local_name("__java_class_view_present");
            let adapted=lower_conversion(&RustExpr::Var(name.clone()),&from,&payload,ctx,env)?;
            receiver_method_call_projection_exact(expression.clone(),"map",vec![RustExpr::Closure{params:vec![crate::rust_ir::RustClosureParam{pattern:name,ty:None}],body:crate::rust_ir::RustClosureBody::Expr(Box::new(adapted)),return_type:None,is_move:false}])
        }else{option_some_projection(lower_conversion(expression,actual,&payload,ctx,env)?)};
        return Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),value));
    }
    if actual.optional_element_type().is_some(){return None;}
    if actual.dispatch==target.dispatch{return Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),expression.clone()));}
    if actual.ownership!=OwnershipShape::Owned||target.ownership!=OwnershipShape::Owned
        ||!matches!(actual.dispatch,DispatchShape::Concrete){return None;}
    let JavaType::Named{name,args}=&actual.java_ty else{return None};
    if args.len()!=plan.owner.type_params.len()||args.iter().any(|t|matches!(t,JavaType::Wildcard(_)|JavaType::Unknown(_)))
        ||!ctx.representations.same_current_source_owner_in_program(name,owner,ctx.facts,ctx.support_local_type_program){return None;}
    let actual_type=rust_type_for_slot_with_facts_and_representations(actual,ctx.facts,ctx.representations);
    let name=env.fresh_local_name("__java_class_view_original");
    let converted=function_call_projection(RustExpr::path([view_name.as_str(),plan.layout.factory_name.as_str()]),vec![RustExpr::Var(name.clone())]);
    let value=RustExpr::Block{stmts:vec![RustStmt::Let{mutable:false,name,ty:Some(actual_type),value:Some(expression.clone())}],tail:Some(Box::new(converted))};
    let completion=if crate::coercion::expr_is_result_propagated(expression){Some(RustExprShape::ResultPropagated)}else if crate::coercion::rust_expr_is_result_panic_recovered(expression){Some(RustExprShape::ResultPanicRecovered)}else{None};
    let value=if let Some(marker)=completion{RustExpr::shaped(marker,value)}else{value};
    Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),value))
}

pub(super) fn lower_call(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx<'_>,refinements:&ExprRefinements)->Option<RustExpr>{
    let Expr::Call{receiver:Some(receiver),args,resolved:Some(call),..}=expr else{return None};
    let shape=infer_expr_shape_with_context(receiver,env,ctx.expr_shape_context());
    if !matches!(shape.dispatch,DispatchShape::SourceClassView{..}){return None;}
    let plan=match complete(&shape.java_ty,ctx){Ok(p)=>p,Err(reason)=>return Some(unsupported_class_view(&reason))};
    if !call.invocation_is_consistent()||call.invocation.is_none()||!args.is_empty()
        ||!ctx.representations.same_current_source_owner_in_program(&call.declaring_type,&plan.owner.name,ctx.facts,ctx.support_local_type_program){return Some(unsupported_class_view("SOURCE class view selected member/owner is unproved"));}
    let Some(operation)=plan.operations.iter().find(|op|op.name==call.rust_name)else{return Some(unsupported_class_view("SOURCE class view dependent or generic operation is unsupported"))};
    let value=lower_expr_with_refinements(receiver,env,ctx,refinements);
    let value=if shape.optional_element_type().is_some(){make_java_null_expect_catchable_in_propagating_ctx(unwrap_java_null_receiver_projection(receiver_method_call_projection_exact(value,"as_ref",vec![])),ctx)}else{value};
    let call=receiver_method_call_projection_exact(value,&operation.name,vec![]);
    Some(if ctx.exceptions.method_plan(plan.owner,operation.method).wrap_returns_in_result(){apply_result_value_policy_from_ctx(call,ctx)}else{call})
}
pub(super) fn unsupported_class_view(reason:&str)->RustExpr{macro_call_projection("compile_error",vec![rust_string_literal_projection(reason)])}

pub(super) fn fresh_new(expr:&Expr,env:&ShapeEnv,slot:&Slot,ctx:LowerCtx<'_>,refinements:&ExprRefinements)->Option<RustExpr>{
    let target=slot_target_shape(slot)?;
    if !matches!(target.dispatch,DispatchShape::SourceClassView{..}){return None;}
    let Expr::New{resolved:Some(call),..}=expr else{return None};
    if call.invocation.is_none()||!call.invocation_is_consistent(){return Some(unsupported_class_view("SOURCE class view construction lacks actual selected constructor"));}
    let mut actual=crate::shape_projection::storage_shape_for_java_type(ctx.representations,call.constructed_type.clone());
    actual.ownership=OwnershipShape::Owned;
    let value=lower_expr_with_refinements(expr,env,ctx,refinements);
    let placement=crate::storage_strategy::effective_storage_placement(ctx.facts.storage_placement_for(&call.declaring_type),ctx.representations.storage_placement_for(&call.declaring_type));
    let value=if placement.shared()&&source_constructor_result_needs_storage(&value,&call.declaring_type,ctx){crate::slot_render::storage_placement_construction_expr(placement,value)}else{value};
    Some(lower_conversion(&value,&actual,target,ctx,env).unwrap_or_else(||unsupported_class_view("SOURCE class view constructor/header conversion is unproved")))
}
pub(super) fn dependent_access(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx<'_>)->Option<RustExpr>{
    let receiver=match expr{Expr::FieldAccess(receiver,_, _)=>receiver.as_ref(),Expr::Cast{expr,..}|Expr::InstanceOf{expr,..}=>expr.as_ref(),_=>return None};
    let shape=infer_expr_shape_with_context(receiver,env,ctx.expr_shape_context());
    if matches!(expr,Expr::Cast{..}|Expr::InstanceOf{..})
        && crate::source_class_views::array_contains_view(&shape.java_ty,ctx.representations){
        return Some(unsupported_class_view("SOURCE class view array runtime casts require an original-header element codec"));
    }
    matches!(shape.dispatch,DispatchShape::SourceClassView{..}).then(||unsupported_class_view("SOURCE class view dependent field/capture or runtime-cast operation is unsupported"))
}
pub(super) fn identity_capability(shape:&RustSlotShape,ctx:LowerCtx<'_>)->bool{
    matches!(shape.dispatch,DispatchShape::SourceClassView{..})&&complete(&shape.java_ty,ctx).is_ok()
}

/// Until original-header erasure/interface recovery has a selected physical
/// receipt, reject that demanded edge instead of boxing the operation proxy.
pub(super) fn refuse_slot(expr:&Expr,env:&ShapeEnv,slot:&Slot,ctx:LowerCtx<'_>)->Option<RustExpr>{
    let target=slot_target_shape(slot)?;
    let actual=infer_expr_shape_with_context(expr,env,ctx.expr_shape_context());
    if crate::source_class_views::array_contains_view(&actual.java_ty,ctx.representations){
        fn same_array(left:&JavaType,right:&JavaType,ctx:LowerCtx<'_>)->bool{
            let left=crate::types::without_nullable(left);let right=crate::types::without_nullable(right);
            match(left,right){
                (JavaType::Array(a),JavaType::Array(b))=>same_array(a,b,ctx),
                (JavaType::Named{name:a,args:aa},JavaType::Named{name:b,args:ba})=>aa==ba&&ctx.representations.same_current_source_owner_in_program(a,b,ctx.facts,ctx.support_local_type_program),
                _=>false,
            }
        }
        if target.view==ViewShape::ReferenceArray || target.native_allocation.sync()
            ||!same_array(&actual.java_ty,&target.java_ty,ctx){
            return Some(unsupported_class_view("SOURCE class view array erasure/covariance requires an original-header element codec"));
        }
    }
    if matches!(actual.dispatch,DispatchShape::SourceClassView{..})
        && !matches!(target.dispatch,DispatchShape::SourceClassView{..}) {
        return Some(unsupported_class_view("SOURCE class view erasure/interface/capture transport requires an original-header receipt"));
    }
    None
}

/// Borrow a complete erased header until the positive class view is recovered.
pub(super) fn lower_erased_cast(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Cast { origin, ty, expr: source } = expr else { return None };
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    source_interface_checked_cast::current_cast_site(origin, ctx)?;
    // Reuse the current SOURCE/LOCAL/owning declaration gates. The view's
    // producer must attach this precise Rust TypeId to the erased header.
    let plan = complete(ty, ctx).ok()?;
    if !ctx.source_emission.contains_exact_named_declaration(plan.owner) {
        return None;
    }

    let actual = physical_call_value_shape(source, env, ctx);
    if actual.dispatch != DispatchShape::ErasedObject {
        return None;
    }
    let nullable = actual.optional_element_type().is_some();
    let mut produced = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations, ty.clone(),
    );
    if !matches!(produced.dispatch, DispatchShape::SourceClassView { .. }) {
        return None;
    }
    produced.ownership = OwnershipShape::Owned;
    if nullable {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
    }
    let binary = plan.owner.source_names.as_ref()?.binary.as_str();
    let supplied = lower_expr_with_refinements(source, env, ctx, refinements);
    let supplied = apply_result_propagation_policy_from_ctx(supplied, source, env, ctx);
    let input = env.fresh_local_name("__java_class_view_erased");
    let input_ref = RustExpr::Var(input.clone());
    let recover = |borrow| function_call_projection(
        RustExpr::GenericPath {
            base: vec!["java_checked_source_class_view".into()],
            args: vec![RustType::Named(plan.layout.view_name.clone()), RustType::Named("_".into())],
            member: None,
        },
        vec![borrow, rust_string_literal_projection(binary)],
    );
    let checked = if nullable {
        let present = recover(RustExpr::Var("__java_class_view_present".into()));
        let mapped = receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(input_ref, "as_ref", vec![]),
            "map", vec![single_untyped_closure_expr("__java_class_view_present", present)],
        );
        receiver_method_call_projection_exact(mapped, "transpose", vec![])
    } else {
        recover(input_ref)
    };
    let value = RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(
            &input, force_shared_borrow_projection(RustExpr::Grouped(Box::new(supplied))),
        )],
        tail: Some(Box::new(apply_result_value_policy_from_ctx(checked, ctx))),
    };
    let value = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::ErasedObjectCore,
    ).preserve(value);
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    Some((RustExpr::shaped_as(completion, Some(produced.clone()), value), produced))
}

/// Erase an exact SOURCE allocation and publish its admitted capture facet.
/// Carrier variants keep their own allocation and runtime class.
pub(super) fn lower_root_erasure(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    lower_wildcard_root_erasure(expr, env, slot, ctx, refinements)
        .or_else(|| raw_source_fields::lower_erasure(expr, env, slot, ctx, refinements))
}

fn lower_wildcard_root_erasure(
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
    {
        return None;
    }

    let actual = physical_call_value_shape(expr, env, ctx);
    let payload = crate::types::without_nullable(&actual.java_ty);
    let JavaType::Named { name, args } = payload else { return None; };
    let is_carrier = slot_shape_is_source_hierarchy_carrier(&actual, ctx.representations);
    if args.iter().any(|arg| matches!(arg, JavaType::Wildcard(_) | JavaType::Unknown(_)))
        || actual.ownership != OwnershipShape::Owned
        || (actual.dispatch != DispatchShape::Concrete && !is_carrier)
    {
        return None;
    }
    let source = ctx.representations.current_source_declaration_in_program(
        name, ctx.facts, ctx.support_local_type_program,
    )?;
    let mut payload_shape = actual.clone();
    payload_shape.java_ty = payload.clone();
    let header = rust_type_for_slot_with_facts_and_representations(
        &payload_shape, ctx.facts, ctx.representations,
    );
    let mut child_projection = None;
    let (plan, carrier_factory) = if let Ok(plan) = complete(&wildcard_type(source), ctx)
        && !args.is_empty() && plan.owner == source && !captured_field_demands(source, ctx).is_empty()
    {
        if is_carrier {
            capture_carrier(source, ctx)?;
        } else if !rust_type_is_top_level_shared_handle(&header) {
            return None;
        }
        (plan, is_carrier)
    } else {
        if is_carrier || args.len() != source.type_params.len()
            || !rust_type_is_top_level_shared_handle(&header) {
            return None;
        }
        let program = ctx.support_local_type_program;
        let substitutions = source.type_params.iter().cloned().zip(args.iter().cloned()).collect();
        let mut selected = ctx.representations.source_class_view_layouts().filter_map(|layout| {
            let owner = crate::source_class_views::declaration(program, &layout.owner)?;
            let plan = complete(&wildcard_type(owner), ctx).ok()?;
            if captured_field_demands(owner, ctx).is_empty() {
                return None;
            }
            let (carrier, variants) = capture_carrier(owner, ctx)?;
            let variant = variants.iter().find(|variant| {
                capture_carrier_variant(variant, ctx)
                    .is_some_and(|owner| owner.source_names == source.source_names)
            })?;
            let parent_args = crate::inherited_members::source_class_ancestor_type_arguments(
                program, source, owner,
            )?;
            if !args.is_empty() {
                let prepared = ctx.prepared_original_types?;
                let names = source.source_names.as_ref()?;
                let parent = owner.source_names.as_ref()?;
                let count = 1 + source.implements.len();
                let selected = prepared.original_selected_superclass_owner(names, count)?;
                if !matches!(selected, crate::original_java_authority::OriginalHierarchySelectedOwner::Source { declaration, .. }
                    if Some(declaration) == parent.original_declaration.as_ref())
                {
                    return None;
                }
                let (bound, original_args) = prepared.original_bound_parent(names, 0, count)?;
                if !matches!(bound, crate::instantiated_native_ancestry::BoundOwner::Source(name) if name == &parent.canonical)
                    || original_args.len() != owner.type_params.len()
                {
                    return None;
                }
                use crate::instantiated_native_ancestry::{BinderId, BinderOwner, BoundType};
                for (parameter, original) in owner.type_params.iter().zip(original_args) {
                    let BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index }) = original else {
                        return None;
                    };
                    let JavaType::Named { name, args } = parent_args.get(parameter)? else { return None; };
                    if declaration != &names.canonical || !args.is_empty() || source.type_params.get(*index) != Some(name) {
                        return None;
                    }
                }
            }
            let type_args = owner.type_params.iter().map(|parameter| {
                let actual = crate::resolve::substitute_method_type_variables(parent_args.get(parameter)?, &substitutions);
                if matches!(actual, JavaType::Wildcard(_) | JavaType::Unknown(_)) {
                    return None;
                }
                let shape = crate::shape_projection::storage_shape_for_java_type(
                    ctx.representations, actual,
                );
                Some(rust_type_for_slot_with_facts_and_representations(
                    &shape, ctx.facts, ctx.representations,
                ))
            }).collect::<Option<Vec<_>>>()?;
            Some((plan, carrier, variant, type_args))
        });
        let (plan, carrier, variant, type_args) = selected.next()?;
        if selected.next().is_some() {
            return None;
        }
        child_projection = Some((carrier, variant, type_args));
        (plan, true)
    };

    let target_payload = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations, crate::types::without_nullable(&target.java_ty).clone(),
    );
    let boxed = !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
        && rust_type_for_slot_with_facts_and_representations(
            &target_payload, ctx.facts, ctx.representations,
        ) == crate::slot_render::erased_object_rust_type();
    if !boxed && !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts) {
        return None;
    }

    let nullable_input = actual.optional_element_type().is_some();
    let nullable_target = target.optional_element_type().is_some();
    if nullable_input && !nullable_target {
        return None;
    }
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let erased_factory = if carrier_factory {
        carrier_erased_factory_name(plan.layout, plan.owner)
    } else {
        erased_factory_name(plan.layout, plan.owner)
    };
    let retain = |reference| {
        let copied = function_call_projection(
            RustExpr::TraitAssociatedPath {
                ty: header.clone(),
                trait_name: "std::clone::Clone".into(),
                member: "clone".into(),
            },
            vec![reference],
        );
        let header = if let Some((carrier, variant, type_args)) = &child_projection {
            function_call_projection(
                RustExpr::GenericPath {
                    base: vec![(*carrier).to_string()],
                    args: type_args.clone(),
                    member: Some(crate::representation_lowering::closed_enum_payload_constructor_name(variant)),
                },
                vec![copied],
            )
        } else {
            copied
        };
        let value = function_call_projection(
            RustExpr::path([plan.layout.view_name.as_str(), erased_factory.as_str()]),
            vec![header],
        );
        if boxed {
            RustExpr::Cast {
                expr: Box::new(function_call_projection(RustExpr::path(["Box", "new"]), vec![value])),
                ty: "Box<dyn std::any::Any>".into(),
            }
        } else {
            value
        }
    };
    let value = if nullable_input {
        let present = env.fresh_local_name("__java_class_view_header");
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "map", vec![single_untyped_closure_expr(&present, retain(RustExpr::Var(present.clone())))],
        )
    } else {
        let value = retain(force_shared_borrow_projection(RustExpr::Grouped(Box::new(value))));
        if nullable_target { option_some_projection(value) } else { value }
    };
    let value = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::ErasedObjectCore,
    ).preserve(value);
    Some(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), value))
}
