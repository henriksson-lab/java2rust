mod probe {
    use std::{any::Any, fmt::Display, rc::Rc};
    use translated::{
        __JavaWildcardClassViewKV, GatkKeyValuePayload, JavaErasedValue, JavaReferenceIdentity,
        JavaString, KV,
    };

    type Payload = Rc<GatkKeyValuePayload>;

    fn payload(label: &str, value: i32) -> Payload {
        Rc::new(GatkKeyValuePayload::new(JavaString::fresh(label), value).unwrap())
    }

    fn boxed_pair<K: Any + Clone, V: Any + Clone>(pair: Rc<KV<K, V>>) -> Option<Box<dyn Any>> {
        Some(Box::new(
            __JavaWildcardClassViewKV::__java_class_view_from_header_erased(pair),
        ))
    }

    fn erased_payload(label: &str, value: i32) -> JavaErasedValue {
        GatkKeyValuePayload::__java_erased_reference_with_object_equals(payload(label, value))
    }

    fn java_text(value: JavaString) -> String {
        String::from_utf16(value.units()).unwrap()
    }

    fn trace(label: &str, value: impl Display) {
        println!(
            "{label}={value}|{}",
            java_text(GatkKeyValuePayload::take_trace().unwrap())
        );
    }

    pub fn run() {
        let key = payload("key", 7);
        let value = payload("value", 11);
        let original = KV::<(), ()>::of(Some(key.clone()), Some(value.clone()));
        let alias = __JavaWildcardClassViewKV::__java_class_view_from_header(original.clone());
        assert_eq!(
            alias.java_reference_identity(),
            original.java_reference_identity()
        );
        trace(
            "getters",
            Rc::ptr_eq(&original.get_key().unwrap(), &key)
                && Rc::ptr_eq(&original.get_value().unwrap(), &value),
        );
        trace(
            "same",
            KV::equals_with_outer(original.clone(), boxed_pair(original.clone())).unwrap(),
        );
        trace(
            "null",
            KV::equals_with_outer(original.clone(), None).unwrap(),
        );
        let foreign = JavaErasedValue::from_native_reference(JavaString::fresh("foreign"));
        trace(
            "foreign",
            KV::equals_with_outer(original.clone(), Some(Box::new(foreign))).unwrap(),
        );
        let generic = KV::<(), ()>::of(
            Some(erased_payload("rightKey", 7)),
            Some(erased_payload("rightValue", 11)),
        );
        trace(
            "generic",
            KV::equals_with_outer(original.clone(), boxed_pair(generic)).unwrap(),
        );
        let different = KV::<(), ()>::of(Some(payload("different", 8)), Some(value.clone()));
        trace(
            "shortCircuit",
            KV::equals_with_outer(original.clone(), boxed_pair(different)).unwrap(),
        );
        trace("hash", original.hash_code().unwrap());
        trace("text", java_text(KV::to_string(&original).unwrap()));
        let empty = KV::<(), ()>::of(None::<Payload>, None::<Payload>);
        trace(
            "nullableGetters",
            empty.get_key().is_none() && empty.get_value().is_none(),
        );
        let erased_empty = KV::<(), ()>::of(None::<JavaErasedValue>, None::<JavaErasedValue>);
        trace(
            "nullableEquals",
            KV::equals_with_outer(empty.clone(), boxed_pair(erased_empty)).unwrap(),
        );
        trace("nullableHash", empty.hash_code().unwrap());
        trace("nullableText", java_text(KV::to_string(&empty).unwrap()));
        let mixed = KV::<(), ()>::of(None::<Payload>, Some(value));
        let erased_mixed =
            KV::<(), ()>::of(None::<JavaErasedValue>, Some(erased_payload("equal", 11)));
        trace(
            "mixed",
            KV::equals_with_outer(mixed, boxed_pair(erased_mixed)).unwrap(),
        );
    }
}

fn main() {
    probe::run();
}
