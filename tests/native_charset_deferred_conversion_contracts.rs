#[path = "common/mod.rs"]
mod common;

#[test]
fn deferred_charset_consumer_protocol_preserves_empty_validation_array_aliases_and_errors() {
    // This oracle uses a real original-Java subclass. The native half below
    // tests only the generic consumer protocol with an independent scripted
    // Rust provider: it is not translated SOURCE Charset factory parity.
    let oracle = include_str!("fixtures/CharsetDeferredConversionOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "CharsetDeferredConversionOriginalProbe",
        &[("tests/fixtures/CharsetDeferredConversionOriginalProbe.java", oracle)],
    );
    // These ordinary builtin operations select the actual production runtime
    // fragments. No authored Java subclass is translated in this test.
    let inventory = r#"import java.nio.charset.Charset;
class DeferredCharsetConsumerInventory {
    static boolean same(String first, String second) { return first == second; }
    static byte[] encode(String text, Charset charset) { return text.getBytes(charset); }
    static String decode(byte[] bytes, Charset charset) { return new String(bytes, charset); }
    static String range(byte[] bytes, int offset, int count, Charset charset) {
        return new String(bytes, offset, count, charset);
    }
}"#;
    let harness = r#"use translated::*;
mod deferred_charset_consumer_protocol {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, PartialEq)]
    enum Event { Resolve, Encode(Vec<u16>), Decode(Vec<u8>) }

    #[derive(Clone)]
    struct Input {
        events: Arc<Mutex<Vec<Event>>>,
        resolution_error: Option<JavaException>,
        conversion_error: Option<JavaException>,
        decode_array: Option<Arc<Mutex<Vec<i8>>>>,
    }
    struct Resolved {
        events: Arc<Mutex<Vec<Event>>>,
        conversion_error: Option<JavaException>,
        decode_array: Option<Arc<Mutex<Vec<i8>>>>,
    }
    impl Input {
        fn new(conversion_error: Option<JavaException>) -> Self {
            Self {
                events: Arc::new(Mutex::new(Vec::new())),
                resolution_error: None,
                conversion_error,
                decode_array: None,
            }
        }
        fn take_events(&self) -> Vec<Event> {
            std::mem::take(&mut *self.events.lock().unwrap())
        }
    }
    impl JavaStringCharsetInput for Input {
        type Resolved = Resolved;
        fn java_string_charset_resolve(&self) -> Result<Resolved, JavaException> {
            self.events.lock().unwrap().push(Event::Resolve);
            if let Some(error) = &self.resolution_error { return Err(error.clone()); }
            Ok(Resolved {
                events: self.events.clone(),
                conversion_error: self.conversion_error.clone(),
                decode_array: self.decode_array.clone(),
            })
        }
    }
    impl JavaResolvedStringCharset for Resolved {
        fn java_string_encode(&self, input: &[u16]) -> Result<Vec<u8>, JavaException> {
            self.events.lock().unwrap().push(Event::Encode(input.to_vec()));
            if let Some(error) = &self.conversion_error { return Err(error.clone()); }
            // Delegate every successful algorithm to the real native profile.
            JavaResolvedStringCharset::java_string_encode(
                &StandardCharsets::UTF_8.java_string_charset_resolve()?, input,
            )
        }
        fn java_string_decode<A: JavaArrayReadInput<i8> + ?Sized>(
            &self, array: &A, range: std::ops::Range<usize>,
        ) -> Result<Vec<u16>, JavaException> {
            if let Some(original) = &self.decode_array {
                // A decoder factory/configuration callback can mutate the
                // original byte[] before the decoder reads it. Retain the
                // same array, without borrowing it across this callback.
                assert_eq!(array.java_arrays_identity(), Some(Arc::as_ptr(original).cast()));
                original.try_lock().expect("array loan crossed conversion callback")[0] = 90;
            }
            let observed = range.clone()
                .map(|index| array.java_arrays_element(index) as u8)
                .collect();
            self.events.lock().unwrap().push(Event::Decode(observed));
            if let Some(error) = &self.conversion_error { return Err(error.clone()); }
            JavaResolvedStringCharset::java_string_decode(
                &StandardCharsets::UTF_8.java_string_charset_resolve()?, array, range,
            )
        }
    }
    fn same_error<T>(result: Result<T, JavaException>, expected: &JavaException) {
        let error = match result { Err(error) => error, Ok(_) => panic!("expected conversion error") };
        assert_eq!(error.reference_identity(), expected.reference_identity());
    }
    fn error_class<T>(result: Result<T, JavaException>, class: &str) {
        let error = match result { Err(error) => error, Ok(_) => panic!("expected validation error") };
        assert!(error.is_instance(&[class]), "{error:?}");
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__deferred_charset_consumer_no_jvm__");
        }
        let signal = JavaException::new("Error", JavaString::fresh("conversion sentinel"));
        let input = Input::new(Some(signal.clone()));
        for units in [Vec::new(), vec![65, 0xd800]] {
            same_error(java_string_get_bytes_result(JavaString::from_units(units.clone()), input.clone()), &signal);
            assert_eq!(input.take_events(), vec![Event::Resolve, Event::Encode(units)]);
        }

        let empty = Vec::<i8>::new();
        assert!(java_string_from_byte_array_with_charset_result(&empty, &input).unwrap().units().is_empty());
        assert_eq!(input.take_events(), vec![Event::Resolve]);
        let bytes = vec![0i8, 65, 66];
        assert!(java_string_from_byte_array_range_with_charset_result(&bytes, 1, 0, &input).unwrap().units().is_empty());
        assert_eq!(input.take_events(), vec![Event::Resolve]);

        same_error(java_string_from_byte_array_with_charset_result(&bytes, &input), &signal);
        assert_eq!(input.take_events(), vec![Event::Resolve, Event::Decode(vec![0, 65, 66])]);
        same_error(java_string_from_byte_array_range_with_charset_result(&bytes, 1, 2, &input), &signal);
        assert_eq!(input.take_events(), vec![Event::Resolve, Event::Decode(vec![65, 66])]);
        for (offset, count) in [(-1, 1), (0, -1), (0, 4), (4, 0), (i32::MAX, i32::MAX)] {
            error_class(java_string_from_byte_array_range_with_charset_result(&bytes, offset, count, &input), "StringIndexOutOfBoundsException");
            assert_eq!(input.take_events(), vec![Event::Resolve]);
        }
        let null_bytes = None::<Arc<Mutex<Vec<i8>>>>;
        error_class(java_string_from_byte_array_with_charset_result(&null_bytes, &input), "NullPointerException");
        assert!(input.take_events().is_empty(), "whole-array length precedes resolution");
        error_class(java_string_from_byte_array_range_with_charset_result(&null_bytes, 0, 0, &input), "NullPointerException");
        assert_eq!(input.take_events(), vec![Event::Resolve]);

        // A protocol resolution error is injected independently from conversion
        // failure. It tests forwarding/priority, not a SOURCE factory callback.
        let validation = JavaException::new("Error", JavaString::fresh("resolution sentinel"));
        let mut rejected = input.clone();
        rejected.resolution_error = Some(validation.clone());
        same_error(java_string_get_bytes_result(JavaString::fresh(""), rejected.clone()), &validation);
        assert_eq!(input.take_events(), vec![Event::Resolve]);
        same_error(java_string_from_byte_array_with_charset_result(&empty, &rejected), &validation);
        assert_eq!(input.take_events(), vec![Event::Resolve]);
        same_error(java_string_from_byte_array_range_with_charset_result(&bytes, -1, 1, &rejected), &validation);
        assert_eq!(input.take_events(), vec![Event::Resolve]);
        same_error(java_string_from_byte_array_range_with_charset_result(&null_bytes, 0, 0, &rejected), &validation);
        assert_eq!(input.take_events(), vec![Event::Resolve]);
        error_class(java_string_from_byte_array_with_charset_result(&null_bytes, &rejected), "NullPointerException");
        assert!(input.take_events().is_empty());

        let original = Arc::new(Mutex::new(vec![65i8]));
        let retained_argument = original.clone();
        // Model already completed argument evaluation: the retained array root
        // is the same allocation, and a later argument mutates its contents.
        original.lock().unwrap()[0] = 66;
        let mut deferred = Input::new(None);
        deferred.decode_array = Some(original.clone());
        let decoded = java_string_from_byte_array_with_charset_result(&retained_argument, &deferred).unwrap();
        assert_eq!(decoded.units(), &[90]);
        assert_eq!(deferred.take_events(), vec![Event::Resolve, Event::Decode(vec![90])]);
        assert_eq!(*original.lock().unwrap(), vec![90]);

        let successful = Input::new(None);
        let first = java_string_get_bytes_result(JavaString::fresh(""), successful.clone()).unwrap();
        let second = java_string_get_bytes_result(JavaString::fresh(""), successful.clone()).unwrap();
        assert!(!Arc::ptr_eq(&first, &second), "empty byte results are fresh arrays");
        assert!(first.lock().unwrap().is_empty() && second.lock().unwrap().is_empty());
        assert_eq!(successful.take_events(), vec![Event::Resolve, Event::Encode(vec![]), Event::Resolve, Event::Encode(vec![])]);
        let encoded = java_string_get_bytes_result(JavaString::from_units(vec![65, 0xe9, 0xd800]), successful.clone()).unwrap();
        assert_eq!(*encoded.lock().unwrap(), vec![65, -61, -87, 63]);
        let decoded = java_string_from_byte_array_with_charset_result(&vec![-61i8, -87], &successful).unwrap();
        assert_eq!(decoded.units(), &[0xe9]);
        assert_eq!(successful.take_events(), vec![Event::Resolve, Event::Encode(vec![65, 0xe9, 0xd800]), Event::Resolve, Event::Decode(vec![195, 169])]);
    }
}
fn main() { deferred_charset_consumer_protocol::check(); println!("consumer-protocol=0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "deferred_charset_consumer_protocol",
        &[new_java2rust::BatchSource::new("DeferredCharsetConsumerInventory.java", inventory)],
        harness,
    );
    assert_eq!(observed.stdout, "consumer-protocol=0\n");
    assert_eq!(observed.stderr, "");
}
