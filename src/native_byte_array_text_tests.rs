fn byte_text_translation() -> crate::Translation {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    crate::translate_source_with_facts(r#"
import java.io.ByteArrayOutputStream;
class ByteTextProbe {
    static String direct(ByteArrayOutputStream bytes) { return bytes.toString(); }
    static boolean chained(ByteArrayOutputStream bytes) { return bytes.toString().equals("bytes\n"); }
    static String assigned(ByteArrayOutputStream bytes) { String text = bytes.toString(); return text; }
    static Object erased(ByteArrayOutputStream bytes) { return bytes.toString(); }
    static int run() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        bytes.write(98); bytes.write(121); bytes.write(116); bytes.write(101); bytes.write(115); bytes.write(10);
        if (!chained(bytes)) return 1;
        if (!direct(bytes).equals("bytes\n") || !assigned(bytes).equals("bytes\n")) return 2;
        Object text = erased(bytes);
        if (!text.getClass().getName().equals("java.lang.String")) return 3;
        return 0;
    }
}
"#, &facts)
}
fn byte_text_method<'a>(rust: &'a str, method: &str) -> &'a str {
    let owner = &rust[rust.find("impl ByteTextProbe {").expect("actual SOURCE owner")..];
    let method = &owner[owner.find(&format!("fn {method}")).expect("actual SOURCE method")..];
    let start = method.find('{').unwrap();
    let mut depth = 1;
    for (offset, ch) in method[start+1..].char_indices() {
        if ch == '{' { depth += 1; }
        if ch == '}' { depth -= 1; }
        if depth == 0 { return &method[..start+offset+2]; }
    }
    panic!("complete SOURCE method")
}

#[test]
fn native_byte_array_default_text_uses_logical_string_endpoint_at_each_consumer() {
    let translated = byte_text_translation();
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    for method in ["direct", "chained", "assigned", "erased"] {
        let body = byte_text_method(&translated.rust, method);
        assert!(body.contains("to_java_string"), "{method}: {body}");
        assert!(!body.contains(".to_string()"), "native scalar display is not the Java String result: {body}");
    }
}

#[test]
fn native_byte_array_default_text_result_keeps_managed_value_identity_and_class() {
    let translated = byte_text_translation();
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let mut source = translated.rust;
    source.push_str(r#"
mod byte_array_text_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn run() {
        assert_eq!(ByteTextProbe::run().value(), 0);
        let bytes = ByteArrayOutputStream::new();
        bytes.write_1(&[98,121,116,101,115,10]).unwrap();
        let first = bytes.to_java_string(); let second = bytes.to_java_string();
        assert!(first.java_identity_eq(&first.clone()));
        assert!(!first.java_identity_eq(&second), "each Java toString returns a fresh owning header");
        assert!(java_erased_any_equals_result(&first, Some(&JavaString::intern_literal("bytes\n") as &dyn std::any::Any)).unwrap());
        assert_eq!(java_erased_any_class_known(&first).unwrap().get_name(), "java.lang.String");
    }
}
fn main() { byte_array_text_probe::run(); }
"#);
    run_generated_functional_support("native_byte_array_logical_text", source);
}

#[test]
fn scalar_byte_array_default_text_renderer_keeps_native_string_metadata() {
    // Direct renderer inspection only; the actual translated Java tests select
    // managed String. This does not claim scalar runtime compilation.
    let crate::rust_ir::RustItem::Raw(runtime) = java_platform_facade_support_item_with_charset_text(false, true)
        else { panic!("actual scalar platform renderer"); };
    let owner = &runtime[runtime.find("impl ByteArrayOutputStream {").unwrap()..];
    assert!(owner.contains("pub fn to_java_string(&self) -> String"));
    assert!(!runtime.contains("__JAVA_BAOS_DEFAULT_TEXT"));
}
