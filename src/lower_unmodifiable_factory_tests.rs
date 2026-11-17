use super::*;
fn method<'a>(rust: &'a str, name: &str) -> &'a str {
    let owner = rust.split("impl UnmodifiableFactoryBoundary {").nth(1).expect(rust);
    let start = owner.find(&format!("fn {name}")).expect(owner);
    let body = &owner[start..];
    let end = body[3..].find("fn ").map_or(body.len(), |index| index + 3);
    &body[..end]
}
#[test]
fn nullable_unmodifiable_factories_check_at_creation_and_propagate_source_wrapper_effects() {
    let source = r#"import java.util.*;
class UnmodifiableFactoryBoundary {
 static List<Object> list(List<Object> value){if(value==null)return Collections.unmodifiableList(value);return Collections.unmodifiableList(value);}
 static Set<Object> set(Set<Object> value){if(value==null)return Collections.unmodifiableSet(value);return Collections.unmodifiableSet(value);}
 static Collection<Object> collection(Collection<Object> value){if(value==null)return Collections.unmodifiableCollection(value);return Collections.unmodifiableCollection(value);}
 static Map<String,Object> map(Map<String,Object> value){if(value==null)return Collections.unmodifiableMap(value);return Collections.unmodifiableMap(value);}
 static int run(){try{list(null);return 1;}catch(NullPointerException expected){return 0;}}
}"#;
    let output = crate::translate_source(source);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    for name in ["list", "set", "collection", "map"] {
        let body = method(&output.rust, name);
        assert!(body.contains("Result<"), "factory wrapper must expose its own unchecked effect: {body}");
        assert!(body.contains("ok_or_else") && body.contains("NullPointerException"), "nullable factory source must be checked at construction: {body}");
        assert!(!body.contains("expect(\"Java null receiver\")"), "a Java-catchable effect cannot be a Rust panic: {body}");
    }
    let body = method(&output.rust, "run");
    assert!(body.contains("NullPointerException") && body.contains("match"), "caller catches the wrapper's Java NPE: {body}");
}
#[test]
fn nullable_unmodifiable_factory_has_one_result_shell_and_keeps_source_shadowing() {
    let source = r#"import java.util.*; class UnmodifiableFactoryBoundary {
 static List<Object> source(){return null;}
 static List<Object> view(boolean choose){if(choose)return Collections.unmodifiableList(source());return null;}
}"#;
    let output = crate::translate_source(source);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let body = method(&output.rust, "view");
    assert_eq!(body.matches("UnmodifiableFactoryBoundary::source()").count(), 1, "factory operand executes once: {body}");
    assert!(body.contains("ok_or_else"), "nullable destination does not waive input check: {body}");
    assert!(!body.contains("Option<Option<"), "factory result has one synthetic shell: {body}");
    let output = crate::translate_source("class Collections {static Object unmodifiableList(Object value){return value;}} class UnmodifiableFactoryBoundary {static Object source(Object value){return Collections.unmodifiableList(value);}}");
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let body = method(&output.rust, "source");
    assert!(!body.contains("ok_or_else") && !body.contains("NullPointerException"), "SOURCE operation keeps its own null policy: {body}");
}
