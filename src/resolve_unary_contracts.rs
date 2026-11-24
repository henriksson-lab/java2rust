use super::*;
use crate::java_ir::{InvocationPhase, UnaryOp};
fn resolved(source: &str, facts: &FactSet) -> ResolvedProgram {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    resolve_program_with_source_program_and_facts(&parsed.program, parsed.diagnostics.clone(), &parsed.program, facts)
}
fn selected(program: &Program, owner_name: &str, method_name: &str, callee: &str) -> Vec<ResolvedCall> {
    let owner = program.types.iter().find(|ty| ty.name == owner_name).unwrap();
    let method = owner.members.iter().find_map(|m| match m { Member::Method(m) if m.name == method_name => Some(m), _ => None }).unwrap();
    let mut out = vec![];
    crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
        if let Expr::Call { name, resolved: Some(call), .. } = expr { if name == callee { out.push(call.clone()); } }
    }); out
}
#[test]
fn source_unary_receiver_fields_and_resolved_calls_keep_java_numeric_results() {
    let source = r#"
class Cell { double d; byte b; short s; char c; int i; long l; float f; boolean flag; }
class Probe {
 static Cell owner() { return new Cell(); }
 static int pick(byte x){return 2;} static int pick(short x){return 3;} static int pick(char x){return 4;}
 static int pick(int x){return 1;} static int pick(long x){return 5;} static int pick(float x){return 6;}
 static int pick(double x){return 7;} static int pick(boolean x){return 8;}
 static void uses(Cell value) {
  pick(-value.d); pick(-owner().d); pick(-value.b); pick(+value.s); pick(~value.c);
  pick(-value.l); pick(+value.f); pick(!value.flag); pick(value.b++); pick(++value.s); pick(value.c--);
 }
}"#;
    let result = resolved(source, &FactSet::default());
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    let calls = selected(&result.program, "Probe", "uses", "pick");
    let expected = [PrimitiveType::Double, PrimitiveType::Double, PrimitiveType::Int, PrimitiveType::Int,
        PrimitiveType::Int, PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Boolean,
        PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Char];
    assert_eq!(calls.len(), expected.len());
    for (call, primitive) in calls.iter().zip(expected) {
        assert_eq!(call.arg_target_types, vec![JavaType::Primitive(primitive)]);
        let receipt = call.invocation.as_ref().unwrap();
        assert!(receipt.structurally_valid()); assert_eq!(receipt.phase, InvocationPhase::StrictFixed);
        assert_eq!(receipt.argument_targets, call.arg_target_types);
        assert_eq!(call.arg_coercions[0].actual, JavaType::Primitive(primitive));
    }
}
#[test]
fn source_unary_primitive_result_table_is_shared_with_typeenv_inference() {
    for primitive in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Char, PrimitiveType::Int,
        PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Double] {
        let mut env = TypeEnv::new(); env.insert_local("value", JavaType::Primitive(primitive));
        for op in [UnaryOp::Pos, UnaryOp::Neg] {
            let expected = if matches!(primitive, PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char) { PrimitiveType::Int } else { primitive };
            assert_eq!(infer_expr_type(&Expr::Unary { op, expr: Box::new(Expr::Var("value".into(), Default::default())) }, &env), JavaType::Primitive(expected));
        }
        for op in [UnaryOp::PreInc, UnaryOp::PreDec, UnaryOp::PostInc, UnaryOp::PostDec] {
            assert_eq!(crate::types::unary_result_type(op, &JavaType::Primitive(primitive), None), Some(JavaType::Primitive(primitive)));
        }
    }
    assert!(crate::types::unary_result_type(UnaryOp::Neg, &JavaType::Primitive(PrimitiveType::Boolean), None).is_none());
    assert!(crate::types::unary_result_type(UnaryOp::BitNot, &JavaType::Primitive(PrimitiveType::Double), None).is_none());
}
#[test]
fn source_unary_native_wrappers_require_exact_source_and_fact_authority() {
    let source = "class Probe { java.lang.Integer value; }";
    let parsed = crate::parser::parse_java_source(source); let symbols = source_symbols_from_program(&parsed.program);
    let mut env = TypeEnv::new(); env.insert_local("p", JavaType::Named { name: "Probe".into(), args: vec![] });
    let expr = crate::parser::parse_expr("-p.value");
    assert_eq!(infer_source_expr_type_with_facts(&expr, "Probe", &symbols, &env, &FactSet::default()), JavaType::Primitive(PrimitiveType::Int));
    let update = crate::parser::parse_expr("p.value++");
    assert_eq!(infer_source_expr_type_with_facts(&update, "Probe", &symbols, &env, &FactSet::default()), crate::parser::parse_hierarchy_type("java.lang.Integer"));
    let mut overridden = FactSet::default(); overridden.hierarchy_overrides.push(crate::facts::HierarchyOverride {
        type_name: "java.lang.Integer".into(), strategy: crate::facts::HierarchyStrategy::ErasedObject,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(matches!(infer_source_expr_type_with_facts(&expr, "Probe", &symbols, &env, &overridden), JavaType::Unknown(_)));
    let parsed = crate::parser::parse_java_source("class Integer {} class Probe { Integer value; java.lang.Integer nativeValue; }");
    let symbols = source_symbols_from_program(&parsed.program);
    assert!(matches!(infer_source_expr_type_with_facts(&expr, "Probe", &symbols, &env, &FactSet::default()), JavaType::Unknown(_)));
    assert_eq!(infer_source_expr_type_with_facts(&crate::parser::parse_expr("-p.nativeValue"), "Probe", &symbols, &env, &FactSet::default()), JavaType::Primitive(PrimitiveType::Int));
    let mut binder = TypeEnv::new(); binder.insert_local("value", crate::parser::parse_hierarchy_type("Integer"));
    binder.insert_type_param_bound("Integer", crate::parser::parse_hierarchy_type("java.lang.Number"));
    let binder_program = crate::parser::parse_java_source("class Probe {}");
    let binder_symbols = source_symbols_from_program(&binder_program.program);
    assert!(matches!(infer_source_expr_type_with_facts(&crate::parser::parse_expr("-value"), "Probe", &binder_symbols, &binder, &FactSet::default()), JavaType::Unknown(_)));
}
#[test]
fn source_unary_invalid_reference_never_recovers_singleton_or_object_overload() {
    let result = resolved("class Integer {} class Probe { static void take(Object x) {} static void uses(Integer value) { take(-value); } }", &FactSet::default());
    assert!(result.diagnostics.has_errors());
    assert!(result.diagnostics.iter().any(|d| d.code() == "resolve_call_ambiguous" && d.message().contains("UnknownFallback")));
    assert!(selected(&result.program, "Probe", "uses", "take").is_empty());
}
