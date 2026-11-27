//! Bind only metadata requested by exact selected JVM body plans.
use crate::{
    jvm_cast_helpers::HelperOperation,
    jvm_definition_plan::DefinitionPlan,
    jvm_operation_plan::{Frontier, MetadataPlan},
    original_java_authority::InvocationMode,
};

fn validate_result_helper_abi(mode: InvocationMode, descriptor: &str) -> Result<(), Frontier> {
    if mode != InvocationMode::Static || descriptor != "(Ljava/lang/Object;)Ljava/lang/Object;" {
        return Err(Frontier::new(
            "jvm_result_helper",
            "cast helper must retain its exact static Object-to-Object ABI",
        ));
    }
    Ok(())
}
/// The operation is returned only by the authenticated helper catalog. This
/// mechanical ABI check cannot manufacture helper or original-operator authority.
fn validate_operator_helper_abi(
    mode: InvocationMode,
    descriptor: &str,
    operation: HelperOperation,
) -> Result<(), Frontier> {
    if mode != InvocationMode::Static || descriptor != operation.descriptor() {
        return Err(Frontier::new(
            "jvm_operator_helper",
            "authenticated operator helper requires its exact static typed ABI",
        ));
    }
    match operation {
        HelperOperation::CheckCast => validate_result_helper_abi(mode, descriptor),
        HelperOperation::InstanceOf => Ok(()),
    }
}
/// Shared emission for already authenticated SOURCE and compiler-helper keys.
/// No class lookup by ambient name may replace this actual definition token.
fn owned_definition_binding(binary: &str) -> String {
    let asset = format!("jvm-classes/{}.class", binary.replace('.', "/"));
    format!(
        " let definition = definitions.classes.get({binary:?}).expect(\"compiler definition census\");\n if definition.bytes() != include_bytes!({asset:?}) {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"owned definition bytes\", code: -110 }})); }}\n classes.push(definition.class().clone());\n"
    )
}
/// Only sealed JDK array-literal keys reach this route. Array tokens never
/// stand in for SOURCE definitions or member-owner/allocation capabilities.
fn array_literal_binding(key: &crate::jvm_operation_plan::ClassKey) -> Option<String> {
    let lookup = key.array_literal_lookup_name()?;
    let units = lookup.encode_utf16().collect::<Vec<_>>();
    Some(format!(
        " classes.push(vm.load_class(&{units:?}, false)?);\n if vm.class_name(classes.last().expect(\"just bound array Class\"))? != {units:?} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"selected array class name\", code: -110 }})); }}\n"
    ))
}
/// Definitions are created inside the binder, so callers cannot substitute a
/// same-named class from another loader for a selected SOURCE definition.
pub(crate) fn emit(
    definitions: &DefinitionPlan,
    metadata: &MetadataPlan,
) -> Result<String, Frontier> {
    definitions.expected().plan().validate_unchanged()?;
    let mut out = definitions.emit_metadata_loader();
    out.push_str("\nstruct JvmContext<'world> {\n vm: &'world java2rust_jvm::Jvm,\n _definitions: MetadataDefinitions<'world>,\n classes: Vec<java2rust_jvm::JavaClass<'world>>,\n fields: Vec<java2rust_jvm::Field<'world>>,\n methods: Vec<java2rust_jvm::Method<'world>>,\n constructors: Vec<java2rust_jvm::Constructor<'world>>,\n}\nfn bind_jvm_context<'world>(vm: &'world java2rust_jvm::Jvm) -> java2rust_jvm::Result<'world, JvmContext<'world>> {\n let definitions = define_metadata(vm)?;\n let mut classes = Vec::new();\n");
    for key in metadata.classes() {
        if let Some(binding) = array_literal_binding(key) {
            out.push_str(&binding);
            continue;
        }
        // Compiler helpers are expected definitions, never ambient platform names.
        // Validate before any binary-key lookup or class cache access.
        if let Some(helper) = key.compiler_helper() {
            helper.validate_in(definitions.expected())?;
        }
        if let Some(helper) = key.functional_helper() {
            helper.validate_in(definitions.expected())?;
        }
        let binary = key.binary_name().ok_or_else(|| {
            Frontier::new(
                "jvm_class_binding",
                "non-declared Class requires its exact component/primitive Class recipe",
            )
        })?;
        let units = binary.encode_utf16().collect::<Vec<_>>();
        if key.source_owner().is_some() || key.is_compiler_helper() {
            if !definitions.expected().classes().contains_key(&binary) {
                return Err(Frontier::new(
                    "jvm_class_binding",
                    "owned Class is outside the expected definitions",
                ));
            }
            out.push_str(&owned_definition_binding(&binary));
        } else {
            out.push_str(&format!(
                " classes.push(vm.load_class(&{units:?}, false)?);\n"
            ));
        }
        out.push_str(&format!(" if vm.class_name(classes.last().expect(\"just bound class\"))? != {units:?} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"selected class name\", code: -110 }})); }}\n"));
    }
    out.push_str(" let mut fields = Vec::new();\n");
    for field in metadata.fields() {
        let class = metadata.class_index(field.owner())?;
        let name = field.name().encode_utf16().collect::<Vec<_>>();
        let descriptor = field.descriptor().encode_utf16().collect::<Vec<_>>();
        out.push_str(&format!(" let field = vm.declared_field(&classes[{class}], &{name:?}, &{descriptor:?})?;\n if field.is_static() != {} || field.is_final() != {} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"selected field flags\", code: -110 }})); }}\n fields.push(field);\n", field.is_static(), field.is_final()));
    }
    out.push_str(" let mut methods = Vec::new();\n");
    for method in metadata.methods() {
        if let Some(key)=method.source_reference() {
            key.validate_in(definitions.expected())?;
            if method.name()!=key.name() || method.descriptor()!=key.descriptor() || method.mode()!=InvocationMode::Static
                || method.owner().source_owner()!=Some(key.owner()) || method.owner().binary_name().as_deref()!=Some(key.binary_name()) {
                return Err(Frontier::new("jvm_reference_factory","per-member Source factory binding differs"));
            }
        }
        if let Some(helper) = method.owner().compiler_helper() {
            helper.validate_in(definitions.expected())?;
            let operation = helper.method_operation(method.name(), method.descriptor())?;
            validate_operator_helper_abi(method.mode(), method.descriptor(), operation)?;
        }
        if let Some(helper) = method.owner().functional_helper() {
            helper.validate_in(definitions.expected())?;
            definitions.expected().functional_helpers().validate_member(
                helper, method.name(), method.descriptor(),
            )?;
            if method.mode() != InvocationMode::Static {
                return Err(Frontier::new("jvm_functional_factory", "factory must be static"));
            }
        }
        let class = metadata.class_index(method.owner())?;
        let name = method.name().encode_utf16().collect::<Vec<_>>();
        let descriptor = method.descriptor().encode_utf16().collect::<Vec<_>>();
        method.validate_interface_receipt()?;
        let prepare = if method.mode() == InvocationMode::Interface {
            " let method = method.prepare_public_interface()?;\n"
        } else {
            ""
        };
        out.push_str(&format!(" let method = vm.declared_method(&classes[{class}], &{name:?}, &{descriptor:?})?;\n if method.is_static() != {} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"selected method flags\", code: -110 }})); }}\n{prepare} methods.push(method);\n", method.mode() == InvocationMode::Static));
    }
    out.push_str(" let mut constructors = Vec::new();\n");
    for constructor in metadata.constructors() {
        let class = metadata.class_index(constructor.owner())?;
        let descriptor = constructor.descriptor().encode_utf16().collect::<Vec<_>>();
        out.push_str(&format!(
            " constructors.push(vm.declared_constructor(&classes[{class}], &{descriptor:?})?);\n"
        ));
    }
    out.push_str(" Ok(JvmContext { vm, _definitions: definitions, classes, fields, methods, constructors })\n}\n");
    definitions.expected().plan().validate_unchanged()?;
    Ok(out)
}

#[cfg(test)]
#[path = "jvm_binding_result_completion_tests.rs"]
mod result_completion_tests;

#[cfg(test)]
#[path = "jvm_literal_class_binding_tests.rs"]
mod literal_class_binding_tests;

#[cfg(test)]
#[path = "jvm_binding_type_operation_tests.rs"]
mod type_operation_tests;
