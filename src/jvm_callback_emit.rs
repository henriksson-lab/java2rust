//! Callback ABI dispatch for explicitly selected, separately proved body plans.
use crate::{
    java_ir::{JavaType, PrimitiveType},
    jvm_operation_plan::{self, BodyFragment, BodyPlan, Frontier, MetadataPlan},
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn emit(
    metadata: &MetadataPlan,
    callbacks: &[(u32, &BodyPlan<'_>)],
    expected: &crate::jvm_source_scaffold::ExpectedDefinitionClosure,
) -> Result<String, Frontier> {
    if callbacks.is_empty() {
        return Err(Frontier::new(
            "jvm_callback_closure",
            "no selected algorithms",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut out = String::from(
        "\nimpl<'world> java2rust_jvm::CallbackHandler for JvmContext<'world> {\n fn invoke<'call>(&'call self, mut frame: java2rust_jvm::CallbackFrame<'call>) -> java2rust_jvm::Result<'call, Option<java2rust_jvm::JavaRef<'call>>> {\n let slots = frame.slots.take().ok_or(java2rust_jvm::Error::Host(java2rust_jvm::HostError { operation: \"callback slots\", code: -111 }))?;\n match frame.operation {\n",
    );
    for (ordinal, (id, body)) in callbacks.iter().enumerate() {
        if *id > i32::MAX as u32
            || !seen.insert(*id)
            || !body.matches_current()
            || !body.frontiers().is_empty()
        {
            return Err(Frontier::new(
                "jvm_callback_closure",
                "duplicate, stale or unproved callback",
            ));
        }
        let requires_receiver = body.receiver_frame().requires_receiver();
        out.push_str(&format!(" {id} => {{\n if slots.len() != {} || frame.receiver.is_some() != {requires_receiver} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"callback arity/receiver\", code: -111 }})); }}\n",body.parameters().len()));
        let mut args = vec!["self".to_owned()];
        if requires_receiver {
            args.push("frame.receiver".into());
        }
        for (index, param) in body.parameters().iter().enumerate() {
            let name = format!("argument_{index}");
            if let Some(codec) = jvm_operation_plan::abi_codec(&param.ty, false)? {
                let method = metadata.method_index(&jvm_operation_plan::codec_member(codec))?;
                let (extract, char_value) = match param.ty {
                    JavaType::Primitive(PrimitiveType::Int) => ("into_int", false),
                    JavaType::Primitive(PrimitiveType::Boolean) => ("into_boolean", false),
                    JavaType::Primitive(PrimitiveType::Char) => ("into_char", true),
                    _ => {
                        return Err(Frontier::new(
                            "jvm_callback_codec",
                            "unsupported scalar callback parameter",
                        ));
                    }
                };
                let value = format!(
                    "self.methods[{method}].invoke_virtual(slots[{index}].as_ref(), &[])?.{extract}()?"
                );
                out.push_str(&format!(
                    " let {name} = {};\n",
                    if char_value {
                        format!("JavaCodeUnit::from_u16({value})")
                    } else {
                        value
                    }
                ));
            } else {
                out.push_str(&format!(" let {name} = slots[{index}].clone();\n"));
            }
            args.push(name);
        }
        out.push_str(&format!(
            " let value = __jvm_body_{ordinal}({})?;\n",
            args.join(", ")
        ));
        if let Some(codec) = jvm_operation_plan::abi_codec(body.result_type(), true)? {
            let method = metadata.method_index(&jvm_operation_plan::codec_member(codec))?;
            let argument = match body.result_type() {
                JavaType::Primitive(PrimitiveType::Int) => {
                    "java2rust_jvm::JavaArgument::Int(value)"
                }
                JavaType::Primitive(PrimitiveType::Boolean) => {
                    "java2rust_jvm::JavaArgument::Boolean(value)"
                }
                JavaType::Primitive(PrimitiveType::Char) => {
                    "java2rust_jvm::JavaArgument::Char(value.as_u16())"
                }
                _ => {
                    return Err(Frontier::new(
                        "jvm_callback_codec",
                        "unsupported scalar callback result",
                    ));
                }
            };
            out.push_str(&format!(
                " self.methods[{method}].invoke_static(&[{argument}])?.into_reference()\n"
            ));
        } else if matches!(body.result_type(), JavaType::Void) {
            out.push_str(" let () = value;\n Ok(None)\n");
        } else {
            out.push_str(" Ok(value)\n");
        }
        out.push_str(" },\n");
    }
    out.push_str(" _ => Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError { operation: \"unbound callback\", code: -112 })),\n }\n }\n}\n");
    // Actual wrapper Class/method/descriptor/BCI, not a supplied caller name,
    // authorizes entry. Unselected callbacks remain explicitly unavailable.
    let bridge = expected.plan().bridge_binary_name();
    out.push_str(&format!("\nfn with_selected_jvm_callbacks<'world, T>(vm: &'world java2rust_jvm::Jvm, run: impl FnOnce(&JvmContext<'world>) -> java2rust_jvm::Result<'world, T>) -> java2rust_jvm::Result<'world, T> {{\n let context = bind_jvm_context(vm)?;\n let bridge = context._definitions.classes.get({bridge:?}).expect(\"compiler bridge census\");\n let permits = vec![\n"));
    for site in caller_sites(expected, callbacks)? {
        let owner = site.caller_binary();
        let method = site.method_name().encode_utf16().collect::<Vec<_>>();
        let descriptor = site.method_descriptor().encode_utf16().collect::<Vec<_>>();
        let bci = i32::try_from(site.bci()).map_err(|_| {
            Frontier::new(
                "jvm_callback_bci",
                "callback bytecode index exceeds JNI lane",
            )
        })?;
        out.push_str(&format!(" java2rust_jvm::CallbackPermit::new({}, context._definitions.classes.get({owner:?}).expect(\"compiler caller definition\"), &{method:?}, &{descriptor:?}, {bci})?,\n",site.callback_id()));
    }
    out.push_str(" ];\n vm.with_authenticated_callbacks(bridge, &permits, &context, |_| run(&context))?\n}\n");
    Ok(out)
}

/// Metadata-only caller tuples, bound later to the SAME expected Class bytes.
pub(crate) type CallerTuple = crate::jvm_class_metadata::CallbackCallSite;

struct CallerRow<'e> {
    site: &'e crate::jvm_source_scaffold::CallbackSite,
    observed: Vec<CallerTuple>,
    error: Option<Frontier>,
    owner_error: Option<Frontier>,
}
/// One complete expected-definition/manifest join. No body readiness is needed
/// to inspect callers; successful tuples alone grant no SOURCE execution.
pub(crate) struct CallerSiteCensus<'e> {
    rows: BTreeMap<u32, CallerRow<'e>>,
}
#[derive(Debug)]
struct ManifestCallerRule {
    binary: String,
    method: String,
    one_constructor: bool,
}
fn original_owners<'a>(
    types: &'a [crate::java_ir::TypeDecl],
    id: &crate::original_java_authority::OriginalDeclarationId,
    out: &mut Vec<&'a crate::java_ir::TypeDecl>,
) {
    for owner in types {
        if owner
            .source_names
            .as_ref()
            .and_then(|n| n.original_declaration.as_ref())
            == Some(id)
        {
            out.push(owner);
        }
        for member in &owner.members {
            if let crate::java_ir::Member::Type(child) = member {
                original_owners(std::slice::from_ref(child), id, out);
            }
        }
    }
}
fn manifest_rule(
    site: &crate::jvm_source_scaffold::CallbackSite,
    unit: &crate::jvm_source_scaffold::SourceUnit,
    parsed: &crate::parser::ParsedProgram,
) -> Result<ManifestCallerRule, Frontier> {
    use crate::{
        java_ir::{Member, Modifier},
        jvm_source_scaffold::CallbackKind,
        original_java_authority::OriginalExecutableContext,
    };
    let fail = |detail| Frontier::new("jvm_callback_manifest", detail);
    if site.source() != unit.path() || site.owner().original_source_arc().as_ref() != unit.source()
    {
        return Err(fail("callback owner/unit source mismatch"));
    }
    let mut owners = Vec::new();
    original_owners(&parsed.program.types, site.owner(), &mut owners);
    let [owner] = owners.as_slice() else {
        return Err(Frontier::new(
            "jvm_callback_owner",
            "original callback owner absent or ambiguous",
        ));
    };
    let binary = owner
        .source_names
        .as_ref()
        .ok_or_else(|| fail("original callback has no source names"))?
        .binary
        .clone();
    let mut one_constructor = false;
    let method = match site.kind() {
        CallbackKind::MethodBody => {
            let id = site
                .declaration()
                .filter(|id| id.is_direct_method_of(site.owner()))
                .ok_or_else(|| fail("method callback has no direct original declaration"))?;
            let mut members = owner.members.iter().filter_map(|m| match m {
                Member::Method(method)
                    if method.original_type_context.as_ref().and_then(|index| {
                        index.named_declaration_at(method.span, "method_declaration")
                    }) == Some(id) =>
                {
                    Some(method)
                }
                _ => None,
            });
            let method = members
                .next()
                .ok_or_else(|| fail("method callback declaration absent"))?;
            if members.next().is_some() {
                return Err(fail("method callback declaration ambiguous"));
            }
            method.name.clone()
        }
        CallbackKind::FieldInitializerRhs => {
            let id = site
                .declaration()
                .filter(|id| id.is_direct_field_of(site.owner()))
                .ok_or_else(|| fail("field callback has no direct original declaration"))?;
            let mut fields = owner.members.iter().filter_map(|m| match m {
                Member::Field(field)
                    if field
                        .original_type_use
                        .as_ref()
                        .map(|origin| origin.declaration())
                        == Some(id) =>
                {
                    Some(field)
                }
                _ => None,
            });
            let field = fields
                .next()
                .ok_or_else(|| fail("field callback declaration absent"))?;
            if fields.next().is_some() {
                return Err(fail("field callback declaration ambiguous"));
            }
            if field.modifiers.contains(&Modifier::Static) {
                "<clinit>"
            } else {
                "<init>"
            }
            .into()
        }
        CallbackKind::ConstructorStatements
        | CallbackKind::ConstructorFinalRhs
        | CallbackKind::ConstructorArgument
            if site.declaration().is_some() =>
        {
            let id = site
                .declaration()
                .filter(|id| id.is_direct_constructor_of(site.owner()))
                .ok_or_else(|| fail("constructor callback has no direct original declaration"))?;
            let mut constructors = owner.members.iter().filter_map(|m| match m {
                Member::Constructor(ctor)
                    if ctor.original_type_context.as_ref().and_then(|index| {
                        index.named_declaration_at(ctor.span, "constructor_declaration")
                    }) == Some(id) =>
                {
                    Some(ctor)
                }
                _ => None,
            });
            if constructors.next().is_none() || constructors.next().is_some() {
                return Err(fail("constructor callback declaration absent or ambiguous"));
            }
            one_constructor = true;
            "<init>".into()
        }
        CallbackKind::InitializerStatements | CallbackKind::ConstructorFinalRhs => {
            if site.declaration().is_some() {
                return Err(fail("initializer callback has named declaration"));
            }
            let range = site.original_range();
            let mut contexts = parsed
                .original_syntax
                .executable_contexts()
                .iter()
                .filter_map(|context| match context {
                    OriginalExecutableContext::InitializerBlock {
                        owner,
                        span,
                        is_static,
                        ..
                    } if owner == site.owner()
                        && span.start() <= range.start
                        && range.end <= span.end() =>
                    {
                        Some(*is_static)
                    }
                    _ => None,
                });
            let is_static = contexts
                .next()
                .ok_or_else(|| fail("initializer callback lexical context absent"))?;
            if contexts.next().is_some()
                || is_static && site.kind() == CallbackKind::ConstructorFinalRhs
            {
                return Err(fail("initializer callback lexical context/kind ambiguous"));
            }
            if is_static { "<clinit>" } else { "<init>" }.into()
        }
        _ => return Err(fail("callback kind/declaration combination unsupported")),
    };
    Ok(ManifestCallerRule {
        binary,
        method,
        one_constructor,
    })
}
fn validate_manifest_calls(
    rule: &ManifestCallerRule,
    calls: &[CallerTuple],
) -> Result<(), Frontier> {
    if calls.is_empty() {
        return Err(Frontier::new(
            "jvm_callback_coverage",
            "original callback has no authenticated compiled callsite",
        ));
    }
    let mut constructors = BTreeSet::new();
    for call in calls {
        if call.caller_binary() != rule.binary {
            return Err(Frontier::new(
                "jvm_callback_owner",
                "compiled call belongs to another original owner",
            ));
        }
        if call.method_name() != rule.method {
            return Err(Frontier::new(
                "jvm_callback_method",
                format!(
                    "compiled wrapper {}{} differs from original callback kind/declaration",
                    call.method_name(),
                    call.method_descriptor()
                ),
            ));
        }
        if rule.one_constructor {
            constructors.insert((call.method_name(), call.method_descriptor()));
        }
    }
    if rule.one_constructor && constructors.len() != 1 {
        return Err(Frontier::new(
            "jvm_callback_constructor_abi",
            "one original constructor body ID appears in multiple physical caller methods",
        ));
    }
    Ok(())
}
impl<'e> CallerSiteCensus<'e> {
    pub(crate) fn build(
        expected: &'e crate::jvm_source_scaffold::ExpectedDefinitionClosure,
    ) -> Result<Self, Frontier> {
        expected.plan().validate_unchanged()?;
        let mut parsed = BTreeMap::new();
        for unit in expected.plan().original_units() {
            let raw = crate::parser::parse_java_source(unit.source());
            if raw.diagnostics.has_errors() {
                return Err(Frontier::new(
                    "jvm_callback_manifest",
                    "original owner parse failed",
                ));
            }
            if parsed.insert(unit.path(), (unit, raw)).is_some() {
                return Err(Frontier::new(
                    "jvm_callback_manifest",
                    "duplicate original source unit",
                ));
            }
        }
        let mut sites = BTreeMap::new();
        let mut calls: BTreeMap<u32, BTreeSet<CallerTuple>> = BTreeMap::new();
        for site in expected.plan().callbacks() {
            if sites.insert(site.id(), site).is_some() {
                return Err(Frontier::new(
                    "jvm_callback_manifest",
                    "duplicate original callback ID",
                ));
            }
            calls.insert(site.id(), BTreeSet::new());
        }
        // Parse Code once per actual expected class. Malformed shared bytecode,
        // mismatched definition identity or an unknown ID is a global failure.
        for (binary, bytes) in expected.classes() {
            let class = crate::jvm_class_metadata::parse(bytes)?;
            if class.binary_name() != binary {
                return Err(Frontier::new(
                    "jvm_callback_definition",
                    "compiled caller binary mismatch",
                ));
            }
            for call in class.callback_call_sites(
                expected.plan().bridge_binary_name(),
                expected.plan().bridge_method_descriptor(),
            )? {
                let id = u32::try_from(call.callback_id()).map_err(|_| {
                    Frontier::new("jvm_callback_manifest", "negative compiled callback ID")
                })?;
                if let Some(original) = calls.get_mut(&id) {
                    original.insert(call);
                } else {
                    // A separate sealed catalog owns functional dispatch IDs.
                    // These are not original declaration/callsite IDs.
                    let mut matching = expected.functional_helpers().methods().into_iter()
                        .filter(|method| method.body_operation() == id);
                    let functional = matching.next().ok_or_else(|| Frontier::new(
                        "jvm_callback_manifest", "compiled call has no original or functional body"))?;
                    if matching.next().is_some() || !functional.callers().contains(&call) {
                        return Err(Frontier::new("jvm_functional_caller", "functional caller differs from exact factory catalog"));
                    }
                    functional.owner().validate_in(expected)?;
                }
            }
        }
        let rows = sites
            .into_iter()
            .map(|(id, site)| {
                let observed = calls
                    .remove(&id)
                    .expect("initialized complete manifest")
                    .into_iter()
                    .collect::<Vec<_>>();
                let rule = parsed
                    .get(site.source())
                    .ok_or_else(|| {
                        Frontier::new("jvm_callback_manifest", "callback source unit absent")
                    })
                    .and_then(|(unit, parsed)| manifest_rule(site, unit, parsed));
                let mut owners = Vec::new();
                for (_, original) in parsed.values() {
                    original_owners(&original.program.types, site.owner(), &mut owners);
                }
                let owner_error = match owners.as_slice() {
                    [owner]
                        if owner.source_names.as_ref().is_some_and(|names| {
                            observed
                                .iter()
                                .all(|call| call.caller_binary() == names.binary)
                        }) =>
                    {
                        None
                    }
                    [_] => Some(Frontier::new(
                        "jvm_callback_owner",
                        "compiled call belongs to another original owner",
                    )),
                    _ => Some(Frontier::new(
                        "jvm_callback_owner",
                        "original callback owner absent or ambiguous",
                    )),
                };
                let error = owner_error.clone().or_else(|| {
                    rule.and_then(|rule| validate_manifest_calls(&rule, &observed))
                        .err()
                });
                (
                    id,
                    CallerRow {
                        site,
                        observed,
                        error,
                        owner_error,
                    },
                )
            })
            .collect();
        expected.plan().validate_unchanged()?;
        Ok(Self { rows })
    }
    fn row(
        &self,
        site: &crate::jvm_source_scaffold::CallbackSite,
    ) -> Result<&CallerRow<'e>, Frontier> {
        let row = self
            .rows
            .get(&site.id())
            .ok_or_else(|| Frontier::new("jvm_callback_manifest", "callback absent from census"))?;
        if !std::ptr::eq(row.site, site) {
            return Err(Frontier::new(
                "jvm_callback_manifest",
                "callback belongs to another manifest instance",
            ));
        }
        Ok(row)
    }
    pub(crate) fn for_site(
        &self,
        site: &crate::jvm_source_scaffold::CallbackSite,
    ) -> Result<&[CallerTuple], Frontier> {
        let row = self.row(site)?;
        if let Some(error) = &row.error {
            return Err(error.clone());
        }
        Ok(&row.observed)
    }
    /// Diagnostic-only observations on a failed row, never admitted permits.
    pub(crate) fn observed_for_site(
        &self,
        site: &crate::jvm_source_scaffold::CallbackSite,
    ) -> Result<&[CallerTuple], Frontier> {
        Ok(&self.row(site)?.observed)
    }
}

fn validate_selected_body(
    manifest: &crate::jvm_source_scaffold::CallbackSite,
    body: &BodyPlan<'_>,
    calls: &[CallerTuple],
) -> Result<(), Frontier> {
    use crate::jvm_source_scaffold::CallbackKind;
    let id = manifest.id();
    let mut constructor_callers = BTreeSet::new();
    for call in calls {
        let same_declaration = matches!(body.context(),
                    crate::original_java_authority::OriginalExecutableContext::NamedCallable(original)
                    if manifest.declaration()==Some(original));
        let constructor_body = matches!(
            body.fragment(),
            BodyFragment::ConstructorArgument { .. }
                | BodyFragment::ConstructorStatements { .. }
                | BodyFragment::ConstructorFinalRhs { .. }
        );
        let valid_method = match (manifest.kind(), body.fragment()) {
            (CallbackKind::MethodBody, BodyFragment::Method(_)) => {
                same_declaration
                    && manifest
                        .declaration()
                        .is_some_and(|decl| decl.original_name() == call.method_name())
            }
            (
                CallbackKind::ConstructorArgument,
                BodyFragment::ConstructorArgument {
                    chain_kind,
                    argument_index,
                    ..
                },
            ) => {
                same_declaration
                    && call.method_name() == "<init>"
                    && manifest.argument_index() == Some(argument_index)
                    && manifest.chain_kind() == Some(chain_kind)
                    && manifest.action_index().is_none()
                    && body.constructor_argument_conversion().is_some()
                    && manifest.constructor_descriptor() == body.constructor_argument_descriptor()
            }
            (CallbackKind::ConstructorStatements, BodyFragment::ConstructorStatements { .. })
            | (CallbackKind::ConstructorFinalRhs, BodyFragment::ConstructorFinalRhs { .. }) => {
                // The target this/super declaration descriptor is NOT
                // the caller's physical (possibly hidden-argument) ABI.
                // The trusted wrapper's unique ID ties its actual Code
                // descriptor to this exact original body declaration.
                same_declaration && call.method_name() == "<init>"
            }
            (CallbackKind::FieldInitializerRhs, BodyFragment::FieldRhs { field, .. }) => {
                call.method_name()
                    == if field.modifiers.contains(&crate::java_ir::Modifier::Static) {
                        "<clinit>"
                    } else {
                        "<init>"
                    }
            }
            (CallbackKind::InitializerStatements, BodyFragment::StaticBlock { .. }) => {
                call.method_name() == "<clinit>"
            }
            (CallbackKind::InitializerStatements, BodyFragment::InitializerStatements { .. }) => {
                call.method_name() == "<init>"
            }
            (CallbackKind::ConstructorFinalRhs, BodyFragment::InitializerFinalRhs { .. }) => {
                call.method_name() == "<init>"
            }
            _ => false,
        };
        if !valid_method {
            return Err(Frontier::new(
                "jvm_callback_method",
                format!(
                    "callback {id} compiled wrapper {}{} differs from selected original fragment",
                    call.method_name(),
                    call.method_descriptor()
                ),
            ));
        }

        if constructor_body {
            constructor_callers.insert((call.method_name(), call.method_descriptor()));
        }
    }
    if constructor_callers.len() > 1 {
        return Err(Frontier::new(
            "jvm_callback_constructor_abi",
            "one original constructor body ID appears in multiple physical caller methods",
        ));
    }
    Ok(())
}
fn caller_sites(
    expected: &crate::jvm_source_scaffold::ExpectedDefinitionClosure,
    callbacks: &[(u32, &BodyPlan<'_>)],
) -> Result<Vec<CallerTuple>, Frontier> {
    let census = CallerSiteCensus::build(expected)?;
    // Strict emission historically checked original owner association even for
    // unselected compiled calls. Retain that gate; per-ID diagnostic inspection
    // can still report each independent failure through for_site.
    for row in census.rows.values() {
        if !row.observed.is_empty() {
            if let Some(error) = &row.owner_error {
                return Err(error.clone());
            }
        }
    }
    let mut seen = BTreeSet::new();
    let mut result = BTreeSet::new();
    for (id, body) in callbacks {
        if let BodyFragment::LambdaBody { lambda } = body.fragment() {
            let crate::java_ir::Expr::Lambda { origin, .. } = lambda else {
                return Err(Frontier::new("jvm_functional_caller", "functional body is not a lambda"));
            };
            let site = origin.original_site().ok_or_else(|| Frontier::new(
                "jvm_functional_caller", "functional body lost original site"))?;
            let mut matching = expected.functional_helpers().methods().into_iter().filter(|method| {
                method.body_operation() == *id && method.original_site() == site
                    && method.source() == body.unit() && method.context() == body.context()
            });
            let factory = matching.next().ok_or_else(|| Frontier::new(
                "jvm_functional_caller", "functional body has no same-world factory"))?;
            if matching.next().is_some() || !seen.insert(*id) || !body.matches_current()
                || !body.frontiers().is_empty() || body.receiver_frame().requires_receiver()
            {
                return Err(Frontier::new("jvm_functional_caller", "duplicate, stale or unsupported functional body"));
            }
            factory.owner().validate_in(expected)?;
            if factory.callers().is_empty() {
                return Err(Frontier::new("jvm_functional_caller", "functional body has no actual compiled caller"));
            }
            result.extend(factory.callers().iter().cloned());
            continue;
        }
        let row = census.rows.get(id).ok_or_else(|| {
            Frontier::new(
                "jvm_callback_manifest",
                "selected callback absent from original scaffold",
            )
        })?;
        let origin = body
            .owner()
            .source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref());
        if origin != Some(row.site.owner()) || !seen.insert(*id) {
            return Err(Frontier::new(
                "jvm_callback_manifest",
                "callback body/owner/manifest mismatch",
            ));
        }
        let calls = census.for_site(row.site)?;
        validate_selected_body(row.site, body, calls)?;
        result.extend(calls.iter().cloned());
    }
    Ok(result.into_iter().collect())
}
#[cfg(test)]
#[path = "jvm_callback_emit_tests.rs"]
mod tests;
