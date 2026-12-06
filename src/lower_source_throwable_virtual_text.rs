//! Checked virtual text endpoints for one authenticated emitted SOURCE owner.
//! Original declaration selection, current body identity and actual companion
//! emission are distinct obligations; no ABI is reconstructed from a spelling.
use super::*;
use crate::original_java_authority::OriginalDeclarationId;
use crate::source_emission::SourceCallableEmissionInventory;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    ToString,
    GetLocalizedMessage,
    GetMessage,
}
impl Slot {
    const ALL: [Self; 3] = [Self::ToString, Self::GetLocalizedMessage, Self::GetMessage];
    fn java_name(self) -> &'static str {
        match self {
            Self::ToString => "toString",
            Self::GetLocalizedMessage => "getLocalizedMessage",
            Self::GetMessage => "getMessage",
        }
    }
    fn rust_variant(self) -> &'static str {
        match self {
            Self::ToString => "ToString",
            Self::GetLocalizedMessage => "GetLocalizedMessage",
            Self::GetMessage => "GetMessage",
        }
    }
    fn from_java_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.java_name() == name)
    }
}

pub(super) struct DispatcherEmission {
    /// A concrete associated function; pass only alongside its emitted item.
    pub rust_path: String,
    /// The exact type stored inside the original-owner Any cap.
    pub header: RustType,
    pub item: String,
}

fn logical_string(facts: &FactSet) -> RustType {
    if facts.java_string_identity_representation {
        RustType::Named("JavaString".into())
    } else {
        RustType::String
    }
}

fn normalize_call(
    selected: CertifiedSourceProtocolCall,
    logical: &RustType,
) -> Result<RustExpr, String> {
    if !selected.where_bounds.is_empty() {
        return Err("SOURCE Throwable text endpoint has unbound companion obligations".into());
    }
    let checked = replace_self_receiver_with_replacement(
        selected.checked_call,
        &SelfReceiverReplacement::java_self(),
    );
    if &selected.source_ok_type == logical {
        return Ok(receiver_method_call_projection_exact(
            checked,
            "map",
            vec![RustExpr::path(["Some"])],
        ));
    }
    if selected.source_ok_type == RustType::Option(Box::new(logical.clone())) {
        return Ok(checked);
    }
    Err("SOURCE Throwable text endpoint does not return the exact owning logical String or nullable logical String ABI".into())
}

fn method_id(owner: &TypeDecl, method: &MethodDecl) -> Result<OriginalDeclarationId, String> {
    let owner_id = owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .ok_or("SOURCE Throwable text owner lacks its original declaration")?;
    let id = method
        .original_type_context
        .as_ref()
        .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
        .ok_or("SOURCE Throwable text method lacks its exact original declaration")?;
    if !id.is_direct_method_of(owner_id) || id.original_name() != method.name {
        return Err("SOURCE Throwable text method was transplanted or renamed".into());
    }
    Ok(id.clone())
}

/// The exact Java zero-argument override surface. Complete current-body
/// identity is checked separately before this census can authorize selection.
fn slot_census(owner: &TypeDecl) -> Result<Vec<(Slot, OriginalDeclarationId)>, String> {
    let mut result = Vec::new();
    for member in &owner.members {
        let Member::Method(method) = member else {
            continue;
        };
        let Some(slot) = Slot::from_java_name(&method.name) else {
            continue;
        };
        if !method.params.is_empty() || method.modifiers.contains(&Modifier::Static) {
            continue;
        }
        if !method.modifiers.contains(&Modifier::Public)
            || !method.type_params.is_empty()
            || !(matches!(method.return_type, JavaType::String)
                || matches!(&method.return_type, JavaType::Named { name, args }
                    if name == "java.lang.String" && args.is_empty()))
        {
            return Err(
                "SOURCE Throwable text candidate is not the original public ()String override"
                    .into(),
            );
        }
        let id = method_id(owner, method)?;
        if result.iter().any(|(previous, _)| *previous == slot) {
            return Err("SOURCE Throwable text override census is ambiguous".into());
        }
        result.push((slot, id));
    }
    Ok(result)
}

fn original_owner<'a>(
    current: &TypeDecl,
    prepared: &'a crate::original_string_type_binding::PreparedOriginalTypeUnits,
) -> Result<&'a TypeDecl, String> {
    let id = current
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .ok_or("SOURCE Throwable text owner has no original identity")?;
    let mut matches = prepared
        .units()
        .iter()
        .flat_map(|unit| &unit.types)
        .flat_map(type_decl_and_nested_types)
        .filter(|owner| {
            owner
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref())
                == Some(id)
        });
    let owner = matches
        .next()
        .ok_or("SOURCE Throwable original owner is outside the prepared input universe")?;
    if matches.next().is_some() {
        return Err("SOURCE Throwable original owner identity is ambiguous".into());
    }
    Ok(owner)
}

fn base_body(slot: Slot) -> String {
    let operation = match slot {
        Slot::ToString => "__java_throwable_base.base_to_string_result().map(Some)",
        Slot::GetLocalizedMessage => "__java_throwable_base.base_get_localized_message_result()",
        Slot::GetMessage => "__java_throwable_base.base_get_message_result()",
    };
    // Into clones the embedded base inside a scoped payload read, then retains
    // the most-derived owner outside that loan. Never borrow __java_super here.
    format!(
        "{{ let __java_throwable_base: JavaException = std::convert::Into::<JavaException>::into(std::clone::Clone::clone(__java_self)); {operation} }}"
    )
}

fn dispatcher_name(ty: &TypeDecl, ctx: LowerCtx<'_>) -> String {
    let mut used = std::collections::BTreeSet::new();
    let mut methods = ty
        .members
        .iter()
        .filter_map(|member| {
            if let Member::Method(method) = member {
                Some(method)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(
        ty,
        ctx.support_local_type_program,
    );
    methods.extend(inherited.iter().map(|method| method.method()));
    for method in methods {
        let name = crate::java_signature::source_method_rust_name(method);
        used.insert(name.clone());
        used.insert(crate::java_naming::outer_handle_companion_name(&name));
    }
    let base = "__java_throwable_virtual_text_dispatch";
    let mut name = base.to_owned();
    let mut index = 2;
    while used.contains(&name) {
        name = format!("{base}_{index}");
        index += 1;
    }
    name
}

/// Semantic/current-body contract only, not executable endpoint authority.
/// Successful native callers depend on mandatory later `emit` finalization for
/// every authenticated runtime SOURCE owner in their closed cause domain.
pub(super) struct PreparedVirtualTextContract {
    selected: [Option<(TypeDecl, MethodDecl)>; 3],
    logical: RustType,
    header: RustType,
}

/// A primary unit may repeat part of its owning namespace. Those copies must
/// agree before either view can supply an authenticated body. Otherwise a
/// stale primary could donate its ancestor body to a changed support view.
fn current_declaration<'a>(
    id: &OriginalDeclarationId,
    wire: &str,
    ctx: LowerCtx<'a>,
) -> Result<&'a TypeDecl, String> {
    let mut selected: Option<&TypeDecl> = None;
    for program in [ctx.support_local_type_program, ctx.program] {
        let mut declarations = program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .filter(|candidate| {
                candidate
                    .source_names
                    .as_ref()
                    .and_then(|names| names.original_declaration.as_ref())
                    == Some(id)
            });
        let Some(current) = declarations.next() else {
            // A real primary unit need not contain its cross-file ancestors.
            continue;
        };
        if declarations.next().is_some() {
            return Err("SOURCE Throwable current text owner is duplicated within one view".into());
        }
        if current.name != wire || selected.is_some_and(|previous| previous != current) {
            return Err("SOURCE Throwable current text declaration differs between primary and owning namespace views".into());
        }
        selected = Some(current);
    }
    selected.ok_or_else(|| "SOURCE Throwable original ancestor has no current declaration".into())
}

/// No callback ABI or fn-pointer existence is inferred here. The exact
/// original/current body, ancestry, storage and native backend checks are shared
/// by early native-call admission and the later actual emission endpoint gate.
pub(super) fn prepare_current_contract(
    ty: &TypeDecl,
    ctx: LowerCtx<'_>,
) -> Result<Option<PreparedVirtualTextContract>, String> {
    let java = JavaType::Named {
        name: ty.name.clone(),
        args: vec![],
    };
    if !source_throwable::authenticated(&java, ctx) {
        return Ok(None);
    }
    if ctx.representations.world_plan().is_jvm() || !source_throwable::ready(ty, ctx) {
        return Err(
            "SOURCE Throwable virtual text requires its complete native original owning header"
                .into(),
        );
    }
    if !crate::item_assembly::rust_impl_params_for_source_type(
        ty,
        ctx.support_local_type_program,
        Some(ctx.representations),
    )
    .is_empty()
    {
        return Err(
            "SOURCE Throwable virtual text requires a complete concrete header instantiation"
                .into(),
        );
    }
    let prepared = ctx
        .prepared_original_types
        .ok_or("SOURCE Throwable text lacks prepared original input")?;
    let mut scope = None;
    for program in [ctx.support_local_type_program, ctx.program] {
        if let Some(candidate) = prepared.constructor_body_scope(program)?
            && candidate.contains_current_type(ty)
        {
            scope = Some(candidate);
            break;
        }
    }
    let scope = scope.ok_or("SOURCE Throwable text current body is not an authenticated prepared or actual resolver snapshot")?;
    let proof = ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
        .iter()
        .find(|proof| proof.owner() == ty.name)
        .ok_or("SOURCE Throwable text original ancestry is missing")?;
    let native_chain: &[&str] = match proof.native_binary_name() {
        "java.lang.Throwable" => &["java.lang.Throwable"],
        "java.lang.Exception" => &["java.lang.Exception", "java.lang.Throwable"],
        "java.lang.RuntimeException" => &["java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable"],
        "java.lang.IllegalStateException" => &["java.lang.IllegalStateException", "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable"],
        // JDK19 ICNE and IllegalArgumentException add no override of these
        // three Throwable slots. Their constructor state is a separate,
        // nontransparent nullable-name operation and grants no text endpoint.
        "java.nio.charset.IllegalCharsetNameException" => &[
            "java.nio.charset.IllegalCharsetNameException", "java.lang.IllegalArgumentException",
            "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable",
        ],
        "java.lang.Error" => &["java.lang.Error", "java.lang.Throwable"],
        _ => return Err("SOURCE Throwable selected native superclass has no certified ordinary text/getter contract".into()),
    };
    if native_chain.iter().any(|owner| {
        !crate::native_operation_backend::default_owner(owner, ctx.facts)
            || Slot::ALL.iter().any(|slot| {
                !crate::native_operation_backend::default_member(
                    owner,
                    slot.java_name(),
                    0,
                    &[],
                    ctx.facts,
                )
            })
    }) {
        return Err("SOURCE Throwable selected native text/getter backend is replaced".into());
    }
    let mut selected: [Option<(TypeDecl, MethodDecl)>; 3] = [None, None, None];
    let mut expected_owner = ty
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.clone());
    for wire in proof.owners() {
        let id = expected_owner
            .as_ref()
            .ok_or("SOURCE Throwable current ancestry extends beyond its original SOURCE chain")?;
        let current = current_declaration(id, wire, ctx)?;
        let names = current
            .source_names
            .as_ref()
            .ok_or("SOURCE Throwable ancestor lacks original names")?;
        if names.original_declaration.as_ref() != expected_owner.as_ref() {
            return Err(
                "SOURCE Throwable ancestor lookup differs from its original superclass identity"
                    .into(),
            );
        }
        if !scope.contains_current_type(current) {
            return Err(
                "SOURCE Throwable ancestor body is outside the exact current replay frame".into(),
            );
        }
        let original = original_owner(current, prepared)?;
        if proof.native_binary_name() == "java.nio.charset.IllegalCharsetNameException" {
            let overrides_name = |owner: &TypeDecl| owner.members.iter().any(|member| {
                matches!(member, Member::Method(method)
                    if method.name == "getCharsetName" && method.params.is_empty()
                        && !method.modifiers.contains(&Modifier::Static))
            });
            if overrides_name(original) || overrides_name(current) {
                // This fourth, nonfinal native getter is not one of the three
                // Throwable text endpoints below. Exporting only those three
                // would lose a known SOURCE override through an ICNE envelope.
                return Err(format!(
                    "SOURCE IllegalCharsetNameException.getCharsetName override requires implementation repair: checked native getter endpoint missing for {}; declaring SOURCE owner {}",
                    ty.name, current.name,
                ));
            }
        }
        let expected = slot_census(original)?;
        let actual = slot_census(current)?;
        if expected.len() != actual.len() || expected.iter().any(|entry| !actual.contains(entry)) {
            return Err("SOURCE Throwable original text/getter declaration was added, removed, replaced or moved".into());
        }
        // Validate every ancestor census, including a shadowed declaration.
        for (index, slot) in Slot::ALL.iter().copied().enumerate() {
            if selected[index].is_some() {
                continue;
            }
            let Some((_, id)) = expected.iter().find(|(candidate, _)| *candidate == slot) else {
                continue;
            };
            let mut methods = current.members.iter().filter_map(|member| {
                let Member::Method(method) = member else {
                    return None;
                };
                (method_id(current, method).ok().as_ref() == Some(id)).then_some(method)
            });
            let method = methods
                .next()
                .ok_or("SOURCE Throwable selected original method has no current body")?;
            if methods.next().is_some() || method.body.is_none() {
                return Err(
                    "SOURCE Throwable selected original method has no unique executable body"
                        .into(),
                );
            }
            selected[index] = Some((current.clone(), method.clone()));
        }
        let parent_count = usize::from(current.extends.is_some()) + current.implements.len();
        expected_owner = match prepared.original_selected_superclass_owner(names, parent_count) {
            Some(crate::original_java_authority::OriginalHierarchySelectedOwner::Source { declaration, .. }) => Some(declaration.clone()),
            Some(crate::original_java_authority::OriginalHierarchySelectedOwner::Class { canonical, binary, module })
                if canonical == proof.native_binary_name() && binary == proof.native_binary_name() && module == "java.base" => None,
            _ => return Err("SOURCE Throwable text superclass selection is not the authenticated native/source chain".into()),
        };
    }
    if expected_owner.is_some() {
        return Err("SOURCE Throwable text original superclass chain was truncated".into());
    }
    let logical = logical_string(ctx.facts);
    if rust_type_for_java_type_with_facts(&JavaType::String, ctx.facts) != logical {
        return Err(
            "SOURCE Throwable text requires the exact native logical String carrier".into(),
        );
    }
    Ok(Some(PreparedVirtualTextContract {
        selected,
        logical,
        header: shared_storage_handle_rust_type(ty, ctx),
    }))
}

/// Actual publication additionally requires each selected SOURCE operation's
/// exact emitted companion. A prepared semantic contract alone cannot publish
/// a dispatcher or authorize a successful whole generated packet.
pub(super) fn emit(
    ty: &TypeDecl,
    ctx: LowerCtx<'_>,
    inventory: &SourceCallableEmissionInventory,
) -> Result<Option<DispatcherEmission>, String> {
    let Some(prepared) = prepare_current_contract(ty, ctx)? else {
        return Ok(None);
    };
    let PreparedVirtualTextContract {
        selected,
        logical,
        header,
    } = prepared;
    let mut arms = Vec::new();
    for (index, slot) in Slot::ALL.iter().copied().enumerate() {
        let body = if let Some((declaring, method)) = &selected[index] {
            let call = source_protocol_method_call_from_emission(
                ty,
                declaring,
                method,
                vec![],
                &[],
                inventory,
                ctx,
            )
            .ok_or("SOURCE Throwable selected method lacks its exact emitted owning companion")?;
            emit::emit_expr(&normalize_call(call, &logical)?)
        } else {
            base_body(slot)
        };
        arms.push(format!(
            "JavaThrowableTextOperation::{} => {body},",
            slot.rust_variant()
        ));
    }
    let name = dispatcher_name(ty, ctx);
    let owner = rust_use_name_for_source_type(ty);
    let header_text = emit::emit_type(&header);
    let item = format!(
        r#"impl {owner} {{
    pub(crate) fn {name}(__java_original_owner: &dyn std::any::Any, operation: JavaThrowableTextOperation) -> Result<Option<JavaExceptionText>, JavaException> {{
        let __java_self = __java_original_owner.downcast_ref::<{header_text}>().expect("native SOURCE Throwable text dispatcher original-header invariant");
        match operation {{ {} }}
    }}
}}"#,
        arms.join("\n")
    );
    Ok(Some(DispatcherEmission {
        rust_path: format!("{owner}::{name}"),
        header,
        item,
    }))
}

#[cfg(test)]
#[path = "lower_source_throwable_virtual_text_tests.rs"]
mod contracts;

#[cfg(test)]
mod icne_contracts {
    use super::*;

    #[test]
    fn native_icne_source_get_charset_name_override_and_inherited_override_require_dispatch_repair() {
        use crate::lower::native_path_original_contracts::{prepared_original_batch, prepared_batch_method};
        let batch = prepared_original_batch(vec![("P.java", r#"
            class P {
                static class Derived extends java.nio.charset.IllegalCharsetNameException {
                    Derived(String name) { super(name); }
                    @Override public String getCharsetName() { return "override"; }
                }
                static class Child extends Derived { Child() { super(null); } }
                static Child run() { return new Child(); }
            }
        "#)]);
        let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
        let declaring_name = ctx.source_symbols.source_type_name("P.Derived");
        let declaring = find_context_type_decl_by_erased_name(ctx, declaring_name).unwrap();
        for requested in ["P.Derived", "P.Child"] {
            let owner = find_context_type_decl_by_erased_name(
                ctx, ctx.source_symbols.source_type_name(requested),
            ).expect("actual owned SOURCE ICNE descendant");
            let result = prepare_current_contract(owner, ctx);
            let Err(reason) = result else {
                panic!("a known SOURCE getter cannot disappear through a native envelope: {requested}");
            };
            assert!(reason.contains("getCharsetName override requires implementation repair"), "{reason}");
            assert!(reason.contains("checked native getter endpoint missing"), "{reason}");
            assert!(reason.contains(&format!("declaring SOURCE owner {}", declaring.name)), "{reason}");
            assert!(declaring.members.iter().any(|member| matches!(member,
                Member::Method(method) if method.name == "getCharsetName" && method.body.is_some())),
                "the unsupported declaration stays in the SOURCE audit");
        }
    }

    #[test]
    fn native_icne_source_text_contract_preserves_ordinary_slots_and_vetoes_stale_or_replaced_inputs() {
        use crate::facts::{ExternalApiEffectFact, ExternalApiRole, FactProvenance,
            NullabilityState, ReceiverMutabilityFact};
        use crate::lower::native_path_original_contracts::{prepared_original_batch, prepared_batch_method};
        let batch = prepared_original_batch(vec![("P.java", r#"
            class P {
                static class Derived extends java.nio.charset.IllegalCharsetNameException {
                    Derived(String name) { super(name); }
                }
                static Derived run() { return new Derived(null); }
            }
        "#)]);
        let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
        let owner = find_context_type_decl_by_erased_name(
            ctx, ctx.source_symbols.source_type_name("P.Derived"),
        ).expect("actual owned SOURCE ICNE subclass");
        let contract = prepare_current_contract(owner, ctx).expect("ordinary ICNE inherited slots")
            .expect("retained original SOURCE header");
        assert!(contract.selected.iter().all(Option::is_none),
            "all three slots inherit the actual native Throwable bodies");
        assert!(!crate::stdlib::native_exception_message_constructor_is_transparent(
            "java.nio.charset.IllegalCharsetNameException"));
        for native in ["java.nio.charset.IllegalCharsetNameException", "java.lang.IllegalArgumentException",
            "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable"]
        {
            let mut changed = ctx.facts.clone();
            changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: native.into(), rust_type_name: "JavaException".into(),
                reference_identity_method: None, provenance: FactProvenance::UserOverride,
            });
            assert!(!matches!(prepare_current_contract(owner, LowerCtx { facts: &changed, ..ctx }), Ok(Some(_))),
                "same Rust spelling does not preserve the {native} backend");
            for slot in Slot::ALL {
                let mut changed = ctx.facts.clone();
                changed.external_api_effect_facts.push(ExternalApiEffectFact {
                    method_name: slot.java_name().into(), receiver_type: Some(native.into()),
                    arg_count: Some(0), parameter_patterns: None, role: ExternalApiRole::Getter,
                    receiver_mutability: ReceiverMutabilityFact::ReadOnly,
                    return_type: Some(JavaType::String), return_nullability: NullabilityState::MaybeNull,
                    thrown: Vec::new(), provenance: FactProvenance::UserOverride,
                });
                assert!(!matches!(prepare_current_contract(owner, LowerCtx { facts: &changed, ..ctx }), Ok(Some(_))),
                    "replaced {native}.{} is not ordinary native text", slot.java_name());
            }
        }
        let mut changed = owner.clone();
        let ctor = changed.members.iter_mut().find_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor), _ => None,
        }).unwrap();
        ctor.body.as_mut().unwrap().statements.push(Stmt::Return(None));
        assert!(!matches!(prepare_current_contract(&changed, ctx), Ok(Some(_))),
            "changed SOURCE declaration cannot borrow an ordinary native endpoint contract");
    }
}
