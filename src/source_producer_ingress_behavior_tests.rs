//! Whole-source consumers of the owning concrete-header ingress. Actual Java
//! and generated runtime parity for this fixture lives in the integration test.
use super::*;
fn method<'a>(rust: &'a str, owner: &str, name: &str) -> &'a str {
    let owner = rust.split_once(&format!("impl {owner} {{")).expect("actual source owner implementation").1;
    let start = owner.find(&format!("pub fn {name}")).expect("actual source method");
    let body = &owner[start..];
    let open = body.find('{').unwrap(); let mut depth = 0;
    for (index, ch) in body.char_indices().skip_while(|(index, _)| *index < open) {
        if ch == '{' { depth += 1; } else if ch == '}' {
            depth -= 1; if depth == 0 { return &body[..=index]; }
        }
    }
    panic!("unterminated source method {name}")
}
#[test]
fn owning_shared_producer_fixture_uses_same_header_for_ordinary_raw_and_nullable_ingress() {
    let translated = crate::translate_source(include_str!("../tests/fixtures/OwningProducerIngressProbe.java"));
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    for name in ["ordinary", "raw", "optional"] {
        let body = method(&translated.rust, "OwningProducerIngressProbe", name);
        assert!(body.contains("std::convert::Into::<"), "selected owning vtable conversion missing: {body}");
        assert!(!body.contains("compile_error!") && !body.contains("downcast")
            && !body.contains(".apply(") && !body.contains("::apply("),
            "conversion must not recover a payload or execute the callback: {body}");
        assert!(!body.contains("Box::new(original") && !body.contains("Box::new(*"),
            "the real From operation retains the existing shared object: {body}");
        if name == "optional" { assert!(body.contains(".map("), "null must pass through without constructing a producer: {body}"); }
    }
    let run = method(&translated.rust, "OwningProducerIngressProbe", "run");
    assert!(!run.contains("compile_error!"), "actual assignment/argument consumer must use ingress: {run}");
}
#[test]
fn raw_cast_argument_is_completed_before_ordered_argument_staging_without_callback_execution() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(String text) throws E; }
class Wrong implements Producer<Object,RuntimeException> {
 int calls;
 public Object apply(String text) { calls++; return text; }
}
class P {
 static Producer<String,RuntimeException> saved;
 static int effects;
 static int effect() { effects++; return effects; }
 static void save(Producer<String,RuntimeException> value,int order) {
  if(order!=1) throw new IllegalStateException("argument order");
  saved=value;
 }
 @SuppressWarnings({"rawtypes","unchecked"})
 static int run() {
  Wrong original=new Wrong(); Wrong alias=original;
  save((Producer)original,effect());
  if(original.calls!=0||alias.calls!=0) throw new IllegalStateException("cast invoked SAM");
  return effects;
 }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let run = method(&translated.rust, "P", "run");
    assert!(run.contains("std::convert::Into::<") && run.contains("Producer<JavaErasedValue, JavaException>"),
        "raw ExprCast used in staged arguments must be completed by the selected concrete/header operation: {run}");
    assert!(!run.contains("compile_error!") && !run.contains("downcast")
        && !run.contains(".apply(") && !run.contains("::apply("), "{run}");
    assert_eq!(run.matches("effect(").count(), 1, "effectful later argument is evaluated exactly once: {run}");
}
