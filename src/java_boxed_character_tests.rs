// This file is also an independent rustc --test host. All leaves below are
// actual emitted runtime sources; no substitute Java classes or traits.
#[path = "java_text.rs"]
mod text;
pub use text::*;
#[path = "java_string_identity.rs"]
mod string_identity;
pub use string_identity::*;
#[path = "java_utf16_string.rs"]
mod utf16_string {
    use super::*;
    include!("java_utf16_string.rs");
}
pub use utf16_string::*;
mod character {
    use super::JavaCodeUnit;
    include!("java_boxed_character.rs");
}
pub use character::*;

#[test]
fn boxed_character_cache_is_strong_and_explicit_constructors_are_fresh() {
    for value in 0..128 {
        let primitive = JavaCodeUnit::from_u16(value);
        let first = JavaBoxedCharacter::value_of(primitive);
        let original = first.java_reference_identity();
        let second = JavaBoxedCharacter::value_of(primitive);
        assert!(first.java_identity_eq(&second));
        assert_eq!(
            first.java_reference_identity(),
            second.java_reference_identity()
        );
        let fresh = JavaBoxedCharacter::new(primitive);
        let another_fresh = JavaBoxedCharacter::new(primitive);
        assert!(!fresh.java_identity_eq(&first));
        assert!(!fresh.java_identity_eq(&another_fresh));
        assert!(fresh.java_object_equals(Some(&first)));
        drop(first);
        drop(second);
        assert_eq!(
            JavaBoxedCharacter::value_of(primitive).java_reference_identity(),
            original
        );
    }
    for value in [128, 255, 0xd800, 0xdfff, 0xffff] {
        let primitive = JavaCodeUnit::from_u16(value);
        let first = JavaBoxedCharacter::value_of(primitive);
        let second = JavaBoxedCharacter::value_of(primitive);
        assert!(!first.java_identity_eq(&second));
        assert!(first.java_object_equals(Some(&second)));
        assert_eq!(
            first.java_object_hash_code(),
            second.java_object_hash_code()
        );
    }
}

#[test]
fn boxed_character_clone_and_sync_keep_the_complete_original_owner_alive() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<JavaBoxedCharacter>();
    let original = JavaBoxedCharacter::new(JavaCodeUnit::from_u16(0xd800));
    let original_id = original.java_reference_identity() as usize;
    let alias = original.java_original_reference();
    let sync = original.java_sync_original_reference();
    drop(original);
    assert_eq!(alias.java_reference_identity() as usize, original_id);
    let recovered = std::thread::spawn(move || {
        assert_eq!(sync.java_reference_identity() as usize, original_id);
        assert_eq!(sync.char_value().as_u16(), 0xd800);
        sync.java_original_reference()
    })
    .join()
    .unwrap();
    assert!(recovered.java_identity_eq(&alias));
    drop(alias);
    assert_eq!(recovered.java_reference_identity() as usize, original_id);
}

#[test]
fn boxed_character_payload_hash_and_text_preserve_every_utf16_unit() {
    for value in 0..=u16::MAX {
        let primitive = JavaCodeUnit::from_u16(value);
        let boxed = JavaBoxedCharacter::value_of(primitive);
        assert_eq!(boxed.primitive_value(), primitive);
        assert_eq!(boxed.char_value(), primitive);
        assert_eq!(boxed.java_object_hash_code(), i32::from(value));
        assert_eq!(boxed.java_object_to_string_utf16(), vec![value]);
        assert!(!boxed.java_object_equals(None));
    }
    for value in [0, 65, 0xd800, 0xdfff, 0xffff] {
        let boxed = JavaBoxedCharacter::new(JavaCodeUnit::from_u16(value));
        // These are the real String leaves used by the shared provider bridge.
        let first = JavaUtf16String::from_units(boxed.java_object_to_string_utf16());
        let second = JavaUtf16String::from_units(boxed.java_object_to_string_utf16());
        assert_eq!(first.units(), &[value]);
        assert_eq!(second.units(), &[value]);
        assert!(!first.java_identity_eq(&second));
    }
}

#[test]
fn boxed_character_declares_exact_non_number_class_and_value_equality() {
    let value = JavaBoxedCharacter::new(JavaCodeUnit::from_u16(65));
    let same = JavaBoxedCharacter::new(JavaCodeUnit::from_u16(65));
    let different = JavaBoxedCharacter::new(JavaCodeUnit::from_u16(66));
    assert_eq!(value.java_original_class_name(), "java.lang.Character");
    assert_eq!(
        value.java_original_class_parents(),
        &[
            "java.lang.Object",
            "java.io.Serializable",
            "java.lang.Comparable",
            "java.lang.constant.Constable",
        ]
    );
    assert!(
        !value
            .java_original_class_parents()
            .contains(&"java.lang.Number")
    );
    assert!(
        !value
            .java_original_class_parents()
            .contains(&"java.lang.constant.ConstantDesc")
    );
    assert_eq!(value, same);
    assert_ne!(value, different);
    let mut values = std::collections::HashSet::new();
    values.insert(value);
    assert!(values.contains(&same));
    assert!(!values.contains(&different));
    // A primitive Any payload is not the owning reference wrapper.
    let primitive: &dyn std::any::Any = &JavaCodeUnit::from_u16(65);
    assert!(primitive.downcast_ref::<JavaBoxedCharacter>().is_none());
}
