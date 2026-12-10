#[path = "common/mod.rs"]
mod common;

#[test]
fn retained_generic_list_queries_keep_original_equals_and_exception_identity() {
    const SOURCE: &str = include_str!("fixtures/GenericListQueryBoundary.java");
    const REFERENCE: &str = include_str!("fixtures/GenericListQueryBoundaryReference.java");
    common::verify_java_sources_zero_contract(
        "GenericListQueryBoundaryReference",
        &[
            ("tests/fixtures/GenericListQueryBoundary.java", SOURCE),
            (
                "tests/fixtures/GenericListQueryBoundaryReference.java",
                REFERENCE,
            ),
        ],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_generic_list_query",
        &[new_java2rust::BatchSource::new(
            "GenericListQueryBoundary.java",
            SOURCE,
        )],
        r#"mod list_query_probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::*;

    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_list_query_no_jvm__");
        }
        let bag = Rc::new(RefCell::new(GenericListQueryBoundary_Bag::new()));
        let failure = JavaException::new("IllegalStateException", "query".to_owned());
        let first = Rc::new(RefCell::new(GenericListQueryBoundary_Key::new(bag.clone(), 0, failure.clone())));
        let second = Rc::new(RefCell::new(GenericListQueryBoundary_Key::new(bag.clone(), 1, failure.clone())));
        GenericListQueryBoundary_Bag::add_with_outer(bag.clone(), first.clone()).unwrap();
        GenericListQueryBoundary_Bag::add_with_outer(bag.clone(), second.clone()).unwrap();
        assert!(GenericListQueryBoundary_Bag::has_with_outer(bag.clone(), second.clone()).unwrap());
        assert_eq!(GenericListQueryBoundary_Bag::index_with_outer(bag.clone(), first).unwrap(), 0);
        assert_eq!(GenericListQueryBoundary_Bag::index_with_outer(bag.clone(), second.clone()).unwrap(), 1);
        GenericListQueryBoundary_Key::enable_failure_with_outer(second.clone());
        let identity = JavaReferenceIdentity::java_reference_identity(&failure);
        let thrown = GenericListQueryBoundary_Bag::forwarded_with_outer(bag.clone(), second).unwrap_err();
        assert_eq!(JavaReferenceIdentity::java_reference_identity(&thrown), identity);
        assert_eq!(GenericListQueryBoundary_Bag::size_with_outer(bag.clone()), 2);
        let thrown = GenericListQueryBoundary_Bag::scan_with_outer(bag.clone()).unwrap_err();
        assert_eq!(JavaReferenceIdentity::java_reference_identity(&thrown), identity);
        assert_eq!(GenericListQueryBoundary_Bag::size_with_outer(bag), 2);

        let strings = Rc::new(RefCell::new(GenericListQueryBoundary_Bag::<Option<JavaString>>::new()));
        GenericListQueryBoundary_Bag::add_with_outer(strings.clone(), None).unwrap();
        GenericListQueryBoundary_Bag::add_with_outer(strings.clone(), Some(JavaString::fresh("abc"))).unwrap();
        assert_eq!(GenericListQueryBoundary_Bag::index_with_outer(strings.clone(), None).unwrap(), 0);
        assert_eq!(GenericListQueryBoundary_Bag::forwarded_with_outer(strings.clone(), Some(JavaString::fresh("abc"))).unwrap(), 1);
        assert_eq!(GenericListQueryBoundary_Bag::index_with_outer(strings.clone(), Some(JavaString::fresh("xyz"))).unwrap(), -1);
        GenericListQueryBoundary_Bag::scan_with_outer(strings).unwrap();
    }
}

fn main() {
    list_query_probe::check();
    println!("0");
}
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
