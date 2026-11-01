// ABI adapter around real compiler-created capabilities. No factory attachment
// occurs in this Rust harness, and no generated Java body is replaced.
trait ObjectResult {
    fn object(self) -> Option<Box<dyn std::any::Any>>;
}
impl ObjectResult for Box<dyn std::any::Any> {
    fn object(self) -> Option<Box<dyn std::any::Any>> { Some(self) }
}
impl ObjectResult for Option<Box<dyn std::any::Any>> {
    fn object(self) -> Option<Box<dyn std::any::Any>> { self }
}
impl<T: ObjectResult> ObjectResult for Result<T, JavaException> {
    fn object(self) -> Option<Box<dyn std::any::Any>> { self.unwrap().object() }
}
trait IntResult { fn value(self) -> i32; }
impl IntResult for i32 { fn value(self) -> i32 { self } }
impl IntResult for Result<i32, JavaException> { fn value(self) -> i32 { self.unwrap() } }
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl MainResult for Result<(), JavaException> { fn require(self) { self.unwrap(); } }

fn verify_header(object: Box<dyn std::any::Any>, initial: i32) {
    assert_eq!(java_source_interface_projection_type_test::<Box<dyn SourceInterfaceCompilerProducerProbe_Child>, _>(&object), Some(true));
    assert_eq!(java_source_interface_projection_type_test::<Box<dyn SourceInterfaceCompilerProducerProbe_Parent>, _>(&object), Some(true));
    let mut child = java_source_interface_projection::<Box<dyn SourceInterfaceCompilerProducerProbe_Child>, _>(&object).expect("compiler-created original Child witness");
    let mut parent = java_source_interface_projection::<Box<dyn SourceInterfaceCompilerProducerProbe_Parent>, _>(&object).expect("compiler-created transitive Parent witness");
    let identity = java_erased_reference_identity(&*object).expect("original canonical source header identity");
    assert_eq!(child.java_reference_identity(), identity);
    assert_eq!(parent.java_reference_identity(), identity);
    assert_eq!(child.touch(4).value(), initial + 4);
    assert_eq!(parent.touch(0).value(), initial + 4);
    assert_eq!(parent.touch(3).value(), initial + 7);
    let mut retained = java_source_interface_projection::<Box<dyn SourceInterfaceCompilerProducerProbe_Child>, _>(&object).unwrap();
    assert_eq!(retained.touch(0).value(), initial + 7);
    assert_eq!(retained.java_reference_identity(), identity);
}

pub fn run_all() {
    SourceInterfaceCompilerProducerProbe::main(&[]).require();
    verify_header(SourceInterfaceCompilerProducerProbe::fresh(13).object().unwrap(), 13);
    verify_header(SourceInterfaceCompilerProducerProbe::forwarded(17).object().unwrap(), 17);
    verify_header(SourceInterfaceCompilerProducerProbe::some(19).object().unwrap(), 19);
    assert!(SourceInterfaceCompilerProducerProbe::none().object().is_none());
    let before = SourceInterfaceCompilerProducerProbe::calls().value();
    verify_header(SourceInterfaceCompilerProducerProbe::once(false).object().unwrap(), 31);
    assert_eq!(SourceInterfaceCompilerProducerProbe::calls().value(), before + 1);
    let failure = SourceInterfaceCompilerProducerProbe::once(true);
    assert!(failure.is_err(), "throwing source expression must fail before any capability factory exists");
    assert_eq!(SourceInterfaceCompilerProducerProbe::calls().value(), before + 2);
}
