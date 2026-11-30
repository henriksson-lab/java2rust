use super::*;

fn selected_arguments(source: &str) -> Vec<JavaType> {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let mut arguments = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
        if let Expr::Call { name, resolved: Some(call), .. } = expr
            && name == "check"
        {
            arguments.extend(call.arg_target_types.clone());
        }
    });
    arguments
}

#[test]
fn nested_native_spliterator_results_resolve_source_overloads_without_physical_authority() {
    let arguments = selected_arguments(r#"
class Probe {
    static void check(boolean value) {}
    static void check(long value) {}
    static void check(int value) {}
    static void run(java.util.Spliterator.OfInt ints,
                    java.util.Spliterator.OfLong longs,
                    java.util.Spliterator.OfDouble doubles,
                    java.util.Spliterator<String> refs) {
        check(ints.tryAdvance((java.util.function.IntConsumer) null));
        check(longs.tryAdvance((java.util.function.LongConsumer) null));
        check(doubles.tryAdvance((java.util.function.DoubleConsumer) null));
        check(refs.tryAdvance((java.util.function.Consumer<String>) null));
        check(ints.estimateSize());
        check(longs.getExactSizeIfKnown());
        check(doubles.characteristics());
        check(refs.hasCharacteristics(1));
    }
}
"#);
    assert_eq!(arguments, vec![
        JavaType::Primitive(PrimitiveType::Boolean),
        JavaType::Primitive(PrimitiveType::Boolean),
        JavaType::Primitive(PrimitiveType::Boolean),
        JavaType::Primitive(PrimitiveType::Boolean),
        JavaType::Primitive(PrimitiveType::Long),
        JavaType::Primitive(PrimitiveType::Long),
        JavaType::Primitive(PrimitiveType::Int),
        JavaType::Primitive(PrimitiveType::Boolean),
    ]);
}

#[test]
fn source_spliterator_lookalike_keeps_its_selected_result() {
    assert_eq!(selected_arguments(r#"
class Spliterator {
    String tryAdvance(int value) { return "source"; }
}
class Probe {
    static void check(String value) {}
    static void check(boolean value) {}
    static void run(Spliterator cursor) { check(cursor.tryAdvance(1)); }
}
"#), vec![JavaType::String]);
    assert_eq!(selected_arguments(r#"
class Spliterator {
    static class OfInt { String tryAdvance(int value) { return "nested source"; } }
}
class Probe {
    static void check(String value) {}
    static void check(boolean value) {}
    static void run(Spliterator.OfInt cursor) { check(cursor.tryAdvance(1)); }
}
"#), vec![JavaType::String]);
}
