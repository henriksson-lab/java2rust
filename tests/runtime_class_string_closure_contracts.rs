#[path = "common/mod.rs"]
mod common;

#[test]
fn native_string_class_closure_is_complete_before_birth_and_distinct_from_source_shadow() {
    let translated=new_java2rust::translate_source(
        "package probe; class Host {static class String {} static Class<?> type(){return java.lang.String.class;}}",
    );
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "native_string_class_closed_ancestry",
        vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:r#"
mod string_class_closure_probe {
    use super::*;
    #[test]
    fn metadata_precedes_every_string_birth_and_closes_only_the_native_class() {
        let string=JavaClass::<()>::literal("java.lang.String");
        for ancestor in ["java.lang.Object","java.io.Serializable","java.lang.Comparable","java.lang.CharSequence","java.lang.constant.Constable","java.lang.constant.ConstantDesc"] {
            assert!(JavaClass::<()>::literal(ancestor).is_assignable_from(&string).unwrap(),"{ancestor}");
        }
        for unrelated in ["java.lang.Number","java.math.BigInteger","java.math.BigDecimal","java.lang.Cloneable"] {
            assert!(!JavaClass::<()>::literal(unrelated).is_assignable_from(&string).unwrap(),"{unrelated}: complete negative must not be unsupported");
        }
        let shadow=JavaClass::<()>::literal("probe.Host$String");
        assert!(!JavaClass::<()>::literal("java.lang.CharSequence").is_assignable_from(&shadow).unwrap());
        assert!(!string.is_assignable_from(&shadow).unwrap(),"SOURCE shadow cannot acquire native String class identity");
        assert!(JavaClass::<()>::literal("java.math.BigInteger").is_assignable_from(JavaClass::<()>::literal("unregistered.Actual")).is_err(),"other unknown ancestries remain unsupported");
        assert!(!java_runtime_class_closed_native_ancestors("probe.Host$String").is_some());
        assert!(java_runtime_class_closed_native_ancestors("java.lang.String").is_some());
    }
}
"#}],"test","2021");
}
