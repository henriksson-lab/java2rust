use super::*;
use crate::facts::{ExternalConstructorFact, ExternalConstructorRustResultFact,
    ExternalCrateTypeMappingFact, FacadeAbiFact, FacadeSlot, ReceiverAbi, ResultAbi, Staticness};

fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
fn ty(name: &str) -> JavaType { crate::parser::parse_type(name) }
fn recipe<'a>(owner: &str, env: &TypeEnv, facts: &'a FactSet)
    -> Option<crate::external_original_reference_provider::Recipe<'a>>
{
    crate::external_original_reference_provider::selected(&ty(owner), env, facts)
}
fn constructor(parameter: JavaType) -> ResolvedConstructor {
    ResolvedConstructor {
        invocation: None, declaring_type: "java.io.FileInputStream".into(),
        rust_name: "new".into(), constructed_type: ty("java.io.FileInputStream"),
        params: vec![crate::java_ir::Param {
            name: "path".into(), source_name: "path".into(), ty: parameter,
            is_varargs: false, binding: None,
        }], arg_coercions: vec![],
    }
}
fn protocol_override(owner: &str, method: &str, arity: usize) -> FacadeAbiFact {
    FacadeAbiFact {
        key: crate::facts::CallableKey::method(owner, method, Staticness::Instance, arity),
        rust_path: "replacement::operation".into(), receiver: ReceiverAbi::BorrowedSelf,
        args: vec![FacadeSlot::Owned; arity], return_slot: FacadeSlot::Owned,
        result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    }
}

#[test]
fn builtin_authority_selects_only_finite_local_fis_provider() {
    assert!(selected("java.io.FileInputStream", &FactSet::default()).is_none());
    let facts = facts();
    for owner in ["FileInputStream", "java.io.FileInputStream"] {
        assert!(selected(owner, &facts).is_some());
        let selected = recipe(owner, &TypeEnv::default(), &facts).unwrap();
        assert!(selected.is_default_native_file_input_stream());
        assert_eq!(selected.physical_owner(), "FileInputStream");
        assert_eq!(selected.operations().sync_original, None);
        assert!(crate::external_original_reference_runtime::factory_path(selected, &facts, false).is_some());
        assert!(crate::external_original_reference_runtime::factory_path(selected, &facts, true).is_none());
        assert!(crate::external_original_reference_runtime::inventory(&facts).iter()
            .any(|entry| entry.is_default_native_file_input_stream()));
        assert!(!crate::external_original_reference_runtime::inventory_for_emission(&facts, false).iter()
            .any(|entry| entry.is_default_native_file_input_stream()), "platform owner must not be emitted into a domain lacking its runtime");
    }
    for owner in ["q.FileInputStream", "InputStream", "java.io.InputStream", "FileDescriptor"] {
        assert!(selected(owner, &facts).is_none(), "{owner}");
    }
    let mut no_authority = facts.clone();
    no_authority.external_constructor_rust_result_facts.retain(|row|
        !matches!(row.type_name.as_str(), "FileInputStream" | "java.io.FileInputStream"));
    assert!(selected("java.io.FileInputStream", &no_authority).is_none());
}

#[test]
fn source_type_binders_and_foreign_aliases_cannot_borrow_native_fis_authority() {
    let facts = facts();
    for binder in ["FileInputStream", "java"] {
        let mut env = TypeEnv::default();
        env.insert_type_param_declaration(binder, None);
        let owner = if binder == "java" { "java.io.FileInputStream" } else { binder };
        assert!(recipe(owner, &env, &facts).is_none(), "{binder}");
    }
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("FileInputStream", "q.FileInputStream");
    assert!(recipe("FileInputStream", &env, &facts).is_none());
    let parsed = crate::parser::parse_java_source("class FileInputStream {}");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let mut source_facts = facts.clone();
    source_facts.extend_from(resolved.facts);
    assert!(recipe("FileInputStream", &TypeEnv::default(), &source_facts).is_none());
    assert!(recipe("java.io.FileInputStream", &TypeEnv::default(), &source_facts).is_some(),
        "an unrelated default-package SOURCE same-leaf does not replace the qualified JDK owner");

    // Use the ordinary preparation duplicate-owner normalization to publish
    // an exact qualified SOURCE owner, rather than inventing a ParsedSource row.
    let native_source = "package java.io; class FileInputStream {}";
    let peer_source = "package q; class FileInputStream {}";
    let mut native = crate::parser::parse_java_source(native_source);
    let mut peer = crate::parser::parse_java_source(peer_source);
    let _receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut native.program, native_source), (&mut peer.program, peer_source)]).unwrap();
    crate::prepare_program_after_parse(&mut native.program, native_source);
    crate::prepare_program_after_parse(&mut peer.program, peer_source);
    crate::qualify_duplicate_program_type_names(&mut [&mut native.program, &mut peer.program]);
    assert_eq!(native.program.types[0].name, "java.io.FileInputStream");
    let resolved = crate::resolve::resolve_program(&native.program, native.diagnostics);
    assert!(resolved.facts.type_capability_overrides.iter().any(|row|
        row.provenance == FactProvenance::ParsedSource && row.type_name == "java.io.FileInputStream"),
        "the actual resolver must retain the exact qualified SOURCE owner");
    let mut qualified_source_facts = facts;
    qualified_source_facts.extend_from(resolved.facts);
    assert!(recipe("java.io.FileInputStream", &TypeEnv::default(), &qualified_source_facts).is_none());
}

#[test]
fn selected_constructor_requires_string_or_native_file_overload_not_patharg_or_arity() {
    let facts = facts();
    let fis = ty("java.io.FileInputStream");
    let mut env = TypeEnv::default();
    for (name, parameter) in [("text", JavaType::String), ("file", ty("java.io.File"))] {
        env.insert_local(name, parameter.clone());
        let argument = crate::parser::parse_expr(name);
        assert!(selected_constructor(&fis, None, &[argument.clone()], &env, &facts));
        assert!(selected_constructor(&fis, Some(&constructor(parameter)), &[argument], &env, &facts));
    }
    for (name, parameter) in [("path", ty("java.nio.file.Path")), ("uri", ty("java.net.URI")),
                              ("descriptor", ty("java.io.FileDescriptor")), ("number", ty("int"))] {
        env.insert_local(name, parameter);
        assert!(!selected_constructor(&fis, None, &[crate::parser::parse_expr(name)], &env, &facts), "{name}");
    }
    for arguments in [vec![], vec![crate::parser::parse_expr("null")],
                      vec![crate::parser::parse_expr("text"), crate::parser::parse_expr("text")]] {
        assert!(!selected_constructor(&fis, None, &arguments, &env, &facts), "{arguments:?}");
    }
    for argument in ["(String)null", "(java.io.File)null"] {
        assert!(selected_constructor(&fis, None, &[crate::parser::parse_expr(argument)], &env, &facts), "typed null selects the overload; runtime owns NPE: {argument}");
    }
    let arguments = [crate::parser::parse_expr("text")];
    for parameter in [ty("java.nio.file.Path"), ty("java.net.URI"), ty("java.io.FileDescriptor")] {
        assert!(!selected_constructor(&fis, Some(&constructor(parameter)), &arguments, &env, &facts));
    }
    let mut varargs = constructor(JavaType::String); varargs.params[0].is_varargs = true;
    assert!(!selected_constructor(&fis, Some(&varargs), &arguments, &env, &facts));
    let mut foreign = constructor(JavaType::String); foreign.declaring_type = "q.FileInputStream".into();
    assert!(!selected_constructor(&fis, Some(&foreign), &arguments, &env, &facts));
}

#[test]
fn replacement_runtime_mapping_and_constructor_contracts_veto_fis_provider() {
    let facts = facts();
    for owner in ["FileInputStream", "java.io.FileInputStream", "InputStream", "java.io.InputStream"] {
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "OtherStream".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(selected("java.io.FileInputStream", &replaced).is_none(), "mapping {owner}");
    }
    for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack, FactProvenance::ParsedSource] {
        let mut replaced = facts.clone();
        replaced.external_constructor_facts.push(ExternalConstructorFact {
            type_name: "java.io.FileInputStream".into(), arg_types: vec![JavaType::String], provenance,
        });
        assert!(selected("java.io.FileInputStream", &replaced).is_none(), "constructor {provenance:?}");
    }
    for (returns_result, provenance) in [(false, FactProvenance::BuiltinExternalModel),
                                       (true, FactProvenance::UserOverride)] {
        let mut replaced = facts.clone();
        replaced.external_constructor_rust_result_facts.retain(|row|
            !matches!(row.type_name.as_str(), "FileInputStream" | "java.io.FileInputStream"));
        replaced.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact {
            type_name: "java.io.FileInputStream".into(), arg_count: 1, returns_result, provenance,
        });
        assert!(selected("java.io.FileInputStream", &replaced).is_none());
    }
}

#[test]
fn current_object_and_stream_protocol_overrides_veto_complete_provider() {
    let facts = facts();
    for owner in ["FileInputStream", "java.io.FileInputStream", "InputStream", "java.io.InputStream", "Object", "java.lang.Object"] {
        for (method, arity) in [("getClass", 0), ("toString", 0), ("hashCode", 0), ("equals", 1)] {
            let mut replaced = facts.clone();
            replaced.facade_abi_facts.push(protocol_override(owner, method, arity));
            assert!(selected("java.io.FileInputStream", &replaced).is_none(), "{owner}.{method}");
        }
    }
}

#[test]
fn selected_fis_header_is_cloneable_noncopy_and_has_no_extra_payload_wrapper() {
    let facts = facts();
    let fis = ty("java.io.FileInputStream");
    let effective = EffectiveFacts::new(&facts);
    assert!(effective.is_clone_type(&fis));
    assert!(!effective.is_copy_type(&fis));
    assert!(effective.native_shared_reference_carrier(&fis), "the selected local owner's clone retains its stream state");
    let mut shape = crate::slot_shape::RustSlotShape::for_storage(fis);
    shape.ownership = crate::slot_shape::OwnershipShape::Owned;
    assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)), "FileInputStream");
    assert!(effective.native_file_input_stream_reference_carrier(&shape.java_ty));
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)),
        "FileInputStream", "the intrinsic local owner already retains its shared mutable stream state");
    shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
    assert!(effective.native_file_input_stream_reference_carrier(&shape.java_ty));
    assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)),
        "Option<FileInputStream>");
    shape.java_ty = shape.optional_element_type().unwrap();
    shape.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let loan = crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts);
    assert!(matches!(&loan, crate::rust_ir::RustType::Ref { inner, .. }
        if inner.as_ref() == &crate::rust_ir::RustType::Named("FileInputStream".into())),
        "a carrier loan borrows the complete native owner: {loan:?}");
}

#[test]
fn emitted_finite_base_registries_satisfy_the_strict_shared_support_merger() {
    use std::io::Write;
    let registry = crate::external_original_reference_runtime::registries(&facts(), true);
    let wrap = |entries: &str| format!(
        "fn probe() {{\n    // java2rust: additive-registry-begin fis\n{entries}\n    // java2rust: additive-registry-end fis\n}}\n"
    );
    let variants = [registry.local_header, registry.identity, registry.optional_identity,
        registry.clone, registry.class, registry.text, registry.checked_text, registry.equals, registry.hash]
        .into_iter().map(|entries| [wrap(&entries), wrap("")]).collect::<Vec<_>>();
    let script = r#"
import importlib.util,json,sys
from pathlib import Path
root=Path(sys.argv[1]);sys.path.insert(0,str(root))
spec=importlib.util.spec_from_file_location('actual_shared_support_merger',root/'merge-shared-support-facades.py')
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
for variants in json.load(sys.stdin):
    merged=module.merge_additive_runtime_registries(variants)
    assert merged and 'downcast_ref::<InputStream>()' in merged
    assert 'java_file_input_stream_original()' in merged
    assert '__JAVA_RUNTIME_REGISTRY__' not in merged
"#;
    let mut child = std::process::Command::new("python3").arg("-c").arg(script)
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts"))
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped()).spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(&serde_json::to_vec(&variants).unwrap()).unwrap();drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}
