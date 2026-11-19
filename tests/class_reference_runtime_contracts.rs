#[path = "common/mod.rs"]
mod common;

#[test]
fn class_original_reference_runtime_preserves_identity_metadata_and_phantom_views() {
    let translated=new_java2rust::translate_source(
        "class Marker {} interface Shape {} class Probe {static Object pass(Object value){return value;}}",
    );
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "class_original_reference_runtime",
        vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:r#"
mod class_reference_probe {
    use super::*;
    struct NotAValue(std::rc::Rc<std::cell::Cell<i32>>);
    fn send_sync<T:Send+Sync>(){}
    fn nonstatic_phantom<'a>(_:&'a mut i32) {
        let token:JavaClass<&'a mut i32>=JavaClass::literal("Marker");
        let header=java_class_object_header(token);
        let recovered:JavaClass<&'a mut i32>=java_checked_class_token_cast(&header).unwrap();
        assert_eq!(recovered.get_name(),"Marker");
    }
    #[test]
    fn real_class_births_and_all_retags_retain_one_world_identity() {
        send_sync::<JavaClass<NotAValue>>();
        let token=JavaClass::<NotAValue>::literal("Marker");
        let id=token.java_reference_identity();
        assert!(!id.is_null());
        assert_eq!(id,token.clone().java_reference_identity());
        assert_eq!(id,JavaClass::<()>::from_token(&token).java_reference_identity());
        assert_eq!(id,token.retarget::<std::rc::Rc<i32>>().java_reference_identity());
        let unit=JavaClass::<()>::from_token(&token);
        let header=java_class_object_header(token);
        assert_eq!(header.java_reference_identity(),id);
        let sync=header.synchronized_reference().expect("real Class metadata owner is transferable independently of phantom T");
        let alias:JavaClass<NotAValue>=java_checked_class_token_cast(&sync).unwrap();
        assert_eq!(alias.java_reference_identity(),id);
        let legacy:Box<dyn std::any::Any>=Box::new(header.clone());
        let alias:JavaClass<Vec<NotAValue>>=java_checked_class_token_cast(&legacy).unwrap();
        assert_eq!(alias.java_reference_identity(),id);
        assert_eq!(java_erased_any_class_known(&header).unwrap().get_name(),"java.lang.Class");
        assert_eq!(JavaObjectHashQuery::try_from_erased(Some(&header)).unwrap().hash_result().unwrap(),id as usize as i32);
        assert_eq!(java_erased_any_hash_code_result(&header).unwrap(),id as usize as i32);
        let same=java_class_object_header(JavaClass::<i32>::literal("Marker"));
        assert!(JavaObjectEqualsQuery::try_from_erased(Some(&header)).unwrap().matches_result(Some(&same)).unwrap());
        assert!(!JavaObjectEqualsQuery::try_from_erased(Some(&header)).unwrap().matches_result(None).unwrap());
        let mut map=std::collections::HashMap::new();map.insert(unit,7);
        assert_eq!(map.get(&JavaClass::<()>::from_token(&alias)),Some(&7));
        let kept=java_try_retain_reference_identity(legacy.as_ref()).unwrap();drop(legacy);drop(header);drop(sync);drop(alias);drop(same);
        assert_eq!(kept.java_reference_identity(),id);
        assert_eq!(JavaClass::<()>::literal("Marker").java_reference_identity(),id,"strong class-world pool survives every earlier view dropping");
        nonstatic_phantom(&mut 3);
    }
    #[test]
    fn primitive_array_interface_and_enum_metadata_are_preserved() {
        let primitive=JavaClass::<i32>::literal("int");
        let boxed=JavaClass::<()>::literal("java.lang.Integer");
        assert_ne!(primitive.java_reference_identity(),boxed.java_reference_identity());
        for (name,expected) in [("int","int"),("[I","class [I"),("[LMarker;","class [LMarker;"),("Marker","class Marker"),("Shape","interface Shape")] {
            let token=JavaClass::<NotAValue>::literal(name);
            let header=java_class_object_header(token);
            let actual=java_erased_any_object_string_result(&header).unwrap().unwrap();
            let expected:JavaLogicalString=expected.into();assert_eq!(actual,expected);
            let copy:JavaClass<()>=java_checked_class_token_cast(&header).unwrap();
            assert_eq!(copy.get_name(),name);
        }
        static ENUM_CALLS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
        fn constants()->Option<Vec<JavaEnumReference>> {ENUM_CALLS.fetch_add(1,std::sync::atomic::Ordering::SeqCst);Some(Vec::new())}
        let mut token=JavaClass::<NotAValue>::anonymous_literal("Marker$1");
        token.__enum_constants=Some(constants);
        let id=token.java_reference_identity();
        let header=java_class_object_header(token);
        let copy:JavaClass<NotAValue>=java_checked_class_token_cast(&header).unwrap();
        assert_eq!(copy.java_reference_identity(),id);
        assert_eq!(copy.naming_if_known(),Some(("",None)));
        assert_eq!(ENUM_CALLS.load(std::sync::atomic::Ordering::SeqCst),0,"erasure/retag must never execute an enum factory");
        assert_eq!(copy.enum_reference_constants_result().unwrap().unwrap().len(),0);
        assert_eq!(ENUM_CALLS.load(std::sync::atomic::Ordering::SeqCst),1);
    }
    #[test]
    fn missing_identity_and_unknown_membership_are_not_fabricated() {
        let default=JavaClass::<NotAValue>::default();assert!(default.original_reference_identity().is_none());
        assert!(std::panic::catch_unwind(||java_class_object_header(default)).is_err());
        let legacy=JavaClass::<()>::for_name("java.lang.String");
        assert_eq!(legacy.get_name(),"java.lang.String");assert!(legacy.original_reference_identity().is_none());
        let legacy_checked=JavaClass::<()>::for_name_result("java.lang.String").unwrap();assert!(legacy_checked.original_reference_identity().is_none());
        assert!(std::panic::catch_unwind(||java_class_object_header(legacy)).is_err(),"heuristic lookup is not genuine Class birth authority");
        let opaque=JavaErasedValue::new(JavaClass::<()>::default());assert!(java_try_retain_reference_identity(&opaque).is_none());
        let nonclass=JavaErasedValue::from_native_reference(std::sync::Arc::new(JavaPlainObject));
        assert!(java_checked_class_token_cast::<(),_>(&nonclass).unwrap_err().is_instance(&["ClassCastException"]));
        let class=java_class_object_header(JavaClass::<()>::literal("Marker"));
        assert!(!JavaObjectEqualsQuery::try_from_erased(Some(&class)).unwrap().matches_result(Some(&nonclass)).unwrap());
        struct Unknown;
        let unknown=JavaErasedValue::new(Unknown);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||java_checked_class_token_cast::<(),_>(&unknown))).is_err());
        let missing=JavaErasedValue::new(Unknown).with_java_runtime_class(JavaClass::literal("java.lang.Class"));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||java_checked_class_token_cast::<(),_>(&missing))).is_err(),"Class-positive metadata without token remains unsupported");
    }
}
"#}],"test","2021");
}
