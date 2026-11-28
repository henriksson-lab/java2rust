use super::*;

#[test]
fn prior_field_dependencies_stage_in_implicit_and_explicit_constructors() {
    for constructor in ["", "StagedOwner() {}"] {
        let source = format!(r#"
            class Token {{ int value; }}
            class Group {{ final Token token; Group(Token token) {{ this.token = token; }} }}
            public class StagedOwner {{
                final Token token = new Token();
                final Group group = new Group(token);
                final Group chain = new Group(group.token);
                {constructor}
            }}
        "#);
        let translated = crate::translate_source(&source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let constructor = super::source_frame_contracts::emitted_method(&translated.rust, "StagedOwner", "new");
        assert!(!constructor.contains("Default::default()"), "no invented initialized object: {constructor}");
        assert_eq!(constructor.matches("Token::new(").count(), 1, "{constructor}");
        assert_eq!(constructor.matches("Group::new(").count(), 2, "{constructor}");
        assert!(constructor.contains("__java_initial_field_"), "prior reads use the ordered prefix: {constructor}");
        assert!(!constructor.contains("__java_self.group ="), "initialize the group once before receiver completion: {constructor}");
    }
}

#[test]
fn ordered_initializers_keep_declaration_scope_and_direct_stores() {
    let translated = crate::translate_source(r#"
        class Token { int value; }
        class Group { final Token token; Group(Token token) { this.token = token; } }
        public class OrderedOwner {
            final Token token = new Token();
            final Group group = new Group(token);
            final Group chain = new Group(group.token);
            OrderedOwner(Token token) {
                if (token.value < 0) throw new IllegalArgumentException("body");
            }
        }
    "#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let constructor = super::source_frame_contracts::emitted_method(&translated.rust, "OrderedOwner", "new");
    assert!(!constructor.contains("Default::default()"), "{constructor}");
    assert_eq!(constructor.matches("Token::new(").count(), 1, "{constructor}");
    assert_eq!(constructor.matches("Group::new(").count(), 2, "{constructor}");
    let last_group = constructor.rfind("Group::new(").unwrap();
    assert!(constructor[last_group..].contains("if "), "body follows declaration initializers: {constructor}");
    assert!(!constructor.contains("__java_self.group ="), "known declaration stores must stage: {constructor}");
    assert!(constructor.contains("token"), "retain the separate constructor parameter: {constructor}");
}

#[test]
fn ordered_fallible_dependent_initializers_keep_the_constructor_result() {
    let translated = crate::translate_source(r#"
        class Token { int value; }
        class Group { final Token token; Group(Token token) { this.token = token; } }
        class Check {
            static Group checked(Token token) {
                if (token.value < 0) throw new IllegalArgumentException("initializer");
                return new Group(token);
            }
        }
        public class CheckedOrderedOwner {
            final Token token = new Token();
            final Group group = Check.checked(token);
            CheckedOrderedOwner(boolean flag) {
                if (flag) throw new IllegalStateException("body");
            }
        }
    "#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let constructor = super::source_frame_contracts::emitted_method(&translated.rust, "CheckedOrderedOwner", "new");
    assert!(constructor.contains("Result<CheckedOrderedOwner, JavaException>"), "{constructor}");
    assert_eq!(constructor.matches("Check::checked(").count(), 1, "{constructor}");
    assert!(constructor.contains('?'), "{constructor}");
    assert!(!constructor.contains("Default::default()"), "{constructor}");
    assert!(!constructor.contains("uncaught Java exception"), "{constructor}");
    assert!(!constructor.contains("Ok(Ok("), "{constructor}");
}

#[test]
fn interleaved_declaration_initializers_keep_order_and_default_value_reads() {
    for constructor in [
        "", "InterleavedOwner() {}",
        "InterleavedOwner() { if (middle < 0) throw new IllegalArgumentException(\"body\"); }",
        "InterleavedOwner() { int local = mark(5); result = local; }",
    ] {
        let source = format!(r#"
            class Token {{}}
            class Group {{ Group(Token token, int step) {{}} }}
            public class InterleavedOwner {{
                static int mark(int event) {{ return event; }}
                final int zero = 0;
                final Token token = new Token();
                final Group group = new Group(token, zero);
                final int middle = mark(3);
                final Group later = new Group(token, 4);
                int result;
                {constructor}
            }}
        "#);
        let translated = crate::translate_source(&source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let constructor = super::source_frame_contracts::emitted_method(&translated.rust, "InterleavedOwner", "new");
        assert!(!constructor.contains("Default::default()"), "{constructor}");
        assert_eq!(constructor.matches("Group::new(").count(), 2, "{constructor}");
        assert_eq!(constructor.matches("::mark(3)").count(), 1, "{constructor}");
        let first_group = constructor.find("Group::new(").unwrap();
        let middle = constructor.find("::mark(3)").unwrap();
        let last_group = constructor.rfind("Group::new(").unwrap();
        assert!(first_group < middle && middle < last_group, "declaration order survives independent sites: {constructor}");
        if let Some(body) = constructor.find("::mark(5)") {
            assert!(last_group < body, "declarations precede body locals: {constructor}");
        }
    }
}

#[test]
fn ordered_independent_array_initializer_keeps_its_frozen_storage_recipe() {
    let source = include_str!("../tests/fixtures/NativeInitializerProbe.java")
        .replace("NativeInitializerProbe() {}", "NativeInitializerProbe() { if (values.length < 0) throw new IllegalArgumentException(\"body\"); }");
    let translated = crate::translate_source(&source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let constructor = super::source_frame_contracts::emitted_method(&translated.rust, "NativeInitializerProbe", "new");
    assert!(constructor.contains("__java_frozen_initializer_value"), "{constructor}");
    assert_eq!(constructor.matches("NativeInitializerProbe::make(").count(), 1, "{constructor}");
}
