#[path = "common/mod.rs"]
mod common;

#[test]
fn interface_defaults_keep_owned_this_in_retaining_constructors_and_returns() {
    common::verify_java_fixture_zero_contract(
        "owned_interface_self", "OwnedInterfaceSelfProbe",
        "tests/fixtures/OwnedInterfaceSelfProbe.java",
        include_str!("fixtures/OwnedInterfaceSelfProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_retained_self() { assert_eq!(OwnedInterfaceSelfProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn owned_interface_this_keeps_identity_and_live_state_in_production_defaults() {
    let source = include_str!("fixtures/OwnedInterfaceSelfProbe.java");
    common::verify_java_sources_zero_contract("OwnedInterfaceSelfProbe",
        &[("tests/fixtures/OwnedInterfaceSelfProbe.java", source)]);
    common::cargo_run_translated_batch_sources("owned_interface_self_production",
        &[new_java2rust::BatchSource::new("OwnedInterfaceSelfProbe.java", source)],
        r#"use translated::*;
use std::{any::Any,cell::Cell,rc::Rc};
#[derive(Clone)] struct Counter(Rc<Cell<i32>>);
impl OwnedInterfaceSelfProbe_Child for Counter {
 fn step(&mut self)->i32 { let n=self.0.get()+1;self.0.set(n);n }
 fn as_any(&self)->&dyn Any { self }
 fn __java_reference_identity(&self)->*const () { Rc::as_ptr(&self.0).cast() }
 fn clone_any(&self)->Box<dyn Any> {Box::new(self.clone())}
 fn clone_box(&self)->Box<dyn OwnedInterfaceSelfProbe_Child> {Box::new(self.clone())}
}
fn main(){
 assert_eq!(OwnedInterfaceSelfProbe::run().unwrap(),0);
 let count=Rc::new(Cell::new(0));
 let child:Box<dyn OwnedInterfaceSelfProbe_Child>=Box::new(Counter(count.clone()));
 let mut held=child.direct();assert_eq!(held.draw().unwrap(),1);assert_eq!(count.get(),1);
 let mut parent=child.parent();assert_eq!(OwnedInterfaceSelfProbe_Base::__java_reference_identity(&*parent),Rc::as_ptr(&count).cast());assert_eq!(parent.step(),2);
 let mut root=parent.hold();assert_eq!(root.draw().unwrap(),3);
 let mut own=child.identity();assert_eq!(OwnedInterfaceSelfProbe_Base::__java_reference_identity(&*own),Rc::as_ptr(&count).cast());assert_eq!(own.step(),4);
 drop(child);drop(parent);drop(root);drop(own);
 assert_eq!(held.draw().unwrap(),5);assert_eq!(count.get(),5);
 println!("0");
}
"#);
}
