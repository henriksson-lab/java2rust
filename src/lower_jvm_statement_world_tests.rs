//! Statement consumers must enter the selected physical world before Native intrinsics.
use super::*;

const SOURCE: &str = r#"
class StatementWorldProbe {
 static void discarded(java.util.List<String> target, java.util.List<String> source,
                       java.util.Map<String,String> map, java.util.Map<String,String> more,
                       String key) {
  target.addAll(source);
  target.removeAll(source);
  target.retainAll(source);
  target.containsAll(source);
  map.remove(key);
  map.putAll(more);
  map.clear();
  java.util.Collections.sort(target);
 }
}
"#;

fn method(program: &Program) -> &crate::java_ir::MethodDecl {
    program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap()
}
fn parameter_env(method: &crate::java_ir::MethodDecl, ctx: LowerCtx) -> ShapeEnv {
    let mut env = ShapeEnv::new();
    for parameter in &method.params {
        let shape = ctx
            .representations
            .project_world_slot(&RustSlotShape::for_storage(parameter.ty.clone()));
        env.insert_param_shape_with_java_type_and_binding(
            parameter.name.clone(),
            shape,
            parameter.ty.clone(),
            parameter.binding.clone(),
        );
    }
    env
}
fn lower_statement(stmt: &Stmt, env: &mut ShapeEnv, ctx: LowerCtx) -> String {
    let mut statements = Vec::new();
    lower_stmt(
        stmt,
        env,
        true,
        ctx,
        &ExprRefinements::default(),
        &mut statements,
    );
    emit::emit_statements(&statements, 0)
}

#[test]
fn jvm_discarded_collection_calls_require_the_bound_operation_plan() {
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&parsed.program, SOURCE)],
    )
    .unwrap();
    let representations = RepresentationPlan::default().with_world_plan(world);
    let base = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let current = method(&parsed.program);
    let ctx = LowerCtx {
        program: &parsed.program,
        representations: &representations,
        current_type: Some("StatementWorldProbe"),
        current_method: Some(&current.name),
        current_method_decl: Some(current),
        jvm_world_body: None,
        jvm_completion_scope: false,
        ..base
    };
    let mut env = parameter_env(current, ctx);
    let body = current.body.as_ref().unwrap();
    assert_eq!(body.statements.len(), 8);
    for statement in &body.statements {
        assert!(matches!(statement, Stmt::Expr(Expr::Call { .. })));
        let rendered = lower_statement(statement, &mut env, ctx);
        assert!(
            rendered.contains("JVM expression requires a bound exact-source operation plan"),
            "the original discarded call must fail at the JVM world gate: {rendered}"
        );
        for forbidden in [
            "__java_add_all_before",
            ".extend(",
            ".retain(",
            ".clear(",
            ".remove(",
            ".sort(",
            "JavaTrackedHashMap",
            "RwLock",
            "JavaException",
        ] {
            assert!(!rendered.contains(forbidden), "{forbidden}: {rendered}");
        }
        assert!(!env.is_shared_native_map_local("map"));
        assert!(!env.is_shared_native_map_local("more"));
    }
}

#[test]
fn native_discarded_add_all_keeps_its_existing_collection_intrinsic() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let base = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    assert!(!base.representations.world_plan().is_jvm());
    let current = method(&parsed.program);
    let ctx = LowerCtx {
        program: &parsed.program,
        current_type: Some("StatementWorldProbe"),
        current_method: Some(&current.name),
        current_method_decl: Some(current),
        ..base
    };
    let mut env = parameter_env(current, ctx);
    let rendered = lower_statement(&current.body.as_ref().unwrap().statements[0], &mut env, ctx);
    assert!(rendered.contains("__java_add_all_before"), "{rendered}");
    assert!(rendered.contains(".extend("), "{rendered}");
    assert!(
        !rendered.contains("bound exact-source operation plan"),
        "{rendered}"
    );
}

#[test]
fn jvm_world_never_promotes_a_logical_map_into_native_storage() {
    // This is the existing Native live-entry demand, retained deliberately to
    // check that a Native-only preparation consumer respects the world gate.
    let source = r#"
import java.util.HashMap;
import java.util.Map;
class InterfaceMapLocalEntries {
 static Integer mutate() {
  Map<String,Integer> values = new HashMap<>();
  values.put("a", 1);
  Map.Entry<String,Integer> entry = values.entrySet().iterator().next();
  return entry.setValue(7);
 }
}
"#;
    let parsed = crate::parser::parse_java_source_for_jvm(source);
    assert!(!parsed.diagnostics.has_errors());
    let native = crate::representation::plan_representations(
        &parsed.program,
        &crate::facts::FactSet::default(),
    );
    assert!(native.source_map_entry_uses_value_carrier());
    let current = method(&parsed.program);
    let body = current.body.as_ref().unwrap();
    let Stmt::VarDecl { name, ty, .. } = &body.statements[0] else {
        panic!("original local map declaration")
    };
    let Stmt::VarDecl {
        initializer: Some(entry),
        ..
    } = &body.statements[2]
    else {
        panic!("original entry acquisition")
    };
    let base = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let native_ctx = LowerCtx {
        program: &parsed.program,
        representations: &native,
        ..base
    };
    let mut native_env = ShapeEnv::new();
    native_env.insert_local(name.clone(), ty.clone());
    let mut native_out = Vec::new();
    promote_live_native_map_entries_in_expr(entry, &mut native_env, native_ctx, &mut native_out);
    assert!(native_env.is_shared_native_map_local(name));
    assert!(!native_out.is_empty());

    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&parsed.program, source)],
    )
    .unwrap();
    let jvm = native.clone().with_world_plan(world);
    let ctx = LowerCtx {
        representations: &jvm,
        ..native_ctx
    };
    let mut env = ShapeEnv::new();
    env.insert_local_shape_with_java_type(
        name.clone(),
        jvm.project_world_slot(&RustSlotShape::for_storage(ty.clone())),
        ty.clone(),
    );
    let mut out = Vec::new();
    promote_live_native_map_entries_in_expr(entry, &mut env, ctx, &mut out);
    assert!(out.is_empty(), "{}", emit::emit_statements(&out, 0));
    assert!(!env.is_shared_native_map_local(name));
}
