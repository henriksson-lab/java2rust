#[path = "common/mod.rs"]
mod common;

#[test]
fn nested_native_requirements_are_projected_at_the_instantiated_child() {
    use new_java2rust::{
        java_ir::Member, parser, representation, resolve, semantic_analysis, signature,
    };
    let parsed = parser::parse_java_source(
        r#"
import java.util.List;
class NestedIdentity {
    static class Leaf { int value; }
    static <T> List<T> keep(List<T> value) { return value; }
    static List<int[]> arrays(List<int[]> value, int[] item) {
        value.add(item);
        return keep(value);
    }
    static List<Leaf> leaves(List<Leaf> value) { return keep(value); }
}
"#,
    );
    let resolved = resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic =
        semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &Default::default());
    let representations = representation::plan_representations(&resolved.program, &semantic.facts);
    let plan = signature::solve_signatures_with_facts(
        &resolved.program,
        &representations,
        &semantic.usage,
        &semantic.facts,
    );
    assert!(
        !plan
            .diagnostics()
            .iter()
            .any(|d| d.code() == "native_contract_non_native_position"),
        "{:?}",
        plan.diagnostics()
    );
    let ty = &resolved.program.types[0];
    for member in &ty.members {
        let Member::Method(method) = member else {
            continue;
        };
        if !matches!(method.name.as_str(), "arrays" | "leaves") {
            continue;
        }
        let signature = plan.method_signature(ty, method).unwrap();
        for shape in [
            signature.params()[0].shape(),
            signature.return_shape().unwrap(),
        ] {
            assert!(
                shape.native_allocation.shared(),
                "{}: {:?}",
                method.name,
                shape
            );
            let retained_child = shape
                .nested_native_allocations
                .iter()
                .any(|(path, placement)| {
                    path == &[0] && placement.shared() && placement.interior_mutable()
                });
            assert_eq!(
                retained_child,
                method.name == "arrays",
                "{}: {:?}",
                method.name,
                shape
            );
        }
    }
}

#[test]
fn null_method_binders_use_the_result_context_without_overriding_other_witnesses() {
    use new_java2rust::{
        java_ir::{Expr, JavaType, Member, Stmt},
        parser, resolve,
    };
    let parsed = parser::parse_java_source(
        r#"
class TargetIdentity {
    static class Leaf {}
    static <T> T identity(T value) { return value; }
    static <T extends Leaf> T bounded(T value) { return value; }
    static Leaf nullable() { return identity(null); }
    static Leaf constrained() { return bounded(null); }
    static Object explicit() { return TargetIdentity.<String>identity(null); }
    static Object widened() { return identity("actual"); }
    static <U> U symbolic(U value) { return identity(value); }
}
"#,
    );
    let resolved = resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    for member in &resolved.program.types[0].members {
        let Member::Method(method) = member else {
            continue;
        };
        let expected = match method.name.as_str() {
            "nullable" | "constrained" => JavaType::Named {
                name: "TargetIdentity.Leaf".into(),
                args: vec![],
            },
            "explicit" | "widened" => JavaType::String,
            "symbolic" => JavaType::Named {
                name: "U".into(),
                args: vec![],
            },
            _ => continue,
        };
        let Stmt::Return(Some(Expr::Call {
            resolved: Some(call),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("expected returned call");
        };
        assert_eq!(call.return_type, expected, "{}", method.name);
        assert_eq!(call.arg_target_types[0], expected, "{}", method.name);
        assert_eq!(call.arg_coercions[0].target, expected, "{}", method.name);
    }
}

#[test]
fn native_allocations_do_not_cross_unrelated_method_instantiations() {
    use new_java2rust::{
        java_ir::Member, parser, representation, resolve, semantic_analysis, signature,
    };
    let parsed = parser::parse_java_source(
        r#"
import java.util.List;
import java.util.stream.Stream;
class MixedIdentity {
    static <T> T identity(T value) { return value; }
    static <U> U relay(U value) { return identity(value); }
    static class Leaf { int value; }
    static int[] array(int[] value) { return relay(value); }
    static Leaf leaf(Leaf value) { return identity(value); }
    static CharSequence text(CharSequence value) { return identity(value); }
    static Stream<String> stream(Stream<String> value) { return identity(value); }
    static List<String> list(List<String> value) { return identity(value); }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic =
        semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &Default::default());
    let representations = representation::plan_representations(&resolved.program, &semantic.facts);
    let plan = signature::solve_signatures_with_facts(
        &resolved.program,
        &representations,
        &semantic.usage,
        &semantic.facts,
    );
    let ty = &resolved.program.types[0];
    for member in &ty.members {
        let Member::Method(method) = member else {
            continue;
        };
        if matches!(method.name.as_str(), "identity" | "relay") {
            continue;
        }
        let signature = plan.method_signature(ty, method).unwrap();
        let requires_native_shell = matches!(method.name.as_str(), "array" | "list");
        for shape in [
            signature.params()[0].shape(),
            signature.return_shape().unwrap(),
        ] {
            assert_eq!(
                shape.native_allocation.shared(),
                requires_native_shell,
                "{}: {:?}",
                method.name,
                shape
            );
            assert_eq!(
                shape.native_allocation.interior_mutable(),
                requires_native_shell,
                "{}: {:?}",
                method.name,
                shape
            );
        }
    }
    assert!(plan.diagnostics().is_empty(), "{:?}", plan.diagnostics());
}

#[test]
fn mixed_generic_identity_preserves_aliases_mutations_and_null() {
    common::verify_java_fixture_zero_contract(
        "sweep_mixed_generic_identity",
        "MixedGenericIdentityProbe",
        "tests/corpus/commons-sweep/MixedGenericIdentityProbe.java",
        include_str!("corpus/commons-sweep/MixedGenericIdentityProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(MixedGenericIdentityProbe::run().value(), 0); }
"#,
    );
}
