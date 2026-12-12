#[path = "common/mod.rs"]
mod common;
#[test]
fn selected_constructor_phases_keep_static_order_default_virtual_reads_and_same_header() {
    let source = include_str!("fixtures/construction_header/ConstructionPhaseViewProbe.java");
    common::verify_java_sources_zero_contract(
        "ConstructionPhaseViewProbe",
        &[(
            "tests/fixtures/construction_header/ConstructionPhaseViewProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "ConstructionPhaseViewProbe",
        &[new_java2rust::BatchSource::new(
            "tests/fixtures/construction_header/ConstructionPhaseViewProbe.java",
            source,
        )],
        r#"
mod probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(translated::ConstructionPhaseViewProbe::run().value(),0);}
}
fn main(){probe::check();}
"#,
    );
}

#[test]
fn implicit_child_triggers_static_only_parent_once_without_instance_phase() {
    let source = include_str!("fixtures/construction_header/StaticOnlyParentProbe.java");
    common::verify_java_sources_zero_contract(
        "StaticOnlyParentProbe",
        &[(
            "tests/fixtures/construction_header/StaticOnlyParentProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "StaticOnlyParentProbe",
        &[new_java2rust::BatchSource::new(
            "tests/fixtures/construction_header/StaticOnlyParentProbe.java",
            source,
        )],
        r#"
mod probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(translated::StaticOnlyParentProbe::run().value(),0);}
}
fn main(){probe::check();}
"#,
    );
}

#[test]
fn implicit_child_propagates_parent_field_initializer_error_to_caller() {
    let source = include_str!("fixtures/construction_header/ImplicitFieldThrowProbe.java");
    common::verify_java_sources_zero_contract(
        "ImplicitFieldThrowProbe",
        &[(
            "tests/fixtures/construction_header/ImplicitFieldThrowProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "ImplicitFieldThrowProbe",
        &[new_java2rust::BatchSource::new(
            "tests/fixtures/construction_header/ImplicitFieldThrowProbe.java",
            source,
        )],
        r#"
mod probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(translated::ImplicitFieldThrowProbe::run().value(),0);}
}
fn main(){probe::check();}
"#,
    );
}

#[test]
fn published_parent_view_preserves_reference_identity_hash_downcast_and_shared_state() {
    let source = include_str!("fixtures/construction_header/ConstructionIdentityProbe.java");
    common::verify_java_sources_zero_contract(
        "ConstructionIdentityProbe",
        &[(
            "tests/fixtures/construction_header/ConstructionIdentityProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "ConstructionIdentityProbe",
        &[new_java2rust::BatchSource::new(
            "tests/fixtures/construction_header/ConstructionIdentityProbe.java",
            source,
        )],
        r#"
mod probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(translated::ConstructionIdentityProbe::run().value(),0);}
}
fn main(){probe::check();}
"#,
    );
}

#[test]
fn system_identity_hash_uses_header_ignores_override_and_evaluates_once() {
    let source = include_str!("fixtures/construction_header/SystemIdentityOperationsProbe.java");
    common::verify_java_sources_zero_contract(
        "SystemIdentityOperationsProbe",
        &[(
            "tests/fixtures/construction_header/SystemIdentityOperationsProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "SystemIdentityOperationsProbe",
        &[new_java2rust::BatchSource::new(
            "tests/fixtures/construction_header/SystemIdentityOperationsProbe.java",
            source,
        )],
        r#"
mod probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(translated::SystemIdentityOperationsProbe::run().value(),0);}
}
fn main(){probe::check();}
"#,
    );
}

#[test]
fn retained_object_constructor_accepts_each_null_without_a_translated_caller() {
    let source = r#"
public final class RetainedObjectConstructorProbe {
    private final Object first;
    private final Object second;

    public RetainedObjectConstructorProbe(Object first, Object second) {
        this.first = first;
        this.second = second;
    }

    public Object getFirst() {
        return first;
    }

    public Object getSecond() {
        return second;
    }
}
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "retained_object_constructor",
        &[new_java2rust::BatchSource::new("RetainedObjectConstructorProbe.java", source)],
        r#"
use std::rc::Rc;
use translated::{JavaErasedValue, JavaReferenceIdentity, RetainedObjectConstructorProbe};

fn main() {
    let original = JavaErasedValue::from_native_reference(Rc::new(73));
    let missing_first = RetainedObjectConstructorProbe::new(None, Some(Box::new(original.clone())));
    let missing_second = RetainedObjectConstructorProbe::new(Some(Box::new(original.clone())), None);
    let missing_both = RetainedObjectConstructorProbe::new(None, None);

    let second = missing_first.get_second().unwrap().downcast::<JavaErasedValue>().unwrap();
    let first = missing_second.get_first().unwrap().downcast::<JavaErasedValue>().unwrap();
    assert_eq!(second.java_reference_identity(), original.java_reference_identity());
    assert_eq!(first.java_reference_identity(), original.java_reference_identity());
    assert!(missing_first.get_first().is_none());
    assert!(missing_second.get_second().is_none());
    assert!(missing_both.get_first().is_none());
    assert!(missing_both.get_second().is_none());
}
"#,
    );
    assert!(observed.stdout.is_empty(), "{}", observed.stdout);
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
