use super::*;

#[test]
fn owned_nonconstant_boxed_initializer_executes_its_original_field_store() {
    let emitted = publication_test_lower_owner(
        vec![("NativeConstantInitializationProbe.java", include_str!("../tests/fixtures/NativeConstantInitializationProbe.java"))],
        "NativeConstantInitializationProbe", "run", "NativeConstantInitializationProbe.Box",
    );
    let initializer = emitted.split("fn __java_class_init_body").nth(1)
        .expect("selected Box initializer");
    let initializer = initializer.split("\n    pub fn ").next().unwrap();
    assert!(initializer.contains("__set_static_VALUE("), "{initializer}");
    assert!(!initializer.contains("__static_VALUE()? ="), "{initializer}");
    assert!(!initializer.contains("__set_static_VALUE(Some(7))"), "{initializer}");
}
