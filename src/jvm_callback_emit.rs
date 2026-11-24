//! Callback ABI dispatch for explicitly selected, separately proved body plans.
use crate::{
    java_ir::{JavaType, PrimitiveType},
    jvm_operation_plan::{self, BodyFragment, BodyPlan, Frontier, MetadataPlan},
};
use std::collections::BTreeSet;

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
        let is_static = match body.fragment() {
            BodyFragment::Method(method) => {
                method.modifiers.contains(&crate::java_ir::Modifier::Static)
            }
            BodyFragment::FieldRhs { field, .. } => {
                field.modifiers.contains(&crate::java_ir::Modifier::Static)
            }
            BodyFragment::StaticBlock { .. } => true,
            _ => false,
        };
        out.push_str(&format!(" {id} => {{\n if slots.len() != {} || frame.receiver.is_some() == {is_static} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"callback arity/receiver\", code: -111 }})); }}\n",body.parameters().len()));
        let mut args = vec!["self".to_owned()];
        if !is_static {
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

fn caller_sites(
    expected: &crate::jvm_source_scaffold::ExpectedDefinitionClosure,
    callbacks: &[(u32, &BodyPlan<'_>)],
) -> Result<Vec<crate::jvm_class_metadata::CallbackCallSite>, Frontier> {
    use crate::{
        java_ir::{Member, TypeDecl},
        jvm_source_scaffold::CallbackKind,
    };
    expected.plan().validate_unchanged()?;
    let parsed = expected
        .plan()
        .original_units()
        .iter()
        .map(|unit| crate::parser::parse_java_source(unit.source()))
        .collect::<Vec<_>>();
    let mut owners = Vec::new();
    fn collect<'a>(
        types: &'a [TypeDecl],
        owners: &mut Vec<(
            &'a crate::original_java_authority::OriginalDeclarationId,
            &'a str,
        )>,
    ) {
        for owner in types {
            if let Some(names) = &owner.source_names
                && let Some(origin) = &names.original_declaration
            {
                owners.push((origin, &names.binary));
            }
            for member in &owner.members {
                if let Member::Type(child) = member {
                    collect(std::slice::from_ref(child), owners);
                }
            }
        }
    }
    for unit in &parsed {
        if unit.diagnostics.has_errors() {
            return Err(Frontier::new(
                "jvm_callback_manifest",
                "original owner parse failed",
            ));
        }
        collect(&unit.program.types, &mut owners);
    }
    let mut selected = BTreeSet::new();
    for (id, body) in callbacks {
        let mut manifests = expected
            .plan()
            .callbacks()
            .iter()
            .filter(|site| site.id() == *id);
        let manifest = manifests.next().ok_or_else(|| {
            Frontier::new(
                "jvm_callback_manifest",
                "selected callback absent from original scaffold",
            )
        })?;
        let origin = body
            .owner()
            .source_names
            .as_ref()
            .and_then(|n| n.original_declaration.as_ref());
        if manifests.next().is_some() || origin != Some(manifest.owner()) || !selected.insert(*id) {
            return Err(Frontier::new(
                "jvm_callback_manifest",
                "callback body/owner/manifest mismatch",
            ));
        }
    }
    let mut result = BTreeSet::new();
    let mut covered = BTreeSet::new();
    let mut constructor_callers =
        std::collections::BTreeMap::<u32, BTreeSet<(String, String)>>::new();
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
            let manifest = expected
                .plan()
                .callbacks()
                .iter()
                .find(|site| site.id() == id)
                .ok_or_else(|| {
                    Frontier::new(
                        "jvm_callback_manifest",
                        "compiled call has no original callback",
                    )
                })?;
            let mut matching = owners
                .iter()
                .filter(|(origin, _)| *origin == manifest.owner());
            let (_, owner_binary) = matching.next().ok_or_else(|| {
                Frontier::new("jvm_callback_owner", "original callback owner absent")
            })?;
            if matching.next().is_some() || *owner_binary != call.caller_binary() {
                return Err(Frontier::new(
                    "jvm_callback_owner",
                    "compiled call belongs to another original owner",
                ));
            }
            if let Some((_, body)) = callbacks.iter().find(|(selected, _)| *selected == id) {
                let same_declaration = matches!(body.context(),
                    crate::original_java_authority::OriginalExecutableContext::NamedCallable(original)
                    if manifest.declaration()==Some(original));
                let constructor_body = matches!(
                    body.fragment(),
                    BodyFragment::ConstructorStatements { .. }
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
                        CallbackKind::ConstructorStatements,
                        BodyFragment::ConstructorStatements { .. },
                    )
                    | (
                        CallbackKind::ConstructorFinalRhs,
                        BodyFragment::ConstructorFinalRhs { .. },
                    ) => {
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
                    (
                        CallbackKind::InitializerStatements,
                        BodyFragment::InitializerStatements { .. },
                    ) => call.method_name() == "<init>",
                    (
                        CallbackKind::ConstructorFinalRhs,
                        BodyFragment::InitializerFinalRhs { .. },
                    ) => call.method_name() == "<init>",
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
                    constructor_callers.entry(id).or_default().insert((
                        call.method_name().to_owned(),
                        call.method_descriptor().to_owned(),
                    ));
                }
                covered.insert(id);
                result.insert(call);
            }
        }
    }
    if constructor_callers
        .values()
        .any(|callers| callers.len() != 1)
    {
        return Err(Frontier::new(
            "jvm_callback_constructor_abi",
            "one original constructor body ID appears in multiple physical caller methods",
        ));
    }
    if covered != selected {
        return Err(Frontier::new(
            "jvm_callback_coverage",
            "selected callback has no authenticated compiled callsite",
        ));
    }
    expected.plan().validate_unchanged()?;
    Ok(result.into_iter().collect())
}
