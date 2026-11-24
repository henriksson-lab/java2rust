//! Bind only metadata requested by exact selected JVM body plans.
use crate::{
    jvm_definition_plan::DefinitionPlan,
    jvm_operation_plan::{Frontier, MetadataPlan},
    original_java_authority::InvocationMode,
};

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
        let binary = key.binary_name().ok_or_else(|| {
            Frontier::new(
                "jvm_class_binding",
                "non-declared Class requires its exact component/primitive Class recipe",
            )
        })?;
        let units = binary.encode_utf16().collect::<Vec<_>>();
        if key.source_owner().is_some() {
            if !definitions.expected().classes().contains_key(&binary) {
                return Err(Frontier::new(
                    "jvm_class_binding",
                    "SOURCE Class is outside the expected definitions",
                ));
            }
            let asset = format!("jvm-classes/{}.class", binary.replace('.', "/"));
            out.push_str(&format!(" let definition = definitions.classes.get({binary:?}).expect(\"compiler definition census\");\n if definition.bytes() != include_bytes!({asset:?}) {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"SOURCE definition bytes\", code: -110 }})); }}\n classes.push(definition.class().clone());\n"));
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
        let class = metadata.class_index(method.owner())?;
        let name = method.name().encode_utf16().collect::<Vec<_>>();
        let descriptor = method.descriptor().encode_utf16().collect::<Vec<_>>();
        if method.mode() == InvocationMode::Interface {
            return Err(Frontier::new(
                "jvm_interface_callsite",
                "interface invocation requires a noninitializing JVM callsite",
            ));
        }
        out.push_str(&format!(" let method = vm.declared_method(&classes[{class}], &{name:?}, &{descriptor:?})?;\n if method.is_static() != {} {{ return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"selected method flags\", code: -110 }})); }}\n methods.push(method);\n", method.mode() == InvocationMode::Static));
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
