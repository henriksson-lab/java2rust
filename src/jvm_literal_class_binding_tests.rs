//! Exercise the production graph validator and binder route, without minting
//! SOURCE identities or compiler-helper capabilities in the test.
use super::*;
use crate::{
    jvm_operation_plan::ClassKey,
    original_java_authority::{
        OriginalJavaTypeSelection as Type, OriginalSelectedTypeOrigin as Origin,
    },
};
fn file_array(rank: usize, origin: Origin) -> Type {
    let mut ty = Type::Declared {
        binary_name: "java.io.File".into(),
        module: if origin == Origin::Class {
            "java.base".into()
        } else {
            String::new()
        },
        origin,
        enclosing: None,
        arguments: vec![],
    };
    for _ in 0..rank {
        ty = Type::Array(Box::new(ty));
    }
    ty
}
#[test]
fn jdk_array_class_binding_uses_exact_noninitializing_lookup_and_name_check() {
    for rank in [1, 2] {
        let descriptor = format!("{}Ljava/io/File;", "[".repeat(rank));
        let lookup = format!("{}Ljava.io.File;", "[".repeat(rank));
        let key = ClassKey::from_jdk_array_literal_selection(
            &file_array(rank, Origin::Class),
            &descriptor,
        )
        .unwrap();
        assert_eq!(key.descriptor(), descriptor);
        assert_eq!(key.module(), "java.base");
        assert_eq!(key.array_literal_lookup_name(), Some(lookup.as_str()));
        assert!(
            key.binary_name().is_none(),
            "an array token must not acquire declared-owner identity"
        );
        assert!(key.source_owner().is_none() && key.compiler_helper().is_none());
        let text = array_literal_binding(&key).unwrap();
        let units = lookup.encode_utf16().collect::<Vec<_>>();
        assert!(
            text.contains(&format!("vm.load_class(&{units:?}, false)?")),
            "{text}"
        );
        assert_eq!(text.matches("vm.load_class(").count(), 1);
        assert!(
            text.contains(&format!("!= {units:?}")),
            "actual Class name is checked"
        );
        assert!(text.contains("vm.class_name("));
        assert!(
            !text.contains("true")
                && !text.contains("new_object_array")
                && !text.contains("declared_method")
        );
        assert!(!text.contains("definitions.classes") && !text.contains("include_bytes!"));
    }
}
#[test]
fn same_spelled_source_or_mismatched_descriptor_cannot_get_array_lookup_binding() {
    assert!(ClassKey::from_jdk_array_literal_selection(
        &file_array(1, Origin::Source),
        "[Ljava/io/File;"
    )
    .is_err());
    assert!(ClassKey::from_jdk_array_literal_selection(
        &file_array(1, Origin::Class),
        "[Ljava/lang/String;"
    )
    .is_err());
    assert!(ClassKey::from_jdk_array_literal_selection(
        &file_array(2, Origin::Class),
        "[Ljava/io/File;"
    )
    .is_err());
    assert!(ClassKey::from_jdk_array_literal_selection(
        &Type::Array(Box::new(Type::Primitive("int".into()))),
        "[I"
    )
    .is_err());
    assert!(ClassKey::from_jdk_array_literal_selection(&Type::Void, "V").is_err());
}
