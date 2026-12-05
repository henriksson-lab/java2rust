use super::*;

const SOURCE: &str = r#"class Probe extends Exception {
    Probe() { this((Throwable)null); }
    Probe(Throwable cause) { super(cause); }
    Probe(int ignored) {}
    static Object ex(Throwable cause) { return new Exception(cause); }
    static Object assertion(Throwable cause) { return new AssertionError(cause); }
    static Object text() { return new Exception((String)null); }
    Object field = new Exception((Throwable)null);
    { Object local = new AssertionError((Object)null); }
}"#;

fn owned() -> (PathBuf, PathBuf, Arc<VerifiedOriginalEnvironment>, crate::parser::ParsedProgram) {
    let root = std::env::temp_dir().join(format!("prepared-constructor-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Probe.java");
    std::fs::write(&path, SOURCE).unwrap();
    let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap();
    (root, path, Arc::new(environment), crate::parser::parse_java_source(SOURCE))
}

#[test]
fn prepared_constructor_selections_retain_exact_overloads_contexts_and_chain_sites() {
    let (root, path, environment, parsed) = owned();
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let mut program = parsed.program.clone();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program, SOURCE)], Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
        })).unwrap();
    let replay = receipt.seal_prepared(&program, &[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let catalogue = replay.constructor_selections().unwrap();
    let mut descriptors = Vec::new();
    let mut initializer_kinds = Vec::new();
    for (caller, site) in &parsed.original_syntax.executable_new_sites {
        let selected = catalogue.new_selection(&path, OriginalTypeUnitRole::Primary, caller, *site).unwrap().unwrap();
        assert_eq!(selected.context(), caller);
        assert_eq!(selected.original_site(), Some(*site));
        assert_eq!(selected.kind(), ConstructorEdgeKind::New);
        assert_eq!(selected.target_module(), "java.base");
        assert_eq!(selected.target_origin(), ConstructorTargetOrigin::Class);
        assert!(selected.target_source_declaration().is_none() && selected.target_source_owner().is_none());
        descriptors.push((SOURCE[site.start()..site.end()].to_owned(), selected.target_binary_owner().to_owned(),
            selected.declared_erasure_descriptor().to_owned()));
        initializer_kinds.push(caller.kind());
        assert!(catalogue.new_selection(&path, OriginalTypeUnitRole::Context, caller, *site).unwrap().is_none());
        assert!(catalogue.new_selection(&path, OriginalTypeUnitRole::Primary, caller,
            Span::new(site.start() + 1, site.end())).unwrap().is_none());
        let other = parsed.original_syntax.executable_new_sites.iter().find(|(other, _)| other != caller).unwrap();
        assert!(catalogue.new_selection(&path, OriginalTypeUnitRole::Primary, &other.0, *site).unwrap().is_none());
    }
    assert!(descriptors.contains(&("new Exception(cause)".into(), "java.lang.Exception".into(), "(Ljava/lang/Throwable;)V".into())));
    assert!(descriptors.contains(&("new AssertionError(cause)".into(), "java.lang.AssertionError".into(), "(Ljava/lang/Object;)V".into())));
    assert!(descriptors.contains(&("new Exception((String)null)".into(), "java.lang.Exception".into(), "(Ljava/lang/String;)V".into())));
    assert!(initializer_kinds.contains(&"FIELD_INITIALIZER") && initializer_kinds.contains(&"INSTANCE_INITIALIZER"));
    let mut kinds = Vec::new();
    for edge in environment.constructor_edges.iter().filter(|edge| edge.kind != ConstructorEdgeKind::New) {
        let caller = edge.caller.as_ref().unwrap();
        let selected = catalogue.chain_selection(&path, OriginalTypeUnitRole::Primary, caller, edge.kind, edge.site).unwrap().unwrap();
        assert_eq!(selected.declared_erasure_descriptor(), edge.descriptor);
        assert_eq!(selected.target_binary_owner(), edge.target_binary);
        assert_eq!(catalogue.chain_selection_for_caller(&path, OriginalTypeUnitRole::Primary, caller, edge.kind)
            .unwrap().unwrap().original_site(), edge.site);
        if edge.kind == ConstructorEdgeKind::This {
            assert_eq!(selected.target_origin(), ConstructorTargetOrigin::SourceDeclared);
            assert!(selected.target_source_declaration().is_some() && selected.target_source_owner().is_some());
            assert_eq!(selected.declared_erasure_descriptor(), "(Ljava/lang/Throwable;)V");
        }
        assert!(catalogue.chain_selection(&path, OriginalTypeUnitRole::Primary, caller, edge.kind,
            Some(Span::new(0, 1))).unwrap().is_none());
        kinds.push(edge.kind);
    }
    assert!(kinds.contains(&ConstructorEdgeKind::This) && kinds.contains(&ConstructorEdgeKind::Super)
        && kinds.contains(&ConstructorEdgeKind::ImplicitSuper));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn prepared_constructor_selections_refuse_stale_and_nonmatching_raw_census() {
    let (root, path, environment, parsed) = owned();
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let input = |role, source: &'static str| OriginalTypeSelectionInput { path: Some(path.as_path()), role, source, program: &parsed.program };
    assert!(context.validate_raw_units(&[input(OriginalTypeUnitRole::Context, SOURCE)]).is_err());
    assert!(context.validate_raw_units(&[input(OriginalTypeUnitRole::Primary, "class Other {}")]).is_err());
    let catalogue = context.validate_raw_units(&[input(OriginalTypeUnitRole::Primary, SOURCE)]).unwrap().constructor_selections().unwrap();
    let (caller, site) = &parsed.original_syntax.executable_new_sites[0];
    std::fs::write(&path, SOURCE.replace("Probe(int ignored)", "Probe(long ignored)")).unwrap();
    // Snapshot lookup itself performs no disk hashing. The capture/query
    // bookends still reject the now-stale environment, and the historical
    // explicit-only snapshot API must not gain implicit-super permission.
    let implicit = environment.constructor_edges.iter().find(|row| row.kind == ConstructorEdgeKind::ImplicitSuper).unwrap();
    let ctor = implicit.caller.as_ref().unwrap();
    assert!(environment.constructor_chain_selection_for_preparation_snapshot(
        &path, ctor, ConstructorEdgeKind::ImplicitSuper).unwrap().is_some());
    assert!(environment.constructor_chain_selection_snapshot(
        &path, ctor, ConstructorEdgeKind::ImplicitSuper).unwrap().is_none());
    assert!(catalogue.new_selection(&path, OriginalTypeUnitRole::Primary, caller, *site).is_err());
    assert!(context.validate_raw_units(&[input(OriginalTypeUnitRole::Primary, SOURCE)]).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
