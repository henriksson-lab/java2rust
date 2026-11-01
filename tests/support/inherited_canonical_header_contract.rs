// Uses real compiler erasure and owning factories; no capabilities are attached
// by this caller and no Java/generated method is replaced.
trait ExitValue { fn exit(self) -> i32; }
impl ExitValue for i32 { fn exit(self) -> i32 { self } }
impl ExitValue for Result<i32, JavaException> { fn exit(self) -> i32 { self.unwrap() } }
trait LongValue { fn long(self) -> i64; }
impl LongValue for i64 { fn long(self) -> i64 { self } }
impl LongValue for Result<i64, JavaException> { fn long(self) -> i64 { self.unwrap() } }
trait ObjectValue { fn object(self) -> Box<dyn std::any::Any>; }
impl ObjectValue for Box<dyn std::any::Any> { fn object(self) -> Box<dyn std::any::Any> { self } }
impl ObjectValue for Result<Box<dyn std::any::Any>, JavaException> {
    fn object(self) -> Box<dyn std::any::Any> { self.unwrap() }
}

pub fn run_all() {
    assert_eq!(InheritedCanonicalHeaderProbe::run().exit(), 0);
    let original = InheritedCanonicalHeaderProbe::fresh(3, 11).object();
    let identity = java_erased_reference_identity(&*original).unwrap();
    let class = java_erased_any_class_known(&*original).unwrap();
    let mut child = java_source_interface_projection::<Box<dyn InheritedCanonicalHeaderProbe_Child>, _>(&original)
        .expect("compiler-created inherited Child capability");
    let parent = java_source_interface_projection::<Box<dyn InheritedCanonicalHeaderProbe_Parent>, _>(&original)
        .expect("compiler-created inherited Parent capability");
    assert_eq!(child.java_reference_identity(), identity);
    assert_eq!(parent.java_reference_identity(), identity);
    assert_eq!(parent.remaining().long(), 8);
    assert_eq!(child.touch(2).long(), 5);
    assert_eq!(parent.remaining().long(), 6);
    let again = InheritedCanonicalHeaderProbe::erase(child.as_ref()).object();
    assert_eq!(java_erased_reference_identity(&*again), Some(identity));
    assert_eq!(java_erased_any_class_known(&*again).unwrap(), class);
    drop(original);
    drop(child);
    let mut retained = java_source_interface_projection::<Box<dyn InheritedCanonicalHeaderProbe_Child>, _>(&again).unwrap();
    assert_eq!(retained.touch(-1).long(), 4);
    assert_eq!(parent.remaining().long(), 7);
    assert_eq!(retained.java_reference_identity(), identity);
    assert_eq!(java_source_interface_projection_type_test::<Box<dyn InheritedCanonicalHeaderProbe_Action>, _>(&again), None,
        "absence remains Unknown");
    println!("inherited-header=ok");
}
