//! Mechanical binding checks; catalog/original-authority tests own key minting.
use super::*;
#[test]
fn helper_class_uses_the_submitted_definition_and_bytes_not_ambient_lookup() {
    let text = owned_definition_binding("example.Owner$ResultCasts");
    assert!(text.contains("definitions.classes.get(\"example.Owner$ResultCasts\")"));
    assert!(text.contains("jvm-classes/example/Owner$ResultCasts.class"));
    assert!(text.contains("definition.bytes() != include_bytes!"));
    assert!(text.contains("definition.class().clone()"));
    assert!(!text.contains("load_class") && !text.contains("find_class"));
}
#[test]
fn result_helpers_require_static_exact_object_header_transport() {
    assert!(validate_result_helper_abi(
        InvocationMode::Static,
        "(Ljava/lang/Object;)Ljava/lang/Object;"
    )
    .is_ok());
    for mode in [
        InvocationMode::Virtual,
        InvocationMode::Special,
        InvocationMode::Interface,
        InvocationMode::Constructor,
    ] {
        assert!(
            validate_result_helper_abi(mode, "(Ljava/lang/Object;)Ljava/lang/Object;").is_err()
        );
    }
    for descriptor in [
        "(Ljava/lang/String;)Ljava/lang/String;",
        "(Ljava/lang/Object;)I",
        "()Ljava/lang/Object;",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    ] {
        assert!(validate_result_helper_abi(InvocationMode::Static, descriptor).is_err());
    }
}
