#[path = "common/mod.rs"]
mod common;

#[test]
fn inherited_defaults_lend_the_original_object_and_callbacks_keep_its_state() {
    common::verify_java_fixture_zero_contract(
        "source_interface_self_view",
        "RngInterfaceViewProbe",
        "tests/fixtures/RngInterfaceViewProbe.java",
        include_str!("fixtures/RngInterfaceViewProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_interface_views() {
    assert_eq!(RngInterfaceViewProbe::run().value(), 0);
}
"#,
    );
}

#[test]
fn inherited_defaults_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/RngInterfaceViewProbe.java");
    common::verify_java_sources_zero_contract(
        "RngInterfaceViewProbe",
        &[("tests/fixtures/RngInterfaceViewProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "source_interface_self_view_production",
        &[new_java2rust::BatchSource::new("RngInterfaceViewProbe.java", source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
use translated::*;
use std::{any::Any, cell::Cell, rc::Rc};
#[derive(Clone)]
struct Counter(Rc<Cell<i64>>);
impl RngInterfaceViewProbe_JumpSource for Counter {
    fn step(&mut self) -> i64 { let next = self.0.get() + 1; self.0.set(next); next }
    fn skip(&mut self) { self.0.set(self.0.get() + 10); }
    fn as_any(&self) -> &dyn Any { self }
    fn __java_reference_identity(&self) -> *const () { Rc::as_ptr(&self.0).cast() }
    fn clone_any(&self) -> Box<dyn Any> { Box::new(self.clone()) }
    fn clone_box(&self) -> Box<dyn RngInterfaceViewProbe_JumpSource> { Box::new(self.clone()) }
}
fn main() {
    assert_eq!(RngInterfaceViewProbe::run().value(), 0);
    let state = Rc::new(Cell::new(0));
    let mut child: Box<dyn RngInterfaceViewProbe_JumpSource> = Box::new(Counter(state.clone()));
    let parent: Box<dyn RngInterfaceViewProbe_BaseSource> = child.clone().into();
    assert_eq!(RngInterfaceViewProbe_BaseSource::__java_reference_identity(&*parent), Rc::as_ptr(&state).cast());
    assert_eq!(RngInterfaceViewProbe_JumpSource::__java_reference_identity(&*child), Rc::as_ptr(&state).cast());
    let later = child.later();
    assert_eq!(state.get(), 0);
    assert_eq!(parent.twice(), 3); assert_eq!(state.get(), 2);
    assert_eq!(later.getAsLong_result().unwrap(), 3); assert_eq!(state.get(), 3);
    child.skip();
    assert_eq!(child.twice(), 29); assert_eq!(state.get(), 15);
    assert_eq!(child.round_trip(), 33); assert_eq!(state.get(), 17);
    drop(child); drop(parent);
    assert_eq!(later.getAsLong_result().unwrap(), 18); assert_eq!(state.get(), 18);
    println!("0");
}

"#,
    );
}
