use super::*;

#[test]
fn all_six_original_numeric_headers_keep_identity_operations_and_sync_roundtrips() {
    let body = r#"
mod native_numeric_erasure_probe {
use super::*;
fn equal(left: &JavaErasedValue, right: Option<&JavaErasedValue>) -> bool {
    JavaObjectEqualsQuery::try_from_erased(Some(left)).expect("typed original equals capability")
        .matches_result(right).unwrap()
}
fn hash(value: &JavaErasedValue) -> i32 {
    JavaObjectHashQuery::try_from_erased(Some(value)).expect("typed original hash capability")
        .hash_result().unwrap()
}
macro_rules! check_wrapper {
    ($ty:ty, $factory:ident, $value:expr) => {{
        let original=<$ty>::new($value);
        let identity=original.java_reference_identity() as usize;
        let local=JavaErasedValue::$factory(original.clone());
        let copied=local.clone();
        assert_eq!(local.java_reference_identity() as usize,identity);
        assert_eq!(copied.java_reference_identity() as usize,identity);
        let recovered=copied.try_downcast_clone::<$ty>().unwrap();
        assert_eq!(recovered.java_reference_identity() as usize,identity);
        assert!(equal(&local,Some(&copied)));
        assert!(!equal(&local,None));
        assert_eq!(hash(&local),original.java_hash());
        let other=<$ty>::new($value);
        assert_ne!(other.java_reference_identity() as usize,identity,"new wrapper is a distinct original");
        let same_value=JavaErasedValue::$factory(other);
        assert!(equal(&local,Some(&same_value)),"Java wrapper equals is value-based within its class");
        assert_eq!(hash(&local),hash(&same_value));
        let synchronized=JavaSyncErasedReference::$factory(original);
        assert_eq!(synchronized.java_reference_identity() as usize,identity);
        std::thread::Builder::new().stack_size(8*1024*1024).spawn(move || {
            let view=synchronized.local_view();
            assert_eq!(view.java_reference_identity() as usize,identity);
            let roundtrip=view.synchronized_reference().expect("existing original Sync owner");
            assert_eq!(roundtrip.java_reference_identity() as usize,identity);
            let recovered=roundtrip.local_view().try_downcast_clone::<$ty>().unwrap();
            assert_eq!(recovered.java_reference_identity() as usize,identity);
            assert_eq!(hash(&view),recovered.java_hash());
            assert!(equal(&view,Some(&roundtrip.local_view())));
        }).unwrap().join().unwrap();
    }};
}
pub fn run() {
    check_wrapper!(JavaBoxedByte,from_java_boxed_byte_with_object_equals,7);
    check_wrapper!(JavaBoxedShort,from_java_boxed_short_with_object_equals,1000);
    check_wrapper!(JavaBoxedInteger,from_java_boxed_integer_with_object_equals,1000);
    check_wrapper!(JavaBoxedLong,from_java_boxed_long_with_object_equals,1000);
    check_wrapper!(JavaBoxedFloat,from_java_boxed_float_with_object_equals,2.5);
    check_wrapper!(JavaBoxedDouble,from_java_boxed_double_with_object_equals,2.5);
    // Numerically equal values are not equal Java objects across wrapper classes.
    let classes=vec![
        JavaErasedValue::from_java_boxed_byte_with_object_equals(JavaBoxedByte::new(1)),
        JavaErasedValue::from_java_boxed_short_with_object_equals(JavaBoxedShort::new(1)),
        JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::new(1)),
        JavaErasedValue::from_java_boxed_long_with_object_equals(JavaBoxedLong::new(1)),
        JavaErasedValue::from_java_boxed_float_with_object_equals(JavaBoxedFloat::new(1.0)),
        JavaErasedValue::from_java_boxed_double_with_object_equals(JavaBoxedDouble::new(1.0)),
    ];
    for (i,left) in classes.iter().enumerate() {
        for (j,right) in classes.iter().enumerate() { assert_eq!(equal(left,Some(right)),i==j); }
    }
    let positive=JavaErasedValue::from_java_boxed_float_with_object_equals(JavaBoxedFloat::new(0.0));
    let negative=JavaErasedValue::from_java_boxed_float_with_object_equals(JavaBoxedFloat::new(-0.0));
    assert!(!equal(&positive,Some(&negative)));assert_eq!(hash(&positive),0);assert_eq!(hash(&negative),i32::MIN);
    let nan1=JavaErasedValue::from_java_boxed_float_with_object_equals(JavaBoxedFloat::new(f32::from_bits(0x7fc00001)));
    let nan2=JavaErasedValue::from_java_boxed_float_with_object_equals(JavaBoxedFloat::new(f32::from_bits(0x7fc02001)));
    assert!(equal(&nan1,Some(&nan2)));assert_eq!(hash(&nan1),0x7fc00000);assert_eq!(hash(&nan1),hash(&nan2));
    let positive=JavaErasedValue::from_java_boxed_double_with_object_equals(JavaBoxedDouble::new(0.0));
    let negative=JavaErasedValue::from_java_boxed_double_with_object_equals(JavaBoxedDouble::new(-0.0));
    assert!(!equal(&positive,Some(&negative)));assert_eq!(hash(&positive),0);assert_eq!(hash(&negative),i32::MIN);
    let nan3=JavaErasedValue::from_java_boxed_double_with_object_equals(JavaBoxedDouble::new(f64::from_bits(0x7ff8000000000001)));
    let nan4=JavaErasedValue::from_java_boxed_double_with_object_equals(JavaBoxedDouble::new(f64::from_bits(0x7ff8000000001001)));
    assert!(equal(&nan3,Some(&nan4)));assert_eq!(hash(&nan3),0x7ff80000);assert_eq!(hash(&nan3),hash(&nan4));
    assert!(!equal(&nan1,Some(&nan3)),"Float and Double NaN retain different Java classes");
}
}
fn main(){native_numeric_erasure_probe::run();}
"#;
    // A shared static List plus an actual selected query requires retained
    // native collection runtime. A returned empty ArrayList alone can lower
    // to a plain Vec and legitimately requests no collection support.
    let translation = crate::translate_source("import java.util.*; class ListQueryRuntimeAnchor { static final List<String> values=new ArrayList<String>(); static boolean contains(String query){ return values.contains(query); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    assert!(translation.rust.contains("pub fn java_native_list_index_of_object_query_result"));
    let source = format!("{}\n{body}", translation.rust);
    let stem = format!("native_numeric_erasure_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let directory = std::env::temp_dir().join(stem);
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("probe.rs");let binary=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles() {
        let export=directory.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","native_numeric_erasure_probe"]).args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
