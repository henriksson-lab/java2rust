use super::*;

#[test]
fn selected_string_reader_operations_have_real_result_paths_and_exact_array_overloads() {
    let facts = rust_stdlib_signature_facts();
    let char_array = JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Char)));
    for owner in ["StringReader", "java.io.StringReader"] {
        for (method, args, path) in [
            ("read", vec![], "StringReader::read_0"),
            ("mark", vec![JavaType::Primitive(PrimitiveType::Int)], "StringReader::mark"),
            ("reset", vec![], "StringReader::reset"),
            ("read", vec![char_array.clone()], "StringReader::read"),
            ("read", vec![char_array.clone(), JavaType::Primitive(PrimitiveType::Int), JavaType::Primitive(PrimitiveType::Int)], "StringReader::read_3"),
        ] {
            let key = CallableKey::method(owner, method, Staticness::Unknown, args.len());
            let abi = facts.facade_abi_for_call(&key, &args).expect("selected real Reader delegate");
            assert_eq!(abi.rust_path, path);
            assert_eq!(abi.result, ResultAbi::ResultWrapped);
            let effect = crate::external_packs::java_platform_api_effect_for_receiver_with_arity(owner, method, Some(args.len())).unwrap();
            assert!(effect.thrown.iter().any(|ty| matches!(ty, JavaType::Named { name, .. } if name == "IOException")));
        }
    }
    let key = CallableKey::method("java.io.StringReader", "read", Staticness::Unknown, 0);
    let mut selected = facts.clone();
    let mut provider = facts.facade_abi_for_call(&key, &[]).unwrap().clone();
    provider.rust_path = "reader_provider::read".into();
    provider.provenance = FactProvenance::UserOverride;
    selected.facade_abi_facts.push(provider);
    assert_eq!(selected.facade_abi_for_call(&key, &[]).unwrap().rust_path, "reader_provider::read", "the selected provider retains operation ownership");
    let key = CallableKey::method("StringReader", "read", Staticness::Unknown, 1);
    assert!(facts.facade_abi_for_call(&key, &[JavaType::Named { name: "CharBuffer".into(), args: vec![] }]).is_none(), "do not claim the distinct CharBuffer ABI via a char[] slice");
    for owner in ["foreign.StringReader", "source.StringReader"] {
        assert!(crate::external_packs::java_platform_api_effect_for_receiver_with_arity(owner, "read", Some(0)).is_none());
        assert!(facts.facade_abi_for_call(&CallableKey::method(owner, "read", Staticness::Unknown, 0), &[]).is_none());
    }
}

#[test]
fn actual_string_reader_calls_select_scalar_overload_and_checked_completion() {
    let output = crate::translate_source("import java.io.StringReader; class ReaderOperations { static int sample(StringReader reader) { reader.mark(3); int value=reader.read(); reader.reset(); return value; } }");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let owner = output.rust.split("impl ReaderOperations {").nth(1).expect(&output.rust);
    let method = owner.split("fn sample").nth(1).expect(owner);
    assert!(method.contains("Result<i32, JavaException>"), "{method}");
    assert!(method.contains(".read_0()?") && method.contains(".mark(3)?") && method.contains(".reset()?"), "{method}");
}

#[test]
fn source_string_reader_owns_its_methods_and_result_contract() {
    let output = crate::translate_source("class StringReader { int read(){return 71;} void mark(int n){} void reset(){} } class SourceReaderOperations { static int sample(StringReader reader){reader.mark(3);reader.reset();return reader.read();} }");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let owner = output.rust.split("impl SourceReaderOperations {").nth(1).expect(&output.rust);
    let method = owner.split("fn sample").nth(1).expect(owner);
    assert!(!method.contains("read_0"), "{method}");
    assert!(!method.contains("Result<i32, JavaException>"), "{method}");
}
