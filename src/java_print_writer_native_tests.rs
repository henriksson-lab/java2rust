#[test]
fn native_print_writer_delegation_preserves_nested_owners_overloads_and_stream_errors() {
    {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let runtime = crate::translate_source_with_facts(
            "class NativePrintWriterRuntime { static String text(StringBuilder value) { return value.toString(); } }", &facts);
        assert!(!runtime.diagnostics.has_errors(), "{:?}", runtime.diagnostics);
        let mut source = runtime.rust;
        assert!(source.contains("type JavaPrintWriterText = JavaString;"), "execution exercises the actual managed String producer");
        source.push_str(r#"
mod native_print_writer_probe {
    use super::*;
    fn units(writer: &StringWriter) -> Vec<u16> { writer.to_string().java_text_view().units().to_vec() }
    pub fn run() {
        __NATIVE_SEPARATOR_IDENTITY_ASSERT__
        let error = JavaIoPrintWriter::from_writer_result(None, false).unwrap_err();
        assert_eq!(error.class_name(), "NullPointerException");
        assert_eq!(error.get_message().unwrap().java_text_view().units(),
            "Cannot invoke \"Object.getClass()\" because \"writer\" is null".encode_utf16().collect::<Vec<_>>());
        let error = JavaIoPrintWriter::from_output_stream_result(None, false).unwrap_err();
        assert_eq!(error.class_name(), "NullPointerException");
        assert!(error.get_message().is_none());
        let sink = StringWriter::new();
        let first = JavaIoPrintWriter::from_writer_result(Some(sink.clone().into()), false).unwrap();
        let alias = first.clone();
        let outer = JavaIoPrintWriter::from_writer_result(Some(first.clone().into()), false).unwrap();
        assert_eq!(first.java_reference_identity(), alias.java_reference_identity());
        assert_ne!(first.java_reference_identity(), outer.java_reference_identity());
        let view: Writer = first.clone().into();
        assert_eq!(view.java_reference_identity(), first.java_reference_identity());
        let original = view.java_appendable_original_reference();
        assert_eq!(original.downcast_ref::<JavaIoPrintWriter>().unwrap().java_reference_identity(), first.java_reference_identity());
        outer.println_string_result(Some(java_print_writer_from_units(vec![65,0xd800,66]))).unwrap();
        assert_eq!(units(&sink), vec![65,0xd800,66,10]);
        outer.close_result().unwrap();
        assert!(!outer.check_error_result().unwrap());
        alias.print_string_result(Some(java_print_writer_literal("ignored"))).unwrap();
        assert!(first.check_error_result().unwrap());
        assert!(!outer.check_error_result().unwrap(), "closed outer ignores former nested out");
        assert_eq!(units(&sink), vec![65,0xd800,66,10]);

        // Native BufferedWriter distinguishes int, char[], and String methods.
        let sink = StringWriter::new();
        let buffered = BufferedWriter::new(sink.clone(), 2).unwrap();
        let writer = JavaIoPrintWriter::from_writer_result(Some(buffered.clone().into()), false).unwrap();
        writer.write_int_result(97).unwrap(); writer.write_int_result(98).unwrap();
        assert!(units(&sink).is_empty());
        writer.write_int_result(99).unwrap(); assert_eq!(units(&sink), vec![97,98]);
        writer.flush_result().unwrap(); assert_eq!(units(&sink), vec![97,98,99]);
        let append_sink = StringWriter::new();
        let append_buffer = BufferedWriter::new(append_sink.clone(), 2).unwrap();
        let append_writer = JavaIoPrintWriter::from_writer_result(Some(append_buffer.into()), false).unwrap();
        let append_view: Writer = append_writer.clone().into();
        append_view.java_append_character(JavaCodeUnit(97)).unwrap();
        append_view.java_append_character(JavaCodeUnit(98)).unwrap();
        assert!(units(&append_sink).is_empty(), "Appendable.append(char) preserves the int write descriptor");
        append_writer.flush_result().unwrap(); assert_eq!(units(&append_sink), vec![97,98]);
        writer.write_text_range_result(None::<JavaString>,0,0).unwrap();
        assert_eq!(writer.write_chars_range_result(None::<JavaString>,0,0).unwrap_err().class_name(), "NullPointerException");
        let closed = JavaIoPrintWriter::from_writer_result(Some(StringWriter::new().into()), false).unwrap();
        closed.close_result().unwrap();
        closed.write_text_range_result(None::<JavaString>,0,1).unwrap();
        closed.write_chars_range_result(None::<JavaString>,-1,1).unwrap();
        assert!(closed.check_error_result().unwrap());
        let closed_whole = JavaIoPrintWriter::from_writer_result(Some(StringWriter::new().into()), false).unwrap();
        closed_whole.close_result().unwrap();
        assert_eq!(closed_whole.write_text_result(None::<JavaString>).unwrap_err().class_name(), "NullPointerException");
        assert_eq!(closed_whole.write_chars_result(None::<JavaString>).unwrap_err().class_name(), "NullPointerException");
        assert!(!closed_whole.check_error_result().unwrap());

        let bytes = ByteArrayOutputStream::new();
        let stream = PrintStream::new(bytes.clone());
        let writer = JavaIoPrintWriter::from_output_stream_result(Some(stream.clone().into()), false).unwrap();
        writer.print_string_result(Some(java_print_writer_literal("abc"))).unwrap();
        assert!(bytes.to_byte_array().is_empty(), "default PW(OutputStream) retains char buffering");
        writer.flush_result().unwrap(); assert_eq!(bytes.to_byte_array(), vec![97,98,99]);
        writer.close_result().unwrap();
        assert!(!writer.check_error_result().unwrap());
        stream.write_java_bytes(b"ignored").unwrap();
        assert!(writer.check_error_result().unwrap(), "captured psOut error survives PW close");
        assert_eq!(bytes.to_byte_array(), vec![97,98,99]);

        let failed = OutputStream { state: std::sync::Arc::new(std::sync::Mutex::new(JavaOutputState {
            target: JavaOutputTarget::Failed("controlled native IO".into()), closed: false,
        })) };
        let stream = PrintStream::new(failed);
        let writer = JavaIoPrintWriter::from_output_stream_result(Some(stream.clone().into()), false).unwrap();
        writer.print_string_result(Some(java_print_writer_literal("a"))).unwrap();
        writer.flush_result().unwrap();
        assert!(stream.check_error()); assert!(writer.check_error_result().unwrap());
        assert!(!writer.state().check_error().is_err(), "native PS IO is suppressed, not an unchecked failure");
    }
}
fn main() { native_print_writer_probe::run(); }
"#);
        source = source.replace("__NATIVE_SEPARATOR_IDENTITY_ASSERT__", r#"
        let separator = java_print_writer_line_separator();
        assert!(separator.java_identity_eq(&java_print_writer_line_separator()));
        assert!(!separator.java_identity_eq(&JavaString::intern_literal("\n")));
        let managed = JavaString::from_units(vec![65]);
        assert!(java_print_writer_from_managed(managed.clone()).java_identity_eq(&managed));
"#);
        run_generated_functional_support("native_print_writer_managed", source);
    }
}

#[test]
fn scalar_platform_print_writer_renderer_selects_utf16_text_and_managed_conversion() {
    // Translation currently promotes String storage to managed headers. Inspect
    // the actual scalar renderer directly; this is not scalar compile evidence.
    let crate::rust_ir::RustItem::Raw(runtime) = java_platform_facade_support_item_with_charset_text(false, true)
        else { panic!("actual scalar platform runtime renderer"); };
    assert!(runtime.contains("type JavaPrintWriterText = JavaUtf16;"));
    assert!(runtime.contains("value.java_text_view().into_owned()"));
    assert!(!runtime.contains("__JAVA_PRINT_WRITER_"));
}
