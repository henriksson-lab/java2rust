use crate::facts::FactSet;
use crate::java_ir::JavaType;
use crate::original_java_authority::{
    InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};

pub(crate) fn selected(original: &PreparedOriginalMethodSelection, facts: &FactSet) -> bool {
    const ARRAYS: &str = "java.util.Arrays";
    original.target_binary_owner() == ARRAYS
        && original.target_module() == "java.base"
        && original.target_origin() == "CLASS"
        && original.java_name() == "sort"
        && original.declared_erasure_descriptor() == "([Ljava/lang/Object;)V"
        && original.invocation_mode() == InvocationMode::Static
        && matches!(
            original.receiver_role(),
            ReceiverRole::None | ReceiverRole::Type
        )
        && original.argument_descriptors().len() == 1
        && !original.declared_varargs()
        && crate::native_operation_backend::default_owner(ARRAYS, facts)
        && crate::native_operation_backend::default_member(
            ARRAYS,
            "sort",
            1,
            &[JavaType::Array(Box::new(JavaType::Named {
                name: "java.lang.Object".into(),
                args: Vec::new(),
            }))],
            facts,
        )
}
