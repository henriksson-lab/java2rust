use crate::call_plan::NativeCollectionMethod;
use crate::facts::FactSet;
use crate::java_ir::JavaType;
use crate::original_java_authority::{
    InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};

/// The erased formal belongs to the exact default Java Map operation.
pub(crate) fn selected(
    original: &PreparedOriginalMethodSelection,
    facts: &FactSet,
) -> Option<NativeCollectionMethod> {
    let owner = original.target_binary_owner();
    if !matches!(owner, "java.util.Map" | "java.util.HashMap")
        || original.target_module() != "java.base"
        || original.target_origin() != "CLASS"
        || original.argument_descriptors().len() != 1
        || original.declared_varargs()
        || !matches!(
            original.invocation_mode(),
            InvocationMode::Virtual | InvocationMode::Interface
        )
        || original.receiver_role() != ReceiverRole::Expression
        || !crate::native_operation_backend::default_owner(owner, facts)
        || !crate::native_operation_backend::default_member(
            owner,
            original.java_name(),
            1,
            &[JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            }],
            facts,
        )
    {
        return None;
    }
    match (original.java_name(), original.declared_erasure_descriptor()) {
        ("get", "(Ljava/lang/Object;)Ljava/lang/Object;") => Some(NativeCollectionMethod::MapGet),
        ("remove", "(Ljava/lang/Object;)Ljava/lang/Object;") => Some(NativeCollectionMethod::MapRemove),
        ("containsKey", "(Ljava/lang/Object;)Z") => Some(NativeCollectionMethod::MapContainsKey),
        _ => None,
    }
}
