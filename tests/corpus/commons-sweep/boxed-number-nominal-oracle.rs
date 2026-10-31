use std::any::Any;
use std::collections::HashMap;

fn nominal_equals(value: &dyn Any, other: Option<&dyn Any>) -> bool {
    macro_rules! check {
        ($($kind:ty),*) => { $(if let Some(value) = value.downcast_ref::<$kind>() { return value.java_equals_object(other); })* };
    }
    check!(JavaBoxedByte, JavaBoxedShort, JavaBoxedInteger, JavaBoxedLong, JavaBoxedFloat, JavaBoxedDouble);
    panic!("oracle received a non-wrapper");
}
fn observe_cast<T: JavaNumberAccess + JavaReferenceIdentity, V: JavaNumberAccess>(
    value: &V, recovered: Result<T, JavaException>,
) {
    let caught = recovered.as_ref().err().is_some_and(|e| e.is_instance(&["ClassCastException"]));
    println!("{}:{}:{}", recovered.is_ok(), caught,
        recovered.as_ref().is_ok_and(|r| r.java_reference_identity() == value.java_reference_identity()));
}
fn domain<V>() where V: JavaNumberAccess + Clone + From<JavaBoxedByte> + From<JavaBoxedShort>
    + From<JavaBoxedInteger> + From<JavaBoxedLong> + From<JavaBoxedFloat> + From<JavaBoxedDouble> {
    let values: Vec<V> = vec![JavaBoxedByte::value_of(-7).into(), JavaBoxedShort::value_of(255).into(),
        JavaBoxedInteger::value_of(65537).into(), JavaBoxedLong::value_of(i64::MAX).into(),
        JavaBoxedFloat::value_of(1.25).into(), JavaBoxedDouble::value_of(-0.0).into()];
    let originals: Vec<Box<dyn Any>> = values.iter().map(|v| v.number_original_reference()).collect();
    for (value, original) in values.iter().zip(&originals) {
        let hash = if let Some(v) = original.downcast_ref::<JavaBoxedByte>() { v.java_hash() }
            else if let Some(v) = original.downcast_ref::<JavaBoxedShort>() { v.java_hash() }
            else if let Some(v) = original.downcast_ref::<JavaBoxedInteger>() { v.java_hash() }
            else if let Some(v) = original.downcast_ref::<JavaBoxedLong>() { v.java_hash() }
            else if let Some(v) = original.downcast_ref::<JavaBoxedFloat>() { v.java_hash() }
            else { original.downcast_ref::<JavaBoxedDouble>().unwrap().java_hash() };
        println!("{}:{}:{}", value.number_class().get_name(), value.long_value_result().unwrap(), hash);
        observe_cast(value, JavaBoxedByte::try_from_number(value));
        observe_cast(value, JavaBoxedShort::try_from_number(value));
        observe_cast(value, JavaBoxedInteger::try_from_number(value));
        observe_cast(value, JavaBoxedLong::try_from_number(value));
        observe_cast(value, JavaBoxedFloat::try_from_number(value));
        observe_cast(value, JavaBoxedDouble::try_from_number(value));
        for other in &originals { println!("{}", nominal_equals(original.as_ref(), Some(other.as_ref()))); }
        println!("{}", nominal_equals(original.as_ref(), None));
    }
    macro_rules! same { ($a:expr, $b:expr) => { $a.java_reference_identity() == $b.java_reference_identity() }; }
    println!("{}", same!(JavaBoxedByte::value_of(-128), JavaBoxedByte::value_of(-128)));
    println!("{}", same!(JavaBoxedShort::value_of(127), JavaBoxedShort::value_of(127)));
    println!("{}", same!(JavaBoxedInteger::value_of(-128), JavaBoxedInteger::value_of(-128)));
    println!("{}", same!(JavaBoxedLong::value_of(127), JavaBoxedLong::value_of(127)));
    println!("{}", !same!(JavaBoxedFloat::value_of(1.25), JavaBoxedFloat::value_of(1.25)));
    println!("{}", !same!(JavaBoxedDouble::value_of(-0.0), JavaBoxedDouble::value_of(-0.0)));
    println!("{}", !same!(JavaBoxedByte::new(1), JavaBoxedByte::value_of(1)));
    println!("{}", !same!(JavaBoxedShort::new(1), JavaBoxedShort::value_of(1)));
    println!("{}", !same!(JavaBoxedInteger::new(1), JavaBoxedInteger::value_of(1)));
    println!("{}", !same!(JavaBoxedLong::new(1), JavaBoxedLong::value_of(1)));
    println!("{}", !same!(JavaBoxedFloat::new(1.25), JavaBoxedFloat::value_of(1.25)));
    println!("{}", !same!(JavaBoxedDouble::new(1.25), JavaBoxedDouble::value_of(1.25)));
    let owner = JavaBoxedLong::new(1000);
    let view: V = owner.clone().into();
    let escape = || view.clone();
    let later = escape();
    let recovered = JavaBoxedLong::try_from_number(&later).unwrap();
    println!("{}", same!(recovered, owner) && same!(later, view));
    println!("{}", owner.java_equals_object(Some(&view)));
    println!("{}", owner.java_equals_object(Some(&later)));
    let mut longs = HashMap::new(); longs.insert(owner.clone(), 1); longs.insert(JavaBoxedLong::new(1000), 2);
    println!("{}:{}", longs.len(), longs.get(&owner).unwrap());
    let mut doubles = HashMap::new();
    doubles.insert(JavaBoxedDouble::value_of(-0.0), 1); doubles.insert(JavaBoxedDouble::value_of(0.0), 2);
    doubles.insert(JavaBoxedDouble::value_of(f64::NAN), 3);
    doubles.insert(JavaBoxedDouble::value_of(f64::from_bits(0x7ff0000000000001)), 4);
    println!("{}:{}:{}:{}", doubles.len(), doubles.get(&JavaBoxedDouble::value_of(-0.0)).unwrap(),
        doubles.get(&JavaBoxedDouble::value_of(0.0)).unwrap(), doubles.get(&JavaBoxedDouble::value_of(f64::NAN)).unwrap());
    let mut floats = HashMap::new();
    floats.insert(JavaBoxedFloat::value_of(-0.0), 1); floats.insert(JavaBoxedFloat::value_of(0.0), 2);
    floats.insert(JavaBoxedFloat::value_of(f32::NAN), 3);
    floats.insert(JavaBoxedFloat::value_of(f32::from_bits(0x7f800001)), 4);
    println!("{}:{}:{}:{}", floats.len(), floats.get(&JavaBoxedFloat::value_of(-0.0)).unwrap(),
        floats.get(&JavaBoxedFloat::value_of(0.0)).unwrap(), floats.get(&JavaBoxedFloat::value_of(f32::NAN)).unwrap());
}
fn main() {
    fn require_sync<T: Send + Sync>() {}
    require_sync::<JavaBoxedByte>(); require_sync::<JavaBoxedShort>(); require_sync::<JavaBoxedInteger>();
    require_sync::<JavaBoxedLong>(); require_sync::<JavaBoxedFloat>(); require_sync::<JavaBoxedDouble>();
    domain::<JavaLocalNumber>(); domain::<JavaSyncNumber>();
}
