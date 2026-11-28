const CODE: &str = "native_class_loading_requires_executable_registry";

fn translate(source: &str) -> String {
    new_java2rust::translate_source(source).rust
}
fn rejects(source: &str) {
    let output = new_java2rust::translate_source(source);
    assert!(
        output.diagnostics.has_code(CODE),
        "missing structured unsupported diagnostic for {source}: {:?}",
        output.diagnostics
    );
    let rust = output.rust;
    assert!(
        rust.contains(&format!("compile_error!(\"{CODE}:")),
        "missing honest Native loading refusal"
    );
    assert!(rust.contains("arbitrary untranslated Java classes added after translation"));
    assert!(rust.contains("lookup of compiled classes is implementable"));
}
fn preserves(source: &str) {
    assert!(
        !translate(source).contains(CODE),
        "a different operation was classified as builtin executable class loading: {source}"
    );
}

#[test]
fn direct_and_qualified_loading_require_an_executable_deployment_contract() {
    for owner in ["Class", "java.lang.Class"] {
        rejects(&format!(
            "class Probe {{ static Class<?> load(String n) throws Exception {{ return {owner}.forName(n); }} }}"
        ));
    }
}
#[test]
fn method_references_and_typed_casts_cannot_bypass_the_loading_refusal() {
    for expression in [
        "Class::forName",
        "java.lang.Class::forName",
        "(Loader) Class::forName",
    ] {
        rejects(&format!(
            "interface Loader {{ Class<?> apply(String n) throws Exception; }} class Probe {{ static Loader loader() {{ return {expression}; }} }}"
        ));
    }
}
#[test]
fn lambda_wrappers_and_static_field_callbacks_preserve_the_loading_boundary() {
    rejects(
        "interface Loader { Class<?> apply(String n) throws Exception; } class Probe { static Loader loader() { return n -> Class.forName(n); } }",
    );
    rejects(
        "interface Loader { Class<?> apply(String n) throws Exception; } class Probe { static final Loader LOAD = Class::forName; }",
    );
}
#[test]
fn a_literal_name_does_not_supply_missing_initializer_and_allocation_code() {
    rejects(
        "class Probe { static Class<?> load() throws Exception { return Class.forName(\"Probe\"); } }",
    );
}
#[test]
fn source_and_nested_class_lookalikes_are_not_builtin_loading() {
    preserves(
        "class Class { static String forName(String n) { return n; } } class Probe { static String load(String n) { return Class.forName(n); } }",
    );
    preserves(
        "class Probe { static class Class { static String forName(String n) { return n; } } static String load(String n) { return Class.forName(n); } }",
    );
}
#[test]
fn imported_and_value_receiver_lookalikes_are_not_builtin_loading() {
    preserves(
        "import foreign.Class; class Probe { static Object load(String n) { return Class.forName(n); } }",
    );
    preserves(
        "class Other { String forName(String n) { return n; } } class Probe { static String load(Other Class, String n) { return Class.forName(n); } }",
    );
}
#[test]
fn class_literals_and_metadata_queries_remain_native_operations() {
    preserves(
        "class Probe { static Class<?> token() { return Probe.class; } static String name() { return Probe.class.getName(); } }",
    );
}

#[test]
fn an_unrelated_short_class_import_does_not_hide_the_qualified_builtin() {
    rejects(
        "import foreign.Class; class Probe { static Object load(String n) throws Exception { return java.lang.Class.forName(n); } }",
    );
}
#[test]
fn source_method_reference_lookalikes_keep_their_own_semantics() {
    preserves(
        "interface Loader { String apply(String n); } class Class { static String forName(String n) { return n; } } class Probe { static Loader loader() { return Class::forName; } }",
    );
    preserves(
        "import foreign.Class; interface Loader { Object apply(String n); } class Probe { static Loader loader() { return Class::forName; } }",
    );
}
#[test]
fn resolved_static_imports_cannot_bypass_the_loading_boundary() {
    rejects(
        "import static java.lang.Class.forName; class Probe { static Class<?> load(String n) throws Exception { return forName(n); } }",
    );
}
#[test]
fn value_prefixes_in_qualified_calls_and_references_keep_their_selected_owner() {
    let source = "interface Loader { String apply(String n); } class Other { String forName(String n) { return n; } } class Lang { Other Class; } class Prefix { Lang lang; } class Probe { static String load(Prefix java, String n) { return java.lang.Class.forName(n); } static Loader loader(Prefix java) { return java.lang.Class::forName; } }";
    preserves(source);
}
#[test]
fn generic_interface_converter_fields_preserve_the_same_loading_refusal() {
    rejects(
        "interface Converter<T,E extends Throwable> { T apply(String n) throws E; Converter<Class<?>,ClassNotFoundException> CLASS = Class::forName; } class Probe { static Converter<Class<?>,ClassNotFoundException> loader() { return Converter.CLASS; } }",
    );
}
#[test]
fn an_unrelated_source_class_does_not_hide_the_qualified_builtin() {
    rejects(
        "class Class { static String forName(String n) { return n; } } class Probe { static Object load(String n) throws Exception { return java.lang.Class.forName(n); } }",
    );
}
#[test]
fn charset_lookup_is_not_executable_java_class_loading() {
    preserves(
        "import java.nio.charset.Charset; class Probe { static Charset lookup(String n) { return Charset.forName(n); } }",
    );
}

#[test]
fn qualified_references_keep_the_builtin_owner_despite_short_name_collisions() {
    for prefix in [
        "import foreign.Class;",
        "class Class { static String forName(String n) { return n; } }",
    ] {
        rejects(&format!(
            "{prefix} interface Loader {{ Object apply(String n) throws Exception; }} class Probe {{ static Loader loader() {{ return java.lang.Class::forName; }} }}"
        ));
    }
}
#[test]
fn source_methods_take_precedence_over_a_static_import() {
    preserves(
        "import static java.lang.Class.forName; class Probe { static String forName(String n) { return n; } static String load(String n) { return forName(n); } }",
    );
    preserves(
        "import static java.lang.Class.forName; class Parent { static String forName(String n) { return n; } } class Probe extends Parent { static String load(String n) { return forName(n); } }",
    );
}
#[test]
fn unknown_inherited_methods_do_not_prove_a_static_import_wins() {
    preserves(
        "import static java.lang.Class.forName; import foreign.Parent; class Probe extends Parent { static Object load(String n) throws Exception { return forName(n); } }",
    );
}

#[test]
fn object_erasure_and_explicit_casts_do_not_bypass_the_producer_refusal() {
    for expression in [
        "Class.forName(n)",
        "java.lang.Class.forName(n)",
        "(Object) java.lang.Class.forName(n)",
        "(Object) (Class<?>) Class.forName(n)",
    ] {
        rejects(&format!(
            "class Probe {{ static Object load(String n) throws Exception {{ return {expression}; }} }}"
        ));
    }
}
#[test]
fn source_callback_object_returns_check_the_producer_before_erasure() {
    for expression in [
        "n -> Class.forName(n)",
        "n -> { return java.lang.Class.forName(n); }",
        "n -> { return (Object) Class.forName(n); }",
    ] {
        rejects(&format!(
            "interface Loader {{ Object apply(String n) throws Exception; }} class Probe {{ static Loader loader() {{ return {expression}; }} }}"
        ));
    }
}
