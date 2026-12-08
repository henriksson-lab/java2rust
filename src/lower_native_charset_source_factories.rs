//! A compiled Charset has executable factories only after both actual owning
//! companions have passed their declaration, receiver and result ABI checks.
use super::*;
use crate::native_charset_coder_provider::Kind;
use crate::original_java_authority::OriginalDeclarationId;
use crate::original_string_type_binding::MemberTypePosition;
use crate::source_emission::SourceCallableEmissionInventory;

fn factory_declaration(method: &MethodDecl) -> Option<&OriginalDeclarationId> {
    method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")
}

fn saved_factory_member<'a>(
    namespace: &'a Program,
    current_owner: &TypeDecl,
    declaration: &OriginalDeclarationId,
) -> Option<(&'a TypeDecl, &'a Member, &'a MethodDecl)> {
    let owner_names = current_owner.source_names.as_ref()?;
    let owner_id = owner_names.original_declaration.as_ref()?;
    if current_owner.original_declaration.as_ref() != Some(owner_id)
        || !declaration.is_direct_method_of(owner_id)
    {
        return None;
    }
    let mut owners = namespace
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .filter(|owner| owner.original_declaration.as_ref() == Some(owner_id));
    let saved_owner = owners.next()?;
    if owners.next().is_some() || saved_owner.source_names.as_ref() != Some(owner_names) {
        return None;
    }
    let mut members = saved_owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) if factory_declaration(method) == Some(declaration) => {
                Some((member, method))
            }
            _ => None,
        });
    let (member, method) = members.next()?;
    members
        .next()
        .is_none()
        .then_some((saved_owner, member, method))
}

pub(super) fn factory_impl(
    ty: &TypeDecl,
    inventory: &SourceCallableEmissionInventory,
    ctx: LowerCtx<'_>,
) -> Option<RustItem> {
    native_charset_text::checked_projection(ty, ctx).ok()?;
    let placement = source_shared_storage_placement(&ty.name, ctx);
    if !ctx.source_emission.contains_exact_named_declaration(ty)
        || !placement.shared()
        || !placement.is_implemented()
        || !ty.type_params.is_empty()
        || ty.modifiers.contains(&Modifier::Abstract)
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let saved_namespace = prepared.namespace();
    let scope = prepared.member_type_transport_scope(saved_namespace)?;
    let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(
        ty,
        ctx.support_local_type_program,
    );
    let mut methods = vec![if placement.sync() {
        "fn charset_original_sync_object(&self) -> JavaSyncErasedReference {
            java_sync_source_charset_to_object(::std::clone::Clone::clone(self))
        }"
        .to_owned()
    } else {
        "fn charset_original_object(&self) -> JavaErasedValue {
            java_source_charset_to_object(::std::clone::Clone::clone(self))
        }"
        .to_owned()
    }];
    for (kind, java, rust) in [
        (Kind::Encoder, "newEncoder", "charset_new_encoder"),
        (Kind::Decoder, "newDecoder", "charset_new_decoder"),
    ] {
        let matches_factory = |method: &MethodDecl| method.name == java && method.params.is_empty();
        let mut direct = ty.members.iter().filter_map(|member| match member {
            Member::Method(method) if matches_factory(method) => Some((ty, method)),
            _ => None,
        });
        let (owner, method) = match direct.next() {
            Some(candidate) if direct.next().is_none() => candidate,
            Some(_) => return None,
            None => {
                let mut candidates = inherited
                    .iter()
                    .filter(|item| matches_factory(item.method()));
                let candidate = candidates.next()?;
                if candidates.next().is_some() {
                    return None;
                }
                (candidate.declaring_ty(), candidate.method())
            }
        };
        let original = factory_declaration(method)?;
        if original.original_name() != java
            || !method.modifiers.contains(&Modifier::Public)
            || method.modifiers.contains(&Modifier::Static)
            || method.body.is_none()
            || !method.type_params.is_empty()
        {
            return None;
        }
        // checked_projection authenticated the receiving class's current
        // body. An inherited factory has its own declaring-body lease.
        if !std::ptr::eq(owner, ty)
            && ![ctx.support_local_type_program, ctx.program]
                .into_iter()
                .any(|program| {
                    prepared
                        .constructor_body_scope(program)
                        .ok()
                        .flatten()
                        .is_some_and(|body| body.contains_current_type(owner))
                })
        {
            return None;
        }
        // Member TYPE evidence belongs to the immutable pre-resolution image.
        // Join that exact member ID to the resolved body rather than replaying
        // the saved TYPE mask against different expression annotations.
        let (saved_owner, saved_member, saved_method) =
            saved_factory_member(saved_namespace, owner, original)?;
        let mask = scope.member_type_transport(
            saved_owner,
            saved_member,
            MemberTypePosition::MethodReturn,
            &saved_method.return_type,
        )?;
        let JavaType::Named { name, args } = crate::types::without_nullable(&method.return_type)
        else {
            return None;
        };
        if mask.canonical_class_name(&saved_method.return_type)? != kind.owner()
            || !args.is_empty()
            || crate::native_charset_coder_provider::selected(name, ctx.facts)?.kind() != kind
        {
            return None;
        }
        let call = source_protocol_method_call_from_emission(
            ty,
            owner,
            method,
            Vec::new(),
            &[],
            inventory,
            ctx,
        )?;
        if !call.where_bounds.is_empty() {
            return None;
        }
        let root = kind.physical(placement.sync());
        let value = RustType::Named(root.into());
        let checked = emit::emit_expr(&call.checked_call);
        let body = if call.source_ok_type == value {
            format!("({checked}).map(Some)")
        } else if call.source_ok_type == RustType::Option(Box::new(value)) {
            checked
        } else {
            return None;
        };
        methods.push(format!(
            "fn {rust}(&self) -> Result<Option<{root}>, JavaException> {{ {body} }}",
        ));
    }
    let factory = if placement.sync() {
        "JavaSyncCharsetFactory"
    } else {
        "JavaLocalCharsetFactory"
    };
    Some(RustItem::Raw(format!(
        "impl {factory} for {} {{\n{}\n}}\n",
        emit::emit_type(&shared_storage_handle_rust_type(ty, ctx)),
        methods.join("\n"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lower::native_path_original_contracts::{
        prepared_batch_method, prepared_original_batch,
    };

    #[test]
    fn compiled_charset_factories_join_saved_return_types_to_actual_companions() {
        let batch = prepared_original_batch(vec![(
            "FactoryProbe.java",
            r#"
            import java.nio.charset.Charset;
            import java.nio.charset.CharsetEncoder;
            import java.nio.charset.CharsetDecoder;
            import java.nio.charset.StandardCharsets;
            class FactoryProbe {
                static class Delegating extends Charset {
                    int encoders, decoders;
                    Delegating() { super("custom", null); }
                    public boolean contains(Charset other) { return other == this; }
                    static void note() {}
                    public CharsetEncoder newEncoder() {
                        note();
                        encoders++;
                        return StandardCharsets.UTF_16LE.newEncoder();
                    }
                    public CharsetDecoder newDecoder() {
                        note();
                        decoders++;
                        return StandardCharsets.UTF_16LE.newDecoder();
                    }
                }
                static boolean run() {
                    Delegating original = new Delegating();
                    Delegating alias = original;
                    CharsetEncoder encoder = alias.newEncoder();
                    CharsetDecoder decoder = original.newDecoder();
                    return original == alias && encoder.charset() == decoder.charset();
                }
            }
        "#,
        )]);
        let (ctx, _, _) = prepared_batch_method(batch, "FactoryProbe", "run");
        let owner = ctx
            .program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .find(|ty| {
                ty.source_names
                    .as_ref()
                    .is_some_and(|names| names.binary == "FactoryProbe$Delegating")
            })
            .unwrap();
        let mut inventory = ctx
            .source_emission
            .callable_inventory_for_type(owner, shared_storage_handle_rust_type(owner, ctx))
            .unwrap();
        assert!(
            factory_impl(owner, &inventory, ctx).is_none(),
            "a saved header alone supplies no actual companions"
        );
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if !matches!(method.name.as_str(), "newEncoder" | "newDecoder") {
                continue;
            }
            let saved = saved_factory_member(
                ctx.prepared_original_types.unwrap().namespace(),
                owner,
                factory_declaration(method).unwrap(),
            )
            .unwrap()
            .2;
            assert_ne!(
                saved.body, method.body,
                "the current and saved method carry different resolved call annotations"
            );
            let rust_name = crate::java_signature::source_method_rust_name(method);
            let mut emitted = Vec::new();
            push_method_with_outer_handle_companion(&mut emitted, ctx.program, owner, method, ctx);
            inventory.record(owner, method, &rust_name, &emitted);
        }
        let adapter = factory_impl(owner, &inventory, ctx)
            .expect("current actual encoder and decoder owning companions");
        let text = emit::emit_file(&RustFile {
            items: vec![adapter],
        });
        assert!(
            text.contains("impl JavaLocalCharsetFactory for std::rc::Rc"),
            "{text}"
        );
        for factory in ["new_encoder_with_outer", "new_decoder_with_outer"] {
            assert!(text.contains(factory), "{text}");
        }
        assert_eq!(text.matches(".map(Some)").count(), 2, "{text}");
    }
}
