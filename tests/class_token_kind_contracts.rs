#[path = "common/mod.rs"]
mod common;

#[test]
fn class_token_kind_uses_declarations_and_known_native_interfaces_without_guessing() {
    let translated = new_java2rust::translate_source(r#"
        package probe;
        interface ClassKindFace {}
        @interface Marker {}
        class Plain {}
        enum Choice { FIRST }
        record Pair(int number) {}
        class Host {
            static class Runnable {}
            static interface String {}
            static Class<?> nativeFunction() { return java.util.function.IntSupplier.class; }
            static Class<?> sourceRunnable() { return Runnable.class; }
            static Class<?> sourceString() { return String.class; }
            static Class<?> nativeRunnable() { return java.lang.Runnable.class; }
            static Class<?> nativeString() { return java.lang.String.class; }
        }
    "#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "class_token_declared_kind",
        vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests: r#"
mod class_kind_probe {
 use super::*;
 #[test]
 fn source_native_and_unknown_kinds_are_distinct() {
  for name in ["probe.ClassKindFace", "probe.Marker", "probe.Host$String", "java.lang.Runnable",
      "java.lang.CharSequence", "java.lang.Comparable", "java.lang.Cloneable", "java.io.Serializable",
      "java.lang.constant.Constable", "java.lang.constant.ConstantDesc", "java.util.function.IntSupplier",
      "java.util.function.Function", "java.util.function.ToLongBiFunction", "java.util.concurrent.Callable"] {
   assert_eq!(java_runtime_class_interface_kind(name), Some(true), "{name}");
  }
  for name in ["probe.Plain", "probe.Choice", "probe.Pair", "probe.Host", "probe.Host$Runnable",
      "java.lang.String", "java.lang.Object", "java.lang.Class", "java.lang.Number",
      "java.math.BigInteger", "java.math.BigDecimal", "int", "void", "[I", "[[I",
      "[Ljava.lang.Runnable;", "[Lprobe.ClassKindFace;"] {
   assert_eq!(java_runtime_class_interface_kind(name), Some(false), "{name}");
  }
  trait Kind { fn kind(self)->Option<bool>; }
  impl<T> Kind for JavaClass<T> { fn kind(self)->Option<bool> { java_runtime_class_interface_kind(&self.get_name()) } }
  impl<T,E:std::fmt::Debug> Kind for Result<JavaClass<T>,E> { fn kind(self)->Option<bool> { self.unwrap().kind() } }
  assert_eq!(Host::source_runnable().kind(),Some(false),"lexical SOURCE class shadow");
  assert_eq!(Host::source_string().kind(),Some(true),"lexical SOURCE interface shadow");
  assert_eq!(Host::native_runnable().kind(),Some(true),"explicit native Runnable retains interface kind");
  assert_eq!(Host::native_string().kind(),Some(false),"explicit native String retains class kind");
  for unknown in ["unregistered.Unknown", "foreign.Runnable", "foreign.String", "java.util.function.UnknownCallable", "java.util.function.Callable"] {
   assert_eq!(java_runtime_class_interface_kind(unknown), None, "unknown is not noninterface: {unknown}");
  }
  // Merely recognizing a provider class kind does not register its ancestry,
  // construct an instance or claim Class.forName/loading permission.
  assert!(java_provider_runtime_class_parents("java.math.BigInteger").is_none());
  assert_eq!(java_runtime_class_interface_kind("probe.ClassKindFace"),Some(true));
 }
}
"# }], "test", "2021",
    );
}
