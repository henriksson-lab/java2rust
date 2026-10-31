//! Source ancestry and virtual conversion contracts for java.lang.Number.
use crate::{
    facts::FactSet,
    java_ir::{JavaType, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl},
};

pub(crate) fn numeric_wrapper_rust_name(primitive: PrimitiveType) -> Option<&'static str> {
    Some(match primitive {
        PrimitiveType::Byte => "JavaBoxedByte", PrimitiveType::Short => "JavaBoxedShort",
        PrimitiveType::Int => "JavaBoxedInteger", PrimitiveType::Long => "JavaBoxedLong",
        PrimitiveType::Float => "JavaBoxedFloat", PrimitiveType::Double => "JavaBoxedDouble",
        _ => return None,
    })
}

pub(crate) fn numeric_wrapper_java_type(primitive: PrimitiveType) -> Option<JavaType> {
    let name = match primitive {
        PrimitiveType::Byte => "Byte", PrimitiveType::Short => "Short", PrimitiveType::Int => "Integer",
        PrimitiveType::Long => "Long", PrimitiveType::Float => "Float", PrimitiveType::Double => "Double",
        _ => return None,
    };
    Some(JavaType::Named { name: format!("java.lang.{name}"), args: Vec::new() })
}

pub(crate) fn source_type_extends_native_number(
    ty: &TypeDecl,
    program: &Program,
    facts: &FactSet,
) -> bool {
    let mut current = ty;
    let mut visited = std::collections::HashSet::new();
    while visited.insert(current.name.clone()) {
        let Some(parent) = current.extends.as_deref() else {
            return false;
        };
        let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(parent) else {
            return false;
        };
        // The general source-owner compatibility lookup accepts simple aliases.
        // A qualified platform parent must not resolve to an unrelated source
        // class whose leaf name is Number.
        if name == "java.lang.Number"
            && !crate::effective_facts::EffectiveFacts::new(facts)
                .has_parsed_source_type_capability_for_name(&name)
        {
            return true;
        }
        if let Some(source) = crate::inherited_members::find_type_decl_for_owner_context(
            program,
            &current.name,
            &name,
        ) {
            current = source;
            continue;
        }
        return matches!(name.as_str(), "Number" | "java.lang.Number")
            && !crate::effective_facts::EffectiveFacts::new(facts)
                .has_parsed_source_type_capability_for_name(&name);
    }
    false
}

#[derive(Clone, Copy)]
pub(crate) struct NumberConversion {
    pub java_name: &'static str,
    pub rust_name: &'static str,
    pub primitive: PrimitiveType,
    pub rust_type: &'static str,
    pub has_native_default: bool,
}
pub(crate) const NUMBER_CONVERSIONS: [NumberConversion; 6] = [
    NumberConversion {
        java_name: "intValue",
        rust_name: "int_value",
        primitive: PrimitiveType::Int,
        rust_type: "i32",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "longValue",
        rust_name: "long_value",
        primitive: PrimitiveType::Long,
        rust_type: "i64",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "floatValue",
        rust_name: "float_value",
        primitive: PrimitiveType::Float,
        rust_type: "f32",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "doubleValue",
        rust_name: "double_value",
        primitive: PrimitiveType::Double,
        rust_type: "f64",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "byteValue",
        rust_name: "byte_value",
        primitive: PrimitiveType::Byte,
        rust_type: "i8",
        has_native_default: true,
    },
    NumberConversion {
        java_name: "shortValue",
        rust_name: "short_value",
        primitive: PrimitiveType::Short,
        rust_type: "i16",
        has_native_default: true,
    },
];
impl NumberConversion {
    pub(crate) fn matches(self, method: &MethodDecl) -> bool {
        method.name == self.java_name
            && method.params.is_empty()
            && !method.modifiers.contains(&Modifier::Static)
            && !method.modifiers.contains(&Modifier::Private)
            && method.return_type == JavaType::Primitive(self.primitive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_number_ancestry_follows_generic_source_edges_and_honors_source_shadows() {
        let parsed = crate::parser::parse_java_source(
            "abstract class Base<T> extends java.lang.Number {} abstract class Child extends Base<String> {}",
        );
        for ty in &parsed.program.types {
            assert!(source_type_extends_native_number(
                ty,
                &parsed.program,
                &FactSet::default()
            ));
        }
        let shadow =
            crate::parser::parse_java_source("class Number {} class Child extends Number {}");
        assert!(!source_type_extends_native_number(
            &shadow.program.types[1],
            &shadow.program,
            &FactSet::default()
        ));
        let cycle = crate::parser::parse_java_source("class A extends B {} class B extends A {}");
        assert!(!source_type_extends_native_number(
            &cycle.program.types[0],
            &cycle.program,
            &FactSet::default()
        ));
        let qualified = crate::parser::parse_java_source(
            "class Number {} abstract class Native extends java.lang.Number {}",
        );
        assert!(source_type_extends_native_number(
            &qualified.program.types[1],
            &qualified.program,
            &FactSet::default(),
        ));
    }
}
