use super::*;
#[test]
fn exact_field_origin_rejects_equal_clones_and_foreign_or_static_fields() {
    let parsed =
        crate::parser::parse_java_source("class Owner { int value = 7; static int OTHER = 7; }");
    assert!(!parsed.diagnostics.has_errors());
    let owner = &parsed.program.types[0];
    let field = owner
        .members
        .iter()
        .find_map(|m| match m {
            Member::Field(f) if f.name == "value" => Some(f),
            _ => None,
        })
        .unwrap();
    let value = field.initializer.as_ref().unwrap();
    assert!(std::ptr::eq(
        exact_declared_instance_initializer(owner, "value", value).unwrap(),
        field
    ));
    let cloned = value.clone();
    assert_eq!(&cloned, value);
    assert!(exact_declared_instance_initializer(owner, "value", &cloned).is_none());
    let foreign = owner.clone();
    assert!(exact_declared_instance_initializer(&foreign, "value", value).is_none());
    let static_field = owner
        .members
        .iter()
        .find_map(|m| match m {
            Member::Field(f) if f.name == "OTHER" => Some(f),
            _ => None,
        })
        .unwrap();
    assert!(exact_declared_instance_initializer(
        owner,
        "OTHER",
        static_field.initializer.as_ref().unwrap()
    )
    .is_none());
    let mut ambiguous = owner.clone();
    ambiguous.members.push(Member::Field(field.clone()));
    let first = ambiguous
        .members
        .iter()
        .find_map(|m| match m {
            Member::Field(f) if f.name == "value" => Some(f),
            _ => None,
        })
        .unwrap();
    assert!(exact_declared_instance_initializer(
        &ambiguous,
        "value",
        first.initializer.as_ref().unwrap()
    )
    .is_none());
}
