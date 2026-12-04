use super::*;

#[test]
fn virtual_object_hash_uses_exact_java_name_with_or_without_snake_collision() {
    let parsed = crate::parser::parse_java_source(
        "class Ordinary { int hash_code() { return 7; } } \
         class Both { int hash_code() { return 99; } public int hashCode() { return 17; } } \
         class Child extends Both {}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let owner = |name| parsed.program.types.iter().find(|ty| ty.name == name).unwrap();
    assert!(source_java_hash_method_for_type(owner("Ordinary"), &parsed.program).is_none());
    for name in ["Both", "Child"] {
        let selected = source_java_hash_method_for_type(owner(name), &parsed.program).unwrap();
        assert_eq!(selected.method().name, "hashCode");
    }
    let ordinary = owner("Ordinary").members.iter().find_map(|member| match member {
        Member::Method(method) => Some(method),
        _ => None,
    }).unwrap();
    assert!(!source_method_uses_borrowed_object_dispatch(
        owner("Ordinary"), ordinary, &parsed.program, &FactSet::default(),
    ));
}
