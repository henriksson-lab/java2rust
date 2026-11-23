#[test]
fn retained_print_stream_byte_bridge_keeps_owner_error_state_and_encoder_completion() {
    let runtime = crate::translate_source(
        "class PrintBridgeRuntime { static String text(StringBuilder value) { return value.toString(); } }",
    );
    assert!(!runtime.diagnostics.has_errors(), "{:?}", runtime.diagnostics);
    let mut source = runtime.rust;
    source.push_str(r#"
mod native_print_bridge_probe {
    use super::*;
    pub fn run() {
        let bytes = ByteArrayOutputStream::new();
        let original = PrintStream::new(bytes.clone());
        let bridge: OutputStream = original.clone().into();
        let retained = bridge.original_print_stream().expect("actual native PS receipt");
        assert_eq!(retained.java_reference_identity(), original.java_reference_identity());
        let nested = PrintStream::new(original.clone());
        assert_ne!(nested.java_reference_identity(), original.java_reference_identity(), "constructor allocates a new Java PrintStream");
        assert_eq!(nested.clone().java_reference_identity(), nested.java_reference_identity());
        // A pending surrogate belongs to the original text encoder; a bridge
        // byte write must not flatten that state or force its completion.
        original.print(JavaCodeUnit(0xd83d));
        bridge.write_int(65).unwrap();
        assert_eq!(bytes.to_byte_array(), vec![65]);
        original.print(JavaCodeUnit(0xde00));
        assert_eq!(bytes.to_byte_array(), vec![65,-16,-97,-104,-128]);
        original.print(JavaCodeUnit(0xd83d));
        bridge.close().unwrap();
        assert_eq!(bytes.to_byte_array(), vec![65,-16,-97,-104,-128,63]);
        assert!(!original.check_error(), "checkError must not flush an already closed PS");
        assert!(bridge.original_print_stream().is_some(), "closed bridge retains original PS receipt");
        bridge.write_int(66).unwrap();
        assert!(original.check_error(), "IO suppressed by PS remains visible through the original");
        assert_eq!(bytes.to_byte_array(), vec![65,-16,-97,-104,-128,63]);
        bridge.close().unwrap();
        // Caught close failure still closes the logical PS handle.
        let failed = OutputStream { state: std::sync::Arc::new(std::sync::Mutex::new(JavaOutputState {
            target: JavaOutputTarget::Failed("controlled IO failure".into()), closed: false,
        })) };
        let stream = PrintStream::new(failed);
        stream.close_java().unwrap();
        assert!(stream.check_error());
        assert!(stream.closed().load(std::sync::atomic::Ordering::Relaxed));
        // Private Result seam distinguishes InterruptedIOException from
        // ordinary IOException, and never swallows unchecked Java failures.
        let clean = PrintStream::new(ByteArrayOutputStream::new());
        let _ = java_io_take_thread_interrupted();
        clean.io_completion(Err(JavaException::new("InterruptedIOException", "interrupted")), true).unwrap();
        assert!(java_io_thread_is_interrupted());
        assert!(java_io_take_thread_interrupted());
        assert!(!clean.check_error());
        clean.io_completion(Err(JavaException::new("InterruptedIOException", "interrupted")), false).unwrap();
        assert!(!java_io_thread_is_interrupted());
        assert!(clean.check_error());
        assert_eq!(clean.io_completion(Err(JavaException::new("IllegalStateException", "unchecked")), true).unwrap_err().class_name(), "IllegalStateException");
        // Direct System.out helpers and explicit Stdout aliases share close
        // and trouble state; this scratch executable can close its own handle.
        PrintStream::Stdout.close_java().unwrap();
        assert!(!PrintStream::Stdout.check_error());
        assert!(java_standard_write_text(false, "discarded").is_err());
        assert!(PrintStream::Stdout.check_error());
    }
}
fn main() { native_print_bridge_probe::run(); }
"#);
    run_generated_functional_support("retained_print_stream_byte_bridge", source);
}
