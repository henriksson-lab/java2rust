//! Original SOURCE invocation -> callback capture domain contracts.
use super::*;

const SOURCE: &str = r#"
import java.util.function.Consumer;
import java.util.function.Supplier;
class CaptureArgumentDomains {
 static Consumer<Node> GLOBAL;
 static class Node { int value; void touch(Node other) { value++; } }
 static Consumer<Node> install(Consumer<Node> value) { GLOBAL=value; return value; }
 static void many(Consumer<Node>... values) { GLOBAL=values[0]; }
 static class Holder { Holder(Consumer<Node> value) { GLOBAL=value; } }
 static class Child extends Holder {
   Child(Node[] cells) { super(n -> { cells[0].value++; }); }
 }
 static Consumer<Node> direct() {
   Node[] cells={new Node()};
   return install(n -> { cells[0].value++; });
 }
 static Consumer<Node> branches(boolean flag) {
   Node[] cells={new Node()};
   return install(flag ? n -> { cells[0].value++; } : (Consumer<Node>)(n -> { cells[0].value+=2; }));
 }
 static void constructed() {
   Node[] cells={new Node()};
   new Holder(n -> { cells[0].value++; });
 }
 static void expanded() {
   Node[] cells={new Node()};
   many(n -> { cells[0].value++; }, n -> { cells[0].value+=2; });
 }
 static void fixed(Consumer<Node>[] callbacks) { many(callbacks); }
 static Consumer<Node> nested() {
   Node[] cells={new Node()};
   return n -> { install(x -> { cells[0].value++; }); };
 }
 static Supplier<Consumer<Node>> factory(Supplier<Consumer<Node>> value) { return value; }
 static Supplier<Consumer<Node>> expression() {
   Node[] cells={new Node()};
   return factory(() -> n -> { cells[0].value++; });
 }
 static Supplier<Consumer<Node>> expressionReference(Node node) { return factory(() -> node::touch); }
 static Consumer<Node> bound(Node node) { return install(node::touch); }
}
"#;

/// Authenticate real JDK19 TYPE observations before resolution; no selected
/// invocation or expression is fabricated for the positive contracts.
fn prepared() -> ResolvedProgram {
    let rows = vec![("CaptureArgumentDomains.java", SOURCE)];
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let root = std::env::temp_dir().join(format!(
        "native-original-selection-diagnostic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let files = rows
        .iter()
        .map(|(path, text)| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
            file
        })
        .collect::<Vec<_>>();
    let mut units = rows
        .iter()
        .map(|(_, text)| crate::parser::parse_java_source(text))
        .collect::<Vec<_>>();
    assert!(units.iter().all(|unit| !unit.diagnostics.has_errors()));
    let original = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let selections = files
        .iter()
        .zip(&units)
        .map(|(file, unit)| (file.clone(), OriginalTypeUnitRole::Primary, unit))
        .collect::<Vec<_>>();
    let context = original.type_selection_context(&selections).unwrap();
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    let original_rows = files
        .iter()
        .zip(&units)
        .map(|(file, unit)| (file.clone(), unit))
        .collect::<Vec<_>>();
    facts.original_object_equals_context =
        Some(original.object_equals_context(&original_rows).unwrap());
    facts.original_object_hash_context =
        Some(original.object_hash_context(&original_rows).unwrap());
    facts.original_raw_collection_context =
        Some(original.raw_collection_context(&original_rows).unwrap());
    let identities = files
        .iter()
        .map(|file| (Some(file.as_path()), OriginalTypeUnitRole::Primary))
        .collect::<Vec<_>>();
    let census = {
        let mut raw = units
            .iter_mut()
            .zip(&rows)
            .map(|(unit, (_, text))| (&mut unit.program, *text))
            .collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut raw,
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &identities,
            }),
        )
        .unwrap()
    };
    let scopes = crate::scoped_type_parameters::original_scopes_for_programs(
        &units.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
    );
    let mut names = std::collections::BTreeSet::new();
    if let Ok(scopes) = &scopes {
        scopes.reserve_identifiers(&mut names);
    }
    for (unit, (_, text)) in units.iter_mut().zip(&rows) {
        assert!(
            crate::prepare_program_after_parse_with_scopes(
                &mut unit.program,
                text,
                &scopes,
                &mut names
            )
            .is_empty()
        );
    }
    {
        let mut programs = units
            .iter_mut()
            .map(|unit| &mut unit.program)
            .collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut programs);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {
            assert!(binders.normalize(program).is_empty());
        }
        crate::resolve::normalize_native_optional_units(&mut programs);
    }
    let mut program = Program::default();
    for unit in &units {
        crate::merge_program_context(&mut program, unit.program.clone());
    }
    let prepared = census
        .seal_prepared(
            &program,
            &units.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
            PreparedNamespaceMerge::Empty,
        )
        .unwrap();

    let symbols = source_symbols_from_prepared_original_types(&program, prepared).unwrap();
    let external = crate::effective_external_facts_with_stdlib(&facts, None);
    let result = resolve_prepared_program_with_source_symbols_and_facts(
        &program,
        DiagnosticBag::new(),
        &symbols,
        &external,
    );
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    std::fs::remove_dir_all(root).unwrap();
    result
}

fn method_calls<'a>(program: &'a Program, method_name: &str) -> Vec<ResolvedCall> {
    let mut result = vec![];
    for ty in &program.types {
        for member in &ty.members {
            if let Member::Method(method) = member
                && method.name == method_name
                && let Some(body) = &method.body
            {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if let Expr::Call {
                        resolved: Some(call),
                        ..
                    } = expr
                    {
                        result.push(call.clone());
                    }
                });
            }
        }
    }
    result
}
fn owners<'a>(result: &'a ResolvedProgram, method: &str) -> Vec<&'a CaptureOwner> {
    result
        .facts
        .captures
        .owners
        .iter()
        .filter(|owner| {
            matches!(&owner.origin,
        CaptureOrigin::Method{method_name,..} if method_name==method)
        })
        .collect()
}
fn consumer(ty: &JavaType) -> bool {
    matches!(ty,JavaType::Named{name,args}if matches!(name.as_str(),"Consumer"|"java.util.function.Consumer")&&args.len()==1)
}

#[test]
fn original_source_call_argument_captures_array_child_in_sync_callback_graph() {
    let result = prepared();
    let calls = method_calls(&result.program, "direct");
    let call = calls
        .iter()
        .find(|call| call.rust_name == "install")
        .expect("actual selected install");
    assert!(
        call.invocation.is_some() && call.invocation_is_consistent(),
        "{call:#?}"
    );
    assert!(consumer(selected_call_capture_target(call, 0, 1).unwrap()));
    let direct = owners(&result, "direct");
    assert_eq!(direct.len(), 1, "one original lambda, no duplicated walk");
    assert!(
        direct[0].target_type.as_ref().is_some_and(consumer),
        "{:?}",
        direct[0]
    );
    assert!(
        direct[0]
            .captures
            .iter()
            .any(|capture| capture.name == "cells" && matches!(capture.ty, JavaType::Array(_)))
    );
    let usage = crate::usage::analyze_usage_with_facts(&result.program, &result.facts);
    let plan = crate::storage_strategy::plan_storage_strategies_from_facts(
        &result.program,
        &usage,
        &result.facts,
    );
    assert!(plan.native_callback_requires_sync("Consumer"));
    let node = result
        .program
        .types
        .iter()
        .flat_map(|ty| {
            std::iter::once(ty).chain(ty.members.iter().filter_map(|member| {
                if let Member::Type(ty) = member {
                    Some(ty)
                } else {
                    None
                }
            }))
        })
        .find(|ty| ty.name.ends_with(".Node"))
        .expect("original nested Node");
    assert!(
        plan.placement(&node.name).sync(),
        "captured array child must share canonical SOURCE domain: {}",
        node.name
    );
}

#[test]
fn original_nested_constructor_and_poly_branch_targets_are_recorded_once() {
    let result = prepared();
    for (method, count) in [
        ("branches", 2),
        ("constructed", 1),
        ("expanded", 2),
        ("nested", 2),
        ("bound", 1),
    ] {
        let actual = owners(&result, method);
        assert_eq!(actual.len(), count, "{method}: {actual:#?}");
        assert!(
            actual
                .iter()
                .all(|owner| owner.target_type.as_ref().is_some_and(consumer)),
            "{method}: {actual:#?}"
        );
    }
    let child=result.facts.captures.owners.iter().find(|owner|matches!(&owner.origin,CaptureOrigin::Constructor{type_name}if type_name.ends_with(".Child"))).expect("super argument capture");
    assert!(
        child.target_type.as_ref().is_some_and(consumer),
        "{child:?}"
    );
    let bound = owners(&result, "bound");
    assert_eq!(
        bound[0]
            .captures
            .iter()
            .filter(|capture| capture.name == "node")
            .count(),
        1
    );
}

#[test]
fn original_varargs_targets_are_per_actual_and_invalid_receipts_grant_nothing() {
    let result = prepared();
    let calls = method_calls(&result.program, "expanded");
    let call = calls
        .iter()
        .find(|call| call.rust_name.starts_with("many"))
        .unwrap();
    let receipt = call
        .invocation
        .as_ref()
        .expect("actual original variable-arity selection");
    assert!(matches!(
        receipt.layout,
        crate::java_ir::InvocationLayout::ExpandedVarargs { fixed_count: 0, .. }
    ));
    assert_eq!(
        call.arg_target_types.len(),
        1,
        "formal array stays separate"
    );
    for index in 0..2 {
        assert!(consumer(
            selected_call_capture_target(call, index, 2).unwrap()
        ));
    }
    assert!(
        selected_call_capture_target(call, 0, 1).is_none(),
        "actual arity mismatch"
    );
    let mut inconsistent = call.clone();
    inconsistent.invocation.as_mut().unwrap().argument_targets[0] =
        JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
    assert!(selected_call_capture_target(&inconsistent, 0, 2).is_none());
    let mut wrong_layout = call.clone();
    wrong_layout.invocation.as_mut().unwrap().layout = crate::java_ir::InvocationLayout::Fixed;
    assert!(selected_call_capture_target(&wrong_layout, 0, 2).is_none());
    let mut pending = call.clone();
    pending
        .invocation
        .as_mut()
        .unwrap()
        .pending_poly_arguments
        .push(0);
    assert!(selected_call_capture_target(&pending, 0, 2).is_none());
    let mut absent = call.clone();
    absent.invocation = None;
    assert!(
        selected_call_capture_target(&absent, 0, 2).is_none(),
        "arity/formal spelling alone is not a selected target"
    );
    let fixed = method_calls(&result.program, "fixed");
    let fixed = fixed
        .iter()
        .find(|call| call.rust_name.starts_with("many"))
        .unwrap();
    assert!(matches!(
        selected_call_capture_target(fixed, 0, 1),
        Some(JavaType::Array(_))
    ));
    assert!(
        !consumer(selected_call_capture_target(fixed, 0, 1).unwrap()),
        "fixed array must not become a SAM component"
    );
}

#[test]
fn original_expression_lambda_results_preserve_nested_lambda_and_bound_reference_targets() {
    let result = prepared();
    for method in ["expression", "expressionReference"] {
        let actual = owners(&result, method);
        assert_eq!(
            actual.len(),
            2,
            "one outer and one inner owner: {actual:#?}"
        );
        assert_eq!(
            actual
                .iter()
                .filter(|owner| owner.target_type.as_ref().is_some_and(consumer))
                .count(),
            1,
            "inner Consumer: {actual:#?}"
        );
        assert_eq!(actual.iter().filter(|owner|matches!(&owner.target_type,Some(JavaType::Named{name,..})if matches!(name.as_str(),"Supplier"|"java.util.function.Supplier"))).count(),1,"outer Supplier: {actual:#?}");
    }
    let refs = owners(&result, "expressionReference");
    let reference = refs
        .iter()
        .find(|owner| owner.kind == CaptureOwnerKind::MethodReference)
        .unwrap();
    let outer = refs
        .iter()
        .find(|owner| owner.kind == CaptureOwnerKind::Lambda)
        .unwrap();
    assert_eq!(
        outer
            .captures
            .iter()
            .filter(|capture| capture.name == "node")
            .count(),
        1,
        "outer Supplier retains bound reference creator input once"
    );
    assert_eq!(
        reference
            .captures
            .iter()
            .filter(|capture| capture.name == "node")
            .count(),
        1
    );
}
