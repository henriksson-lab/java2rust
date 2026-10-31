//! Declaration contracts for source implementations of the platform sequence
//! protocol. Concrete methods remain owned by their real declaring classes.
use crate::{
    facts::FactSet,
    java_ir::{JavaType, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl},
};

pub(crate) fn source_type_implements_native_sequence(
    ty: &TypeDecl,
    program: &Program,
    facts: &FactSet,
) -> bool {
    crate::representation_lowering::implemented_interfaces_for_type(program, ty)
        .iter()
        .any(|name| {
            crate::effective_facts::EffectiveFacts::new(facts)
                .native_sequence_reference_carrier(&crate::parser::parse_hierarchy_type(name))
        })
}

#[derive(Clone, Copy)]
pub(crate) enum NativeSequenceOperation {
    Length,
    Character,
    Slice,
}
impl NativeSequenceOperation {
    pub(crate) fn matches(self, method: &MethodDecl) -> bool {
        if method.modifiers.contains(&Modifier::Static) {
            return false;
        }
        let integer = JavaType::Primitive(PrimitiveType::Int);
        match self {
            Self::Length => {
                method.name == "length" && method.params.is_empty() && method.return_type == integer
            }
            Self::Character => {
                method.name == "charAt"
                    && method.params.len() == 1
                    && method.params[0].ty == integer
                    && method.return_type == JavaType::Primitive(PrimitiveType::Char)
            }
            Self::Slice => {
                method.name == "subSequence"
                    && method.params.len() == 2
                    && method.params.iter().all(|param| param.ty == integer)
            }
        }
    }
}
