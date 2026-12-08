//! Isolated tests of the actual native Throwable record and its checked text cap.
//! Text/Class adapters and the typed owner dispatcher are boundary helpers;
//! SOURCE producer endpoint admission and whole generated-crate parity are
//! verified separately. All helpers remain in this probe-local module.
mod native_throwable_virtual_text_probe {
    #![allow(dead_code)]
    use std::borrow::Cow;
    use std::sync::{Arc, Mutex};
    #[derive(Clone, Default, Debug, PartialEq, Eq)]
    pub struct JavaUtf16(Vec<u16>);
    impl JavaUtf16 {
        fn from_scalar(s: &str) -> Self {
            Self(s.encode_utf16().collect())
        }
        fn from_units(v: Vec<u16>) -> Self {
            Self(v)
        }
        fn push_text(&mut self, other: &Self) {
            self.0.extend_from_slice(&other.0);
        }
    }
    impl From<&str> for JavaUtf16 {
        fn from(s: &str) -> Self {
            Self::from_scalar(s)
        }
    }
    impl From<String> for JavaUtf16 {
        fn from(s: String) -> Self {
            Self::from_scalar(&s)
        }
    }
    type JavaExceptionText = JavaUtf16;
    trait JavaTextView {
        fn java_text_view(&self) -> Cow<'_, JavaUtf16>;
    }
    impl JavaTextView for JavaUtf16 {
        fn java_text_view(&self) -> Cow<'_, JavaUtf16> {
            Cow::Borrowed(self)
        }
    }
    trait JavaAppendValue {
        fn into_java_append_string(self) -> JavaUtf16;
    }
    pub struct JavaClass<T>(std::marker::PhantomData<T>);
    impl<T> JavaClass<T> {
        fn literal(_: &'static str) -> Self {
            Self(std::marker::PhantomData)
        }
    }
    fn java_exception_runtime_name(s: &'static str) -> &'static str {
        s
    }
    fn java_exception_is_subtype(a: &str, b: &str) -> bool {
        a == b
    }
    fn java_exception_text_from_utf16(s: JavaUtf16) -> JavaUtf16 {
        s
    }
    fn java_exception_text_literal(s: &str) -> JavaExceptionText {
        JavaUtf16::from_scalar(s)
    }
    fn java_exception_text_value(class: &str, message: Option<JavaUtf16>) -> JavaUtf16 {
        let mut text = JavaUtf16::from_scalar(class);
        if let Some(message) = message {
            text.push_text(&JavaUtf16::from_scalar(": "));
            text.push_text(&message);
        }
        text
    }
    include!("../src/java_exception.rs");
    impl std::fmt::Display for JavaException {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{:?}", self.to_string())
        }
    }
    #[derive(Clone)]
    enum Behavior {
        Inherit,
        Text(Vec<u16>),
        Null,
        Throw,
        ReenterInitializedCause,
    }
    struct Owner {
        base: JavaException,
        slots: [Behavior; 3],
        trace: Mutex<Vec<JavaThrowableTextOperation>>,
        thrown: JavaException,
    }
    fn export(owner: &Arc<Owner>) -> JavaException {
        owner
            .base
            .clone()
            .with_original_source_owner_and_virtual_text(
                owner.clone(),
                test_owner_virtual_text_dispatch,
            )
    }
    fn test_owner_virtual_text_dispatch(
        owner: &dyn std::any::Any,
        slot: JavaThrowableTextOperation,
    ) -> Result<Option<JavaExceptionText>, JavaException> {
        let owner = owner
            .downcast_ref::<Arc<Owner>>()
            .expect("native SOURCE Throwable dispatcher header invariant")
            .clone();
        owner.trace.lock().unwrap().push(slot);
        let selected = match slot {
            JavaThrowableTextOperation::ToString => 0,
            JavaThrowableTextOperation::GetLocalizedMessage => 1,
            JavaThrowableTextOperation::GetMessage => 2,
        };
        match &owner.slots[selected] {
            Behavior::Inherit => match slot {
                JavaThrowableTextOperation::ToString => {
                    export(&owner).base_to_string_result().map(Some)
                }
                JavaThrowableTextOperation::GetLocalizedMessage => {
                    export(&owner).base_get_localized_message_result()
                }
                JavaThrowableTextOperation::GetMessage => export(&owner).base_get_message_result(),
            },
            Behavior::Text(units) => Ok(Some(JavaUtf16(units.clone()))),
            Behavior::Null => Ok(None),
            Behavior::Throw => Err(owner.thrown.clone()),
            Behavior::ReenterInitializedCause => {
                let original = export(&owner);
                assert!(original.cause.get().is_some());
                let nested = original.init_cause_result(None).unwrap_err();
                assert_eq!(nested.class_name(), "IllegalStateException");
                assert_eq!(
                    nested.get_message(),
                    expected("Can't overwrite cause with a null")
                );
                assert_eq!(
                    nested.get_cause().unwrap().reference_identity(),
                    original.reference_identity()
                );
                Ok(expected("reentrant virtual text"))
            }
        }
    }
    fn owner(slots: [Behavior; 3]) -> Arc<Owner> {
        Arc::new(Owner {
            base: JavaException::new("Known", "stored"),
            slots,
            trace: Mutex::new(vec![]),
            thrown: JavaException::new("CallbackFailure", "sentinel"),
        })
    }
    fn expected(s: &str) -> Option<JavaExceptionText> {
        Some(JavaUtf16::from_scalar(s))
    }
    #[test]
    fn native_defaults_and_three_slot_fallback_descend_without_recursion() {
        use JavaThrowableTextOperation::*;
        let native = JavaException::new("Native", "stored");
        assert_eq!(
            native.to_string_result().unwrap(),
            expected("Native: stored")
        );
        assert_eq!(
            native.get_localized_message_result().unwrap(),
            expected("stored")
        );
        let source = owner([
            Behavior::Inherit,
            Behavior::Inherit,
            Behavior::Text("virtual".encode_utf16().collect()),
        ]);
        let exported = export(&source);
        assert_eq!(
            exported.to_string_result().unwrap(),
            expected("Known: virtual")
        );
        assert_eq!(
            *source.trace.lock().unwrap(),
            vec![ToString, GetLocalizedMessage, GetMessage]
        );
        source.trace.lock().unwrap().clear();
        assert_eq!(
            exported.base_to_string_result().unwrap(),
            JavaUtf16::from_scalar("Known: virtual")
        );
        assert_eq!(
            *source.trace.lock().unwrap(),
            vec![GetLocalizedMessage, GetMessage]
        );
        source.trace.lock().unwrap().clear();
        assert_eq!(
            exported.base_get_localized_message_result().unwrap(),
            expected("virtual")
        );
        assert_eq!(*source.trace.lock().unwrap(), vec![GetMessage]);
        source.trace.lock().unwrap().clear();
        assert_eq!(
            exported.base_get_message_result().unwrap(),
            expected("stored")
        );
        assert!(source.trace.lock().unwrap().is_empty());

        for (localized, text) in [
            (
                Behavior::Text("localized override".encode_utf16().collect()),
                "Known: localized override",
            ),
            (Behavior::Null, "Known"),
        ] {
            let source = owner([Behavior::Inherit, localized, Behavior::Throw]);
            assert_eq!(export(&source).to_string_result().unwrap(), expected(text));
            assert_eq!(
                *source.trace.lock().unwrap(),
                vec![ToString, GetLocalizedMessage],
                "the localized override suppresses the deeper getMessage call",
            );
        }
    }
    #[test]
    fn cause_boundary_is_deferred_once_preserves_null_raw_utf16_and_original_identity() {
        use JavaThrowableTextOperation::*;
        let source = owner([
            Behavior::Text(vec![0xd800, 0, 0xdc00]),
            Behavior::Throw,
            Behavior::Throw,
        ]);
        let cause = export(&source);
        assert!(source.trace.lock().unwrap().is_empty());
        let direct = JavaException::from_initialized_cause_constructor(
            "Wrapper",
            expected("explicit"),
            Some(cause.clone()),
        );
        assert_eq!(direct.get_message(), expected("explicit"));
        assert!(source.trace.lock().unwrap().is_empty());
        let wrapper =
            JavaException::from_cause_constructor_result("Wrapper", Some(cause.clone())).unwrap();
        assert_eq!(
            wrapper.get_message(),
            Some(JavaUtf16(vec![0xd800, 0, 0xdc00]))
        );
        assert_eq!(
            wrapper.get_cause().unwrap().reference_identity(),
            cause.reference_identity()
        );
        assert_eq!(*source.trace.lock().unwrap(), vec![ToString]);
        let null = owner([Behavior::Null, Behavior::Throw, Behavior::Throw]);
        let wrapper =
            JavaException::from_cause_constructor_result("Wrapper", Some(export(&null))).unwrap();
        assert_eq!(wrapper.get_message(), None);
        assert!(wrapper.get_cause().is_some());
        assert_eq!(*null.trace.lock().unwrap(), vec![ToString]);
        let wrapper = JavaException::from_cause_constructor_result("Wrapper", None).unwrap();
        assert_eq!(wrapper.get_message(), None);
        assert_eq!(wrapper.get_cause(), None);
        assert!(
            wrapper.init_cause_result(None).is_err(),
            "null cause is initialized, not open"
        );
    }
    #[test]
    fn every_virtual_slot_can_propagate_exact_java_exception_identity() {
        for thrown_slot in 0..3 {
            let mut slots = [Behavior::Inherit, Behavior::Inherit, Behavior::Inherit];
            slots[thrown_slot] = Behavior::Throw;
            let source = owner(slots);
            let expected = source.thrown.reference_identity();
            let error =
                JavaException::from_cause_constructor_result("Wrapper", Some(export(&source)))
                    .unwrap_err();
            assert_eq!(error.reference_identity(), expected);
            assert_eq!(source.trace.lock().unwrap().len(), thrown_slot + 1);
        }
    }
    #[test]
    fn missing_source_endpoint_is_native_invariant_and_export_has_no_owner_backedge() {
        let source = owner([Behavior::Inherit, Behavior::Inherit, Behavior::Inherit]);
        let weak = Arc::downgrade(&source);
        let exported = export(&source);
        assert_eq!(Arc::strong_count(&source), 2);
        drop(source);
        assert!(weak.upgrade().is_some());
        drop(exported);
        assert!(weak.upgrade().is_none());
        let opaque =
            JavaException::new("Opaque", "stored").with_original_source_owner(Arc::new(7u32));
        let failure =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| opaque.to_string_result()))
                .unwrap_err();
        let text = failure.downcast_ref::<String>().unwrap();
        assert!(text.contains("native SOURCE Throwable invariant"));
        let wrong_header = JavaException::new("Opaque", "stored")
            .with_original_source_owner_and_virtual_text(
                Arc::new(7u32),
                test_owner_virtual_text_dispatch,
            );
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wrong_header.to_string_result()
        }))
        .unwrap_err();
        let text = failure.downcast_ref::<String>().unwrap();
        assert!(text.contains("dispatcher header invariant"));
    }
    #[test]
    fn same_owner_reexports_preserve_the_first_registered_dispatcher_without_callbacks() {
        let source = owner([
            Behavior::Text("original virtual text".encode_utf16().collect()),
            Behavior::Throw,
            Behavior::Throw,
        ]);
        let exported = export(&source);
        let legacy = exported.clone().with_original_source_owner(source.clone());
        fn replacement(
            _: &dyn std::any::Any,
            _: JavaThrowableTextOperation,
        ) -> Result<Option<JavaExceptionText>, JavaException> {
            panic!("a later export must not replace the first certified dispatcher")
        }
        let checked = legacy
            .clone()
            .with_original_source_owner_and_virtual_text(source.clone(), replacement);
        assert!(source.trace.lock().unwrap().is_empty());
        assert_eq!(
            legacy.to_string_result().unwrap(),
            expected("original virtual text")
        );
        assert_eq!(
            checked.to_string_result().unwrap(),
            expected("original virtual text")
        );
        assert_eq!(
            *source.trace.lock().unwrap(),
            vec![JavaThrowableTextOperation::ToString; 2]
        );
        assert_eq!(legacy.reference_identity(), checked.reference_identity());

        let fresh = owner([
            Behavior::Text("newly certified".encode_utf16().collect()),
            Behavior::Throw,
            Behavior::Throw,
        ]);
        let legacy = fresh.base.clone().with_original_source_owner(fresh.clone());
        let checked = legacy.with_original_source_owner_and_virtual_text(
            fresh.clone(),
            test_owner_virtual_text_dispatch,
        );
        assert!(fresh.trace.lock().unwrap().is_empty());
        assert_eq!(
            checked.to_string_result().unwrap(),
            expected("newly certified")
        );
    }
    #[test]
    fn overwrite_cause_error_uses_checked_virtual_nullable_text_and_retains_receiver() {
        use JavaThrowableTextOperation::ToString;
        let target = JavaException::from_initialized_cause_constructor("Target", None, None);
        let target_identity = target.reference_identity();
        let raw = vec![0xd800, 0, 0xdc00];
        for (behavior, suffix) in [
            (Behavior::Text(raw.clone()), JavaUtf16(raw)),
            (Behavior::Null, JavaUtf16::from_scalar("null")),
        ] {
            let source = owner([behavior, Behavior::Throw, Behavior::Throw]);
            let error = target.init_cause_result(Some(export(&source))).unwrap_err();
            let mut message = JavaUtf16::from_scalar("Can't overwrite cause with ");
            message.push_text(&suffix);
            assert_eq!(error.class_name(), "IllegalStateException");
            assert_eq!(error.get_message(), Some(message));
            assert_eq!(
                error.get_cause().unwrap().reference_identity(),
                target_identity
            );
            assert_eq!(*source.trace.lock().unwrap(), vec![ToString]);
            assert_eq!(
                target.get_cause(),
                None,
                "failure must not change initialized null"
            );
        }
        let null = target.init_cause_result(None).unwrap_err();
        assert_eq!(
            null.get_message(),
            expected("Can't overwrite cause with a null")
        );
        assert_eq!(
            null.get_cause().unwrap().reference_identity(),
            target_identity
        );
        let throwing = owner([Behavior::Throw, Behavior::Throw, Behavior::Throw]);
        let error = target
            .init_cause_result(Some(export(&throwing)))
            .unwrap_err();
        assert_eq!(
            error.reference_identity(),
            throwing.thrown.reference_identity()
        );
        assert_eq!(*throwing.trace.lock().unwrap(), vec![ToString]);
        assert_eq!(target.get_cause(), None);

        let fresh = JavaException::from_open_cause_constructor("Fresh", None);
        let source = owner([Behavior::Throw, Behavior::Throw, Behavior::Throw]);
        let cause = export(&source);
        assert_eq!(
            fresh
                .init_cause_result(Some(cause.clone()))
                .unwrap()
                .reference_identity(),
            fresh.reference_identity(),
        );
        assert_eq!(
            fresh.get_cause().unwrap().reference_identity(),
            cause.reference_identity()
        );
        assert!(
            source.trace.lock().unwrap().is_empty(),
            "successful initialization never renders its cause"
        );
    }

    #[test]
    fn overwrite_precedes_self_causation_and_callbacks_can_reenter_shared_cause_state() {
        use JavaThrowableTextOperation::ToString;
        let source = owner([
            Behavior::ReenterInitializedCause,
            Behavior::Throw,
            Behavior::Throw,
        ]);
        let target = export(&source);
        // An open self-cause is rejected without rendering any virtual text.
        let self_error = target.init_cause_result(Some(target.clone())).unwrap_err();
        assert_eq!(self_error.class_name(), "IllegalArgumentException");
        assert_eq!(
            self_error.get_cause().unwrap().reference_identity(),
            target.reference_identity()
        );
        assert!(source.trace.lock().unwrap().is_empty());
        assert_eq!(
            target.init_cause_result(None).unwrap().reference_identity(),
            target.reference_identity()
        );
        // Once initialized, overwrite validation renders the self argument and
        // the callback can query/initCause the same shared state without a loan.
        let overwrite = target.init_cause_result(Some(target.clone())).unwrap_err();
        assert_eq!(overwrite.class_name(), "IllegalStateException");
        assert_eq!(
            overwrite.get_message(),
            expected("Can't overwrite cause with reentrant virtual text")
        );
        assert_eq!(
            overwrite.get_cause().unwrap().reference_identity(),
            target.reference_identity()
        );
        assert_eq!(*source.trace.lock().unwrap(), vec![ToString]);
        assert_eq!(target.get_cause(), None);

        let source = owner([Behavior::Throw, Behavior::Throw, Behavior::Throw]);
        let target = export(&source);
        target.init_cause_result(None).unwrap();
        let error = target.init_cause_result(Some(target.clone())).unwrap_err();
        assert_eq!(
            error.reference_identity(),
            source.thrown.reference_identity()
        );
        assert_eq!(*source.trace.lock().unwrap(), vec![ToString]);
    }
}
