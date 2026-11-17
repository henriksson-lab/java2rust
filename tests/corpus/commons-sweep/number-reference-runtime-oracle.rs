use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct NumericState {
    value: i32,
    reads: i32,
    fail: bool,
}
trait NumericOwner: JavaReferenceIdentity + Clone + 'static {
    fn with_state<R>(&self, callback: impl FnOnce(&mut NumericState) -> R) -> R;
    fn read(&self) -> Result<i32, JavaException> {
        self.with_state(|state| {
            state.reads += 1;
            if state.fail {
                Err(JavaException::new(
                    "IllegalStateException",
                    "numeric read".to_owned(),
                ))
            } else {
                Ok(state.value)
            }
        })
    }
}
#[derive(Clone)]
struct LocalNumeric(Rc<RefCell<NumericState>>);
#[derive(Clone)]
struct SyncNumeric(Arc<Mutex<NumericState>>);
impl JavaReferenceIdentity for LocalNumeric {
    fn java_reference_identity(&self) -> *const () {
        Rc::as_ptr(&self.0).cast()
    }
}
impl JavaReferenceIdentity for SyncNumeric {
    fn java_reference_identity(&self) -> *const () {
        Arc::as_ptr(&self.0).cast()
    }
}
impl NumericOwner for LocalNumeric {
    fn with_state<R>(&self, callback: impl FnOnce(&mut NumericState) -> R) -> R {
        callback(&mut self.0.borrow_mut())
    }
}
impl NumericOwner for SyncNumeric {
    fn with_state<R>(&self, callback: impl FnOnce(&mut NumericState) -> R) -> R {
        callback(&mut self.0.lock().unwrap())
    }
}
// Real independent implementing caller. The provider owns the original mutable
// object; no translator-generated algorithm or required operation is replaced.
#[derive(Clone)]
struct NumericProvider<O>(O);
impl<O: NumericOwner> JavaReferenceIdentity for NumericProvider<O> {
    fn java_reference_identity(&self) -> *const () {
        self.0.java_reference_identity()
    }
}
impl<O: NumericOwner> JavaNumberAccess for NumericProvider<O> {
    fn int_value_result(&self) -> Result<i32, JavaException> {
        self.0.read()
    }
    fn long_value_result(&self) -> Result<i64, JavaException> {
        self.0.read().map(i64::from)
    }
    fn float_value_result(&self) -> Result<f32, JavaException> {
        self.0.read().map(|v| v as f32)
    }
    fn double_value_result(&self) -> Result<f64, JavaException> {
        self.0.read().map(f64::from)
    }
    fn byte_value_result(&self) -> Result<i8, JavaException> {
        self.0.read().map(|v| (v + 1) as i8)
    }
    fn number_class(&self) -> JavaClass<()> {
        JavaClass::literal("NumberReferenceRuntimeOracle$Mutable")
    }
    fn number_original_reference(&self) -> Box<dyn std::any::Any> {
        Box::new(self.0.clone())
    }
    fn number_original_reference_borrow(&self) -> &dyn std::any::Any {
        &self.0
    }
}

fn observe_native(value: JavaNumericPayload) {
    let boxed = JavaBoxedNumber::new(value);
    println!(
        "{}:{}:{}:{}:{}:{}:{}:{}",
        boxed.number_class().get_name(),
        boxed.int_value_result().unwrap(),
        boxed.long_value_result().unwrap(),
        boxed.byte_value_result().unwrap(),
        boxed.short_value_result().unwrap(),
        boxed.float_value_result().unwrap().to_bits() as i32,
        boxed.double_value_result().unwrap().to_bits() as i64,
        boxed.java_hash()
    );
}
fn numeric_run<O: NumericOwner, V: JavaNumberAccess + Clone>(owner: O, view: V) {
    use JavaNumericPayload::*;
    for value in [
        Byte(-7),
        Short(255),
        Integer(65537),
        Long(i64::MAX),
        Float(1.25),
        Double(-0.0),
        Double(255.75),
    ] {
        observe_native(value);
    }
    let native = JavaBoxedNumber::value_of(Long(17));
    let left = JavaLocalNumber::from(native.clone());
    let right = JavaSyncNumber::from(native.clone());
    println!(
        "{}",
        left.java_reference_identity() == right.java_reference_identity()
            && left.java_reference_identity()
                == JavaBoxedNumber::value_of(Long(17)).java_reference_identity()
    );
    println!(
        "{}",
        JavaBoxedNumber::new(Long(17)).java_reference_identity()
            != native.java_reference_identity()
    );
    for value in [Byte(-128), Short(127), Integer(-128)] {
        println!(
            "{}",
            JavaBoxedNumber::value_of(value).java_reference_identity()
                == JavaBoxedNumber::value_of(value).java_reference_identity()
        );
    }
    println!(
        "{}",
        !native.java_equals(&JavaBoxedNumber::value_of(Double(17.0)))
    );
    println!("{}", !Double(-0.0).java_equals(Double(0.0)));
    println!(
        "{}",
        Double(f64::NAN).java_equals(Double(f64::from_bits(0x7ff0000000000001)))
    );
    owner.with_state(|state| state.value = 11);
    let recovered = view.number_original_reference().downcast::<O>().unwrap();
    let reads_before_borrow = owner.with_state(|state| state.reads);
    let borrowed = view.number_original_reference_borrow().downcast_ref::<O>().unwrap();
    assert_eq!(borrowed.java_reference_identity(), owner.java_reference_identity());
    assert_eq!(owner.with_state(|state| state.reads), reads_before_borrow,
        "borrowing the original owner must invoke no numeric conversion");
    println!(
        "{}",
        view.number_class().get_name() == "NumberReferenceRuntimeOracle$Mutable"
            && view.java_reference_identity() == owner.java_reference_identity()
            && recovered.java_reference_identity() == owner.java_reference_identity()
    );
    println!(
        "{}:{}:{}:{:.1}:{}",
        view.int_value_result().unwrap(),
        view.byte_value_result().unwrap(),
        view.short_value_result().unwrap(),
        view.double_value_result().unwrap(),
        owner.with_state(|s| s.reads)
    );
    let escaped = {
        let view = view.clone();
        move || view.clone()
    };
    let later = escaped();
    owner.with_state(|state| state.value = 13);
    println!(
        "{}",
        later.java_reference_identity() == view.java_reference_identity()
            && later.long_value_result().unwrap() == 13
            && owner.with_state(|s| s.reads) == 5
    );
    owner.with_state(|state| state.fail = true);
    println!(
        "{}",
        later.float_value_result().is_err() && owner.with_state(|s| s.reads) == 6
    );
}
fn main() {
    let local = LocalNumeric(Rc::new(RefCell::new(NumericState::default())));
    let view = JavaLocalNumber::from_source(NumericProvider(local.clone()));
    let header = JavaErasedValue::from_native_reference(view.clone());
    assert!(java_is_number(&view));
    assert!(java_is_number(&header));
    assert!(java_is_number(&Some(&header)));
    let boxed: Box<dyn std::any::Any> = Box::new(header);
    assert!(java_is_number(&boxed));
    assert!(!java_is_number(&Option::<JavaLocalNumber>::None));
    assert_eq!(local.with_state(|state| state.reads), 0);
    numeric_run(local, view);
    std::thread::spawn(|| {
        let sync = SyncNumeric(Arc::new(Mutex::new(NumericState::default())));
        let view = JavaSyncNumber::from_source(NumericProvider(sync.clone()));
        let retained = JavaLocalNumber::from(view.clone());
        let header = JavaSyncErasedReference::from_native_reference(view.clone());
        assert!(java_is_number(&view));
        assert!(java_is_number(&header));
        assert!(java_is_number(&Some(&header)));
        let boxed: Box<dyn std::any::Any> = Box::new(header.local_view());
        assert!(java_is_number(&boxed));
        assert_eq!(sync.with_state(|state| state.reads), 0);
        assert_eq!(
            view.java_reference_identity(),
            retained.java_reference_identity()
        );
        numeric_run(sync, view);
    })
    .join()
    .unwrap();
}
