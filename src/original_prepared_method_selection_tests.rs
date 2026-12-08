use super::*;

#[test]
fn prepared_method_snapshot_candidate_filter_preserves_reparsed_site_and_duplicate_authority() {
    let (root, path, environment, parsed) = owned();
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let inputs = [OriginalTypeSelectionInput {
        path: Some(&path), role: OriginalTypeUnitRole::Primary,
        source: SOURCE, program: &parsed.program,
    }];
    let mut catalogue = context.validate_raw_units(&inputs).unwrap().method_selections().unwrap();
    let original = call(&parsed, "super.toString()");
    let expected = catalogue.selection_for_call_snapshot(original).unwrap().unwrap().clone();
    let reparsed = crate::parser::parse_java_source(SOURCE);
    assert!(!Arc::ptr_eq(&parsed.original_syntax.unit, &reparsed.original_syntax.unit));
    let same = catalogue.selection_for_call_snapshot(call(&reparsed, "super.toString()")).unwrap().unwrap();
    assert_eq!(same.original_site(), expected.original_site());
    assert_eq!(same.declared_erasure_descriptor(), "()Ljava/lang/String;");

    let changed_source = SOURCE.replace("source override", "SOURCE override");
    assert_eq!(changed_source.len(), SOURCE.len());
    let changed = crate::parser::parse_java_source(&changed_source);
    let changed_site = call(&changed, "super.toString()");
    assert_eq!(changed_site.source_span(), original.source_span());
    assert_eq!(changed_site.original_name(), original.original_name());
    assert!(catalogue.selection_for_call_snapshot(changed_site).unwrap().is_none(),
        "equal cheap keys cannot authorize changed source text");

    let changed_context = SOURCE.replace("String lexical()", "String renamed()");
    assert_eq!(changed_context.len(), SOURCE.len());
    let changed = crate::parser::parse_java_source(&changed_context);
    let changed_site = call(&changed, "super.toString()");
    assert_eq!(changed_site.source_span(), original.source_span());
    assert_eq!(changed_site.original_name(), original.original_name());
    assert_ne!(changed_site.executable_context(), original.executable_context());
    assert!(catalogue.selection_for_call_snapshot(changed_site).unwrap().is_none(),
        "same-offset call in another original callable cannot borrow its receipt");

    // Ambiguity must be checked across the complete captured inventory before
    // a public query filters by unit path and role.
    let mut duplicate = expected;
    duplicate.path = root.join("Context.java");
    duplicate.role = OriginalTypeUnitRole::Context;
    catalogue.rows.push(duplicate);
    assert!(catalogue.selection_for_call_snapshot(original).is_err());
    assert!(catalogue.selection_for_call(&path, OriginalTypeUnitRole::Primary, original).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

const SOURCE: &str = r#"import java.util.List;
interface Text { String value(); }
class Base extends Exception {
    @Override public String getMessage() { return "source override"; }
}
class Client extends Base {
    String lexical() { return super.toString(); }
    String source() { return super.getMessage(); }
    String localized() { return super.getLocalizedMessage(); }
    static String scalar(int value) { return String.valueOf(value); }
    static String scalar(Object value) { return String.valueOf(value); }
    String poly(List<String> values) { return values.get(0); }
    String iface(Text text) { return text.value(); }
    Object field = String.valueOf(4);
    { String local = String.valueOf(5); }
    static { String local = String.valueOf(6); }
}
"#;

fn owned() -> (PathBuf, PathBuf, Arc<VerifiedOriginalEnvironment>, crate::parser::ParsedProgram) {
    let root = std::env::temp_dir().join(format!("prepared-method-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Client.java");
    std::fs::write(&path, SOURCE).unwrap();
    let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    (root, path, Arc::new(environment), parsed)
}
fn call<'a>(parsed: &'a crate::parser::ParsedProgram, text: &str) -> &'a OriginalCallSiteId {
    let mut matching = parsed.original_syntax.call_sites.iter().filter(|site| {
        let span = site.source_span(); &SOURCE[span.start()..span.end()] == text
    });
    let selected = matching.next().unwrap();
    assert!(matching.next().is_none());
    selected
}

#[test]
fn prepared_method_catalogue_retains_actual_super_source_overload_and_initializer_selections() {
    let (root, path, environment, parsed) = owned();
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let mut program = parsed.program.clone();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program, SOURCE)], Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
        })).unwrap();
    let replay = receipt.seal_prepared(&program, &[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let catalogue = replay.method_selections().unwrap();
    let selected = |text| catalogue.selection_for_call(&path, OriginalTypeUnitRole::Primary, call(&parsed, text)).unwrap().unwrap();
    for (text, name) in [("super.toString()", "toString"), ("super.getLocalizedMessage()", "getLocalizedMessage")] {
        let row = selected(text);
        assert_eq!(row.target_binary_owner(), "java.lang.Throwable");
        assert_eq!(row.target_module(), "java.base");
        assert_eq!(row.target_origin(), "CLASS");
        assert_eq!(row.java_name(), name);
        assert_eq!(row.declared_erasure_descriptor(), "()Ljava/lang/String;");
        assert_eq!(row.invocation_mode(), InvocationMode::Special);
        assert_eq!(row.receiver_role(), ReceiverRole::Super);
        assert_eq!(row.original_site(), call(&parsed, text));
        assert_eq!(row.path(), path.canonicalize().unwrap());
        assert_eq!(row.role(), OriginalTypeUnitRole::Primary);
        assert!(row.target_source_declaration().is_none() && row.target_source_owner().is_none());
        assert!(row.receiver_span().is_some());
    }
    let source = selected("super.getMessage()");
    assert_eq!(source.target_binary_owner(), "Base");
    assert_eq!(source.target_origin(), "SOURCE_DECLARED");
    assert_eq!(source.target_module(), "");
    assert_eq!(source.invocation_mode(), InvocationMode::Special);
    assert!(source.target_source_declaration().is_some() && source.target_source_owner().is_some());
    let mut scalar = parsed.original_syntax.call_sites.iter().filter(|site| site.original_name() == "valueOf")
        .map(|site| catalogue.selection_for_call_snapshot(site).unwrap().unwrap()).collect::<Vec<_>>();
    assert!(scalar.iter().any(|row| row.declared_erasure_descriptor() == "(I)Ljava/lang/String;"));
    assert!(scalar.iter().any(|row| row.declared_erasure_descriptor() == "(Ljava/lang/Object;)Ljava/lang/String;"));
    assert!(scalar.iter().all(|row| row.invocation_mode() == InvocationMode::Static));
    for kind in ["FIELD_INITIALIZER", "INSTANCE_INITIALIZER", "STATIC_INITIALIZER"] {
        assert!(scalar.iter().any(|row| row.context().kind() == kind), "missing exact context {kind}");
    }
    scalar.clear();
    let generic = selected("values.get(0)");
    assert_eq!(generic.declared_erasure_descriptor(), "(I)Ljava/lang/Object;");
    assert_eq!(generic.instantiated_descriptor(), "(I)Ljava/lang/String;");
    assert_eq!(generic.invocation_result_descriptor(), "Ljava/lang/String;");
    assert_eq!(generic.argument_descriptors(), ["I"]);
    let interface = selected("text.value()");
    assert_eq!(interface.invocation_mode(), InvocationMode::Interface);
    assert_eq!(interface.target_origin(), "SOURCE_DECLARED");
    assert!(catalogue.selection_for_call(&path, OriginalTypeUnitRole::Context, call(&parsed, "super.toString()"))
        .unwrap().is_none());
    let foreign = crate::parser::parse_java_source("class Foreign { String lexical(){return super.toString();} }");
    assert!(catalogue.selection_for_call_snapshot(&foreign.original_syntax.call_sites[0]).unwrap().is_none());
    check_resolved_method_body_queries(&replay, &program);
    std::fs::write(&path, SOURCE.replace("source override", "changed override")).unwrap();
    assert!(catalogue.selection_for_call(&path, OriginalTypeUnitRole::Primary, call(&parsed, "super.toString()")).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

fn check_resolved_method_body_queries(replay: &crate::original_string_type_binding::PreparedOriginalTypeReplay,
    program: &crate::java_ir::Program) {
    use crate::java_ir::{Expr, Member, Stmt};
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(program, Arc::clone(replay)).unwrap();
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        program, crate::diagnostics::DiagnosticBag::new(), &symbols, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let scope = replay.constructor_body_scope(&resolved.program).unwrap().unwrap();
    let owner = resolved.program.types.iter().find(|owner| owner.name == "Client").unwrap();
    let wrong_owner = resolved.program.types.iter().find(|owner| owner.name == "Base").unwrap();
    let mut calls = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expression| {
        if matches!(expression, Expr::Call { .. }) { calls.push(expression.clone()); }
    });
    assert!(!calls.is_empty());
    for expression in &calls {
        let Expr::Call { origin, .. } = expression else { unreachable!() };
        let selected = scope.method_selection(owner, expression).unwrap().unwrap();
        assert_eq!(selected.original_selection().original_site(), origin.original_site().unwrap());
        assert!(scope.method_selection(wrong_owner, expression).unwrap().is_none());
    }
    let lexical = calls.iter().find(|expression| matches!(expression,
        Expr::Call { receiver: Some(receiver), name, .. }
            if matches!(receiver.as_ref(), Expr::Super) && matches!(name.as_str(), "toString" | "to_string"))).unwrap();
    let mut changed_receiver = lexical.clone();
    if let Expr::Call { receiver, .. } = &mut changed_receiver { *receiver = Some(Box::new(Expr::This)); }
    assert!(scope.method_selection(owner, &changed_receiver).unwrap().is_none(), "copied original call site cannot bless a changed receiver");
    let mut changed_name = lexical.clone();
    if let Expr::Call { name, .. } = &mut changed_name { *name = "hashCode".into(); }
    assert!(scope.method_selection(owner, &changed_name).unwrap().is_none(), "copied original call site cannot bless a changed method name");
    let mut replaced_owner = owner.clone();
    replaced_owner.name = "Replacement".into();
    assert!(scope.method_selection(&replaced_owner, lexical).unwrap().is_none(), "original root identity alone cannot bless a replaced declaration");
    let mut changed_program = resolved.program.clone();
    let current = changed_program.types.iter_mut().find(|owner| owner.name == "Client").unwrap();
    let method = current.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "lexical" => Some(method), _ => None,
    }).unwrap();
    method.body.as_mut().unwrap().statements = vec![Stmt::Return(Some(changed_receiver))];
    assert!(replay.matches_current_declaration_census(&changed_program));
    assert!(replay.constructor_body_scope(&changed_program).unwrap().is_none(),
        "changed current method body is outside the actual resolver publication");
}

#[test]
fn prepared_method_catalogue_refuses_duplicate_rows_and_missing_authority_never_guesses() {
    let (root, path, environment, parsed) = owned();
    let mut duplicate = environment.as_ref().clone();
    duplicate.executable_edges.extend(duplicate.executable_edges.clone());
    let context = Arc::new(duplicate).type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let inputs = [OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Primary,
        source: SOURCE, program: &parsed.program }];
    assert!(context.validate_raw_units(&inputs).unwrap().method_selections().is_err());
    let mut missing = environment.as_ref().clone();
    missing.executable_edges.clear();
    let context = Arc::new(missing).type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let catalogue = context.validate_raw_units(&inputs).unwrap().method_selections().unwrap();
    assert!(catalogue.selection_for_call_snapshot(call(&parsed, "super.toString()")).unwrap().is_none(),
        "spelling and superclass metadata cannot reconstruct a missing original METHOD observation");
    let text = "class Plain {int value(){return 1;}}";
    let mut plain = crate::parser::parse_java_source(text).program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut plain, text)]).unwrap();
    let replay = receipt.seal_prepared(&plain, &[&plain],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    assert!(replay.method_selections().is_none(), "compatibility preparation has no owned METHOD authority");
    std::fs::remove_dir_all(root).unwrap();
}
