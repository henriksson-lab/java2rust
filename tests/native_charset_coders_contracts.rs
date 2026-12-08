#[path = "common/mod.rs"]
mod common;

#[test]
fn native_builtin_charset_coders_preserve_incremental_state_actions_and_identity() {
    let source = include_str!("fixtures/native_charset_coders/CharsetCodersProbe.java");
    common::verify_java_sources_zero_contract(
        "CharsetCodersProbe",
        &[(
            "tests/fixtures/native_charset_coders/CharsetCodersProbe.java",
            source,
        )],
    );
    let sequence_source = include_str!("fixtures/native_charset_coders/CharsetSequenceProbe.java");
    common::verify_java_sources_zero_contract(
        "CharsetSequenceProbe",
        &[(
            "tests/fixtures/native_charset_coders/CharsetSequenceProbe.java",
            sequence_source,
        )],
    );
    let harness = r#"use translated::*;
mod builtin_coder_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    fn chars(units: &[u16]) -> CharBuffer {
        let buffer = CharBuffer::allocate(units.len() as i32).unwrap();
        for unit in units { buffer.put_char(JavaCodeUnit(*unit)).unwrap(); }
        buffer.flip(); buffer
    }
    fn bytes(values: &[u8]) -> JavaNioByteBuffer {
        let backing = std::sync::Arc::new(std::sync::Mutex::new(values.iter().map(|b| *b as i8).collect()));
        JavaNioByteBuffer::wrap(Some(&backing)).unwrap()
    }
    fn assert_sync<T: Send + Sync>() {}
    fn kernel_boundaries() {
        assert_sync::<JavaSyncCharsetEncoder>();
        assert_sync::<JavaSyncCharsetDecoder>();
        let encoder = java_builtin_charset_new_sync_encoder(JavaBuiltinCoderProfile::Utf8).unwrap();
        let local = JavaLocalCharsetEncoder::from(encoder.clone());
        assert_eq!(encoder.java_reference_identity(), local.java_reference_identity());
        assert_ne!(encoder.java_reference_identity(), java_builtin_charset_new_sync_encoder(JavaBuiltinCoderProfile::Utf8).unwrap().java_reference_identity());
        let alias = encoder.clone();
        alias.on_malformed_input(Some(JavaCodingErrorAction::REPLACE)).unwrap();
        assert_eq!(encoder.malformed_input_action().unwrap(), Some(JavaCodingErrorAction::REPLACE));
        let replacement = std::sync::Arc::new(std::sync::Mutex::new(vec![33i8]));
        encoder.replace_with(Some(&replacement)).unwrap();
        replacement.lock().unwrap()[0] = 63;
        let copy = encoder.replacement().unwrap();
        assert_eq!(*copy.lock().unwrap(), vec![33]);
        copy.lock().unwrap()[0] = 42;
        assert_eq!(*encoder.replacement().unwrap().lock().unwrap(), vec![33]);
        let input = chars(&[0xd800, 65]);
        let output = JavaNioByteBuffer::allocate(0).unwrap();
        assert!(encoder.encode(Some(&input), Some(&output), true).unwrap().is_overflow());
        assert_eq!(input.position(), 0);
        let output = JavaNioByteBuffer::allocate(1).unwrap();
        assert!(encoder.encode(Some(&input), Some(&output), true).unwrap().is_overflow());
        assert_eq!(input.position(), 1);
        assert_eq!(output.get_at(0).unwrap(), 33);
        let output = JavaNioByteBuffer::allocate(1).unwrap();
        assert!(encoder.encode(Some(&input), Some(&output), true).unwrap().is_underflow());
        assert_eq!(input.position(), 2);
        assert_eq!(output.get_at(0).unwrap(), 65);
        encoder.reset().unwrap();
        let readonly = JavaNioByteBuffer::allocate(8).unwrap().as_read_only_buffer();
        let error = encoder.encode(Some(&chars(&[65])), Some(&readonly), true).unwrap_err();
        assert!(error.is_instance(&["java.nio.charset.CoderMalfunctionError"]));
        assert!(error.is_instance(&["java.lang.Error"]));
        assert!(error.get_cause().unwrap().is_instance(&["java.nio.ReadOnlyBufferException"]));
        encoder.reset().unwrap();
        let error = encoder.encode(Some(&chars(&[0xd800])), Some(&readonly), true).unwrap_err();
        assert!(error.is_instance(&["java.nio.ReadOnlyBufferException"]));
        assert!(error.get_cause().is_none());

        let decoder = java_builtin_charset_new_decoder(JavaBuiltinCoderProfile::Utf8).unwrap();
        for (values, length) in [
            (vec![0xc2, 65], 1), (vec![0xe1, 0x80, 65], 2),
            (vec![0xed, 0xa0, 0x80], 3), (vec![0xf0, 0x90, 0x80, 65], 3),
        ] {
            decoder.reset().unwrap();
            let input = bytes(&values); let output = CharBuffer::allocate(4).unwrap();
            let result = decoder.decode(Some(&input), Some(&output), true).unwrap();
            assert!(result.is_malformed()); assert_eq!(result.length().unwrap(), length);
            assert_eq!(input.position(), 0); assert_eq!(output.position(), 0);
        }
        decoder.reset().unwrap();
        let input = bytes(&[0xf0, 0x90, 0x80, 0x80]);
        let small = CharBuffer::allocate(1).unwrap();
        assert!(decoder.decode(Some(&input), Some(&small), true).unwrap().is_overflow());
        assert_eq!(input.position(), 0);
        let output = CharBuffer::allocate(2).unwrap();
        assert!(decoder.decode(Some(&input), Some(&output), true).unwrap().is_underflow());
        assert_eq!(input.position(), 4);
        output.flip(); assert_eq!(output.get().unwrap().as_u16(), 0xd800); assert_eq!(output.get().unwrap().as_u16(), 0xdc00);
        decoder.reset().unwrap();
        let backing = std::sync::Arc::new(std::sync::Mutex::new(vec![0xe0u8 as i8, 0xa0u8 as i8, 0x80u8 as i8]));
        let input = JavaNioByteBuffer::wrap(Some(&backing)).unwrap();
        input.set_limit(2).unwrap();
        let output = CharBuffer::allocate(2).unwrap();
        assert!(decoder.decode(Some(&input), Some(&output), false).unwrap().is_underflow());
        assert_eq!(input.position(), 0);
        backing.lock().unwrap()[2] = 0x81u8 as i8;
        input.set_limit(3).unwrap();
        assert!(decoder.decode(Some(&input), Some(&output), true).unwrap().is_underflow());
        output.flip(); assert_eq!(output.get().unwrap().as_u16(), 0x801);
        decoder.reset().unwrap();
        let readonly_chars = CharBuffer::allocate(4).unwrap().as_read_only_buffer();
        let error = decoder.decode(Some(&bytes(&[65])), Some(&readonly_chars), true).unwrap_err();
        assert!(error.is_instance(&["java.nio.charset.CoderMalfunctionError"]));
        assert!(error.get_cause().unwrap().is_instance(&["java.nio.ReadOnlyBufferException"]));
        decoder.reset().unwrap(); decoder.on_malformed_input(Some(JavaCodingErrorAction::REPLACE)).unwrap();
        let error = decoder.decode(Some(&bytes(&[0xff])), Some(&readonly_chars), true).unwrap_err();
        assert!(error.is_instance(&["java.nio.ReadOnlyBufferException"]));
        assert!(error.get_cause().is_none());

        let utf16 = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::Utf16).unwrap();
        let high = chars(&[0xd800]); let output = JavaNioByteBuffer::allocate(2).unwrap();
        assert!(utf16.encode(Some(&high), Some(&output), false).unwrap().is_underflow());
        assert_eq!(high.position(), 0); assert_eq!(output.position(), 2);
        assert_eq!(output.get_at(0).unwrap() as u8, 0xfe); assert_eq!(output.get_at(1).unwrap() as u8, 0xff);
        utf16.reset().unwrap();
        let empty = chars(&[]); let output = JavaNioByteBuffer::allocate(2).unwrap();
        assert!(utf16.encode(Some(&empty), Some(&output), true).unwrap().is_underflow());
        assert_eq!(output.position(), 0);
        let utf16_decoder = java_builtin_charset_new_decoder(JavaBuiltinCoderProfile::Utf16).unwrap();
        let input = bytes(&[0xff, 0xfe, 65, 0]); let output = CharBuffer::allocate(0).unwrap();
        assert!(utf16_decoder.decode(Some(&input), Some(&output), true).unwrap().is_overflow());
        assert_eq!(input.position(), 2);
        let output = CharBuffer::allocate(1).unwrap();
        assert!(utf16_decoder.decode(Some(&input), Some(&output), true).unwrap().is_underflow());
        output.flip(); assert_eq!(output.get().unwrap().as_u16(), 65);
    }
    fn destination_failure_and_view_state() {
        let source = chars(&[65, 66]);
        source.set_position(1).unwrap();
        let alias = source.clone();
        let duplicate = source.duplicate();
        let readonly = source.as_read_only_buffer();
        assert_eq!(alias.position(), 1); assert_eq!(duplicate.position(), 1);
        duplicate.set_position(0).unwrap().put_char(JavaCodeUnit(90)).unwrap();
        assert_eq!(readonly.get_index(0).unwrap().as_u16(), 90);
        assert_eq!(source.position(), 1);
        readonly.set_position(readonly.limit()).unwrap();
        let error = readonly.put_char(JavaCodeUnit(1)).unwrap_err();
        assert!(error.is_instance(&["java.nio.ReadOnlyBufferException"]));
        assert_eq!(readonly.position(), readonly.limit());
        assert_eq!(source.position(), 1);

        for profile in [JavaBuiltinCoderProfile::UsAscii, JavaBuiltinCoderProfile::Iso8859_1,
            JavaBuiltinCoderProfile::Utf8, JavaBuiltinCoderProfile::Utf16,
            JavaBuiltinCoderProfile::Utf16Be, JavaBuiltinCoderProfile::Utf16Le] {
            let encoder = java_builtin_charset_new_encoder(profile).unwrap();
            let input = chars(&[65]); let output = JavaNioByteBuffer::allocate(8).unwrap().as_read_only_buffer();
            assert_eq!(encoder.encode(Some(&input), Some(&output), true).unwrap_err().class_name(), "java.nio.charset.CoderMalfunctionError");
            let consumed = match profile { JavaBuiltinCoderProfile::Utf8 | JavaBuiltinCoderProfile::Utf16Be | JavaBuiltinCoderProfile::Utf16Le => 1, _ => 0 };
            assert_eq!(input.position(), consumed);
            let decoder = java_builtin_charset_new_decoder(profile).unwrap();
            let input = if matches!(profile,JavaBuiltinCoderProfile::Utf16|JavaBuiltinCoderProfile::Utf16Be|JavaBuiltinCoderProfile::Utf16Le) { bytes(&[65,0]) } else { bytes(&[65]) };
            let output = CharBuffer::allocate(8).unwrap().as_read_only_buffer();
            assert_eq!(decoder.decode(Some(&input), Some(&output), true).unwrap_err().class_name(), "java.nio.charset.CoderMalfunctionError");
            let consumed = if matches!(profile,JavaBuiltinCoderProfile::Utf16|JavaBuiltinCoderProfile::Utf16Be|JavaBuiltinCoderProfile::Utf16Le) {2} else if profile==JavaBuiltinCoderProfile::Utf8 {1} else {0};
            assert_eq!(input.position(), consumed);
            let encoder = java_builtin_charset_new_encoder(profile).unwrap();
            let empty = chars(&[]).as_read_only_buffer();
            assert!(encoder.encode(Some(&empty), None, true).unwrap().is_underflow());
            let decoder = java_builtin_charset_new_decoder(profile).unwrap();
            let empty = JavaNioByteBuffer::allocate_direct(0).unwrap();
            assert!(decoder.decode(Some(&empty), None, true).unwrap().is_underflow());
        }
        let encoder = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::Utf8).unwrap();
        let input = chars(&[65]).as_read_only_buffer();
        let error = encoder.encode(Some(&input), None, true).unwrap_err();
        assert_eq!(input.position(),1);
        let cause = error.get_cause().unwrap();
        let message = cause.get_message_result().unwrap().unwrap();
        assert_eq!(JavaTextView::java_text_view(&message).units(), "Cannot invoke \"java.nio.ByteBuffer.hasRemaining()\" because \"dst\" is null".encode_utf16().collect::<Vec<_>>().as_slice());

        let encoder = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::Utf8).unwrap();
        let input = chars(&[0xd800,0xdc00]).as_read_only_buffer();
        let error = encoder.encode(Some(&input),None,true).unwrap_err();
        assert_eq!(error.class_name(), "java.nio.charset.CoderMalfunctionError");
        assert_eq!(input.position(),2);

        let encoder = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::UsAscii).unwrap();
        let input = chars(&[0xd800]); let output = JavaNioByteBuffer::allocate(0).unwrap();
        assert!(encoder.encode(Some(&input),Some(&output),false).unwrap().is_overflow());
        encoder.reset().unwrap(); let output = JavaNioByteBuffer::allocate_direct(0).unwrap();
        assert!(encoder.encode(Some(&input),Some(&output),false).unwrap().is_underflow());
        let decoder = java_builtin_charset_new_decoder(JavaBuiltinCoderProfile::UsAscii).unwrap();
        let input = bytes(&[0xff]); let output = CharBuffer::allocate(0).unwrap();
        assert!(decoder.decode(Some(&input),Some(&output),false).unwrap().is_overflow());
        decoder.reset().unwrap(); let input = input.as_read_only_buffer();
        assert!(decoder.decode(Some(&input),Some(&output),false).unwrap().is_malformed());
    }
    #[derive(Clone)]
    struct CheckedSequence {
        calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        text: Option<JavaString>,
        failure: Option<JavaException>,
    }
    impl JavaReferenceIdentity for CheckedSequence {
        fn java_reference_identity(&self) -> *const () {
            std::sync::Arc::as_ptr(&self.calls).cast()
        }
    }
    impl JavaSequenceAccess for CheckedSequence {
        type Slice = Self;
        fn java_sequence_length_result(&self) -> Result<i32, JavaException> { panic!("canEncode must use toString") }
        fn java_sequence_char_at_result(&self, _: i32) -> Result<JavaCodeUnit, JavaException> { panic!("canEncode must use toString") }
        fn java_sequence_sub_sequence_result(&self, _: i32, _: i32) -> Result<Option<Self>, JavaException> { panic!("canEncode must use toString") }
        fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            match &self.failure { Some(error) => Err(error.clone()), None => Ok(self.text.clone()) }
        }
        fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
    }
    impl<C: JavaSequenceAccess> JavaSequenceProvider<C> for CheckedSequence {
        fn java_provider_length_result(&self) -> Result<i32, JavaException> { panic!("canEncode must use toString") }
        fn java_provider_char_at_result(&self, _: i32) -> Result<JavaCodeUnit, JavaException> { panic!("canEncode must use toString") }
        fn java_provider_sub_sequence_result(&self, _: i32, _: i32) -> Result<Option<C>, JavaException> { panic!("canEncode must use toString") }
        fn java_provider_text_result(&self) -> Result<Option<JavaString>, JavaException> { self.java_sequence_text_result() }
        fn java_provider_original_reference(&self) -> Box<dyn std::any::Any> { self.java_sequence_original_reference() }
    }
    fn message_is(error: &JavaException, expected: &str) {
        let text = error.get_message_result().unwrap().unwrap();
        assert_eq!(JavaTextView::java_text_view(&text).units(), expected.encode_utf16().collect::<Vec<_>>().as_slice());
    }
    fn sequence_inputs_and_convenience_growth() {
        let sync_encoder = java_builtin_charset_new_sync_encoder(JavaBuiltinCoderProfile::Utf8).unwrap();
        let local_encoder = JavaLocalCharsetEncoder::from(sync_encoder.clone());
        let local: JavaLocalCharSequence = JavaString::intern_literal("A").into();
        let sync: JavaSyncCharSequence = JavaString::intern_literal("A").into();
        assert!(local_encoder.can_encode_sequence(Some(&local)).unwrap());
        assert!(sync_encoder.can_encode_sequence(Some(&sync)).unwrap());
        let nullable: Option<JavaLocalCharSequence> = Some(local.clone());
        assert!(sync_encoder.can_encode_sequence(nullable.as_ref()).unwrap());
        let missing: Option<&JavaSyncCharSequence> = None;
        let error = local_encoder.can_encode_sequence(missing).unwrap_err();
        message_is(&error, "Cannot invoke \"java.lang.CharSequence.toString()\" because \"cs\" is null");

        let input = chars(&[120, 65, 121]);
        input.set_position(1).unwrap(); input.set_limit(2).unwrap();
        let sync_input: JavaSyncCharSequence = input.clone().into();
        let local_input = JavaLocalCharSequence::from(sync_input.clone());
        assert!(sync_encoder.can_encode_sequence(Some(&sync_input)).unwrap());
        assert!(local_encoder.can_encode_sequence(Some(&local_input)).unwrap());
        assert_eq!(input.position(), 1); assert_eq!(input.limit(), 2);
        input.put_char(JavaCodeUnit(66)).unwrap(); input.set_position(1).unwrap();
        assert!(sync_encoder.can_encode_sequence(Some(&local_input)).unwrap());
        assert_eq!(input.position(), 1);

        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let sequence = CheckedSequence { calls: calls.clone(), text: Some(JavaString::intern_literal("A")), failure: None };
        let local_source = JavaLocalCharSequence::from_provider(sequence.clone());
        let sync_source = JavaSyncCharSequence::from_synchronized_provider(sequence.clone());
        sync_encoder.on_malformed_input(Some(JavaCodingErrorAction::IGNORE)).unwrap();
        sync_encoder.on_unmappable_character(Some(JavaCodingErrorAction::REPLACE)).unwrap();
        assert!(local_encoder.can_encode_sequence(Some(&local_source)).unwrap());
        assert!(sync_encoder.can_encode_sequence(Some(&sync_source)).unwrap());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        let malformed = CheckedSequence { text: Some(JavaString::from_units(vec![0xd800])), ..sequence.clone() };
        assert!(!local_encoder.can_encode_sequence(Some(&malformed)).unwrap());
        assert_eq!(sync_encoder.malformed_input_action().unwrap(), Some(JavaCodingErrorAction::IGNORE));
        assert_eq!(sync_encoder.unmappable_character_action().unwrap(), Some(JavaCodingErrorAction::REPLACE));

        let end_input = chars(&[65]); let end_output = JavaNioByteBuffer::allocate(8).unwrap();
        assert!(sync_encoder.encode(Some(&end_input), Some(&end_output), true).unwrap().is_underflow());
        let before = calls.load(std::sync::atomic::Ordering::SeqCst);
        let error = local_encoder.can_encode_sequence(Some(&local_source)).unwrap_err();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), before + 1);
        message_is(&error, "Current state = CODING_END, new state = CODING");
        let sentinel = JavaException::from_constructor("java.lang.RuntimeException", Some(JavaString::intern_literal("sequence sentinel")), None);
        let throwing = CheckedSequence { failure: Some(sentinel.clone()), ..sequence.clone() };
        let error = sync_encoder.can_encode_sequence(Some(&throwing)).unwrap_err();
        assert_eq!(error.reference_identity(), sentinel.reference_identity());
        let null_text = CheckedSequence { text: None, ..sequence.clone() };
        let error = local_encoder.can_encode_sequence(Some(&null_text)).unwrap_err();
        message_is(&error, "Cannot invoke \"java.lang.CharSequence.length()\" because \"csq\" is null");
        let error = sync_encoder.encode(Some(&chars(&[])), Some(&end_output), false).unwrap_err();
        message_is(&error, "Current state = CODING_END, new state = CODING");

        let euro = chars(&[0x20ac]);
        let encoded = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::Utf8).unwrap().encode_buffer(Some(&euro)).unwrap();
        assert_eq!(euro.position(), 1); assert_eq!(encoded.remaining(), 3);
        assert_eq!((encoded.get().unwrap() as u8, encoded.get().unwrap() as u8, encoded.get().unwrap() as u8), (0xe2, 0x82, 0xac));
        let encoded = java_builtin_charset_new_encoder(JavaBuiltinCoderProfile::Utf16).unwrap().encode_buffer(Some(&chars(&[65]))).unwrap();
        assert_eq!(encoded.remaining(), 4);
        assert_eq!((encoded.get().unwrap() as u8, encoded.get().unwrap() as u8, encoded.get().unwrap() as u8, encoded.get().unwrap() as u8), (0xfe, 0xff, 0, 65));
        let decoder = java_builtin_charset_new_decoder(JavaBuiltinCoderProfile::Utf16).unwrap();
        decoder.on_malformed_input(Some(JavaCodingErrorAction::REPLACE)).unwrap();
        let odd = bytes(&[0]); let decoded = decoder.decode_buffer(Some(&odd)).unwrap();
        assert_eq!(odd.position(), 1); assert_eq!(decoded.remaining(), 1);
        assert_eq!(decoded.get().unwrap().as_u16(), 0xfffd);
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_builtin_coders_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(CharsetCodersProbe::run().code(), 0);
        assert_eq!(CharsetSequenceProbe::run().code(), 0);
        kernel_boundaries();
        destination_failure_and_view_state();
        sequence_inputs_and_convenience_growth();
    }
}
fn main() { builtin_coder_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_charset_coders",
        &[
            new_java2rust::BatchSource::new("CharsetCodersProbe.java", source),
            new_java2rust::BatchSource::new("CharsetSequenceProbe.java", sequence_source),
        ],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
