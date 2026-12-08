use super::*;
use crate::java_ir::*;
use std::collections::HashMap;
struct Fixture {
    root: PathBuf,
    path: PathBuf,
    source: String,
    parsed: crate::parser::ParsedProgram,
    environment: Arc<VerifiedOriginalEnvironment>,
}
impl Fixture {
    fn new(source: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "native_catch_type_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("CatchTypes.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let environment = Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            })
            .unwrap(),
        );
        Self {
            root,
            path,
            source: source.into(),
            parsed,
            environment,
        }
    }
    fn context(
        &self,
        environment: &Arc<VerifiedOriginalEnvironment>,
    ) -> VerifiedOriginalTypeSelectionContext {
        environment
            .type_selection_context(&[(
                self.path.clone(),
                OriginalTypeUnitRole::Primary,
                &self.parsed,
            )])
            .unwrap()
    }
    fn names(&self) -> HashMap<String, Option<String>> {
        self.parsed
            .program
            .types
            .iter()
            .filter_map(|ty| {
                ty.source_names
                    .as_ref()
                    .map(|n| (n.binary.clone(), Some(n.canonical.clone())))
            })
            .collect()
    }
    fn original(&self) -> &Member {
        self.parsed
            .program
            .types
            .iter()
            .flat_map(|t| &t.members)
            .find(|m| matches!(m,Member::Method(method) if method.name=="probe"))
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn catch_types(member: &Member) -> Vec<JavaType> {
    let mut member = member.clone();
    let mut result = Vec::new();
    let block = match &mut member {
        Member::Method(m) => m.body.as_mut().unwrap(),
        _ => panic!("method"),
    };
    catches(&mut block.statements, &mut |arm| {
        result.extend(arm.types.clone())
    });
    result
}
const SOURCE: &str = r#"import java.nio.charset.*; class CatchTypes {
 void probe() { try { CoderResult.UNDERFLOW.throwException(); }
 catch (MalformedInputException problemCode) { try {throw new RuntimeException();} catch (RuntimeException innerCode) {} } catch (CharacterCodingException problemCode) {} }
}"#;
#[test]
fn platform_catch_type_uses_its_exact_exception_parameter_row_and_current_body() {
    let f = Fixture::new(SOURCE);
    let context = f.context(&f.environment);
    let inputs = [OriginalTypeSelectionInput {
        path: Some(f.path.as_path()),
        role: OriginalTypeUnitRole::Primary,
        source: &f.source,
        program: &f.parsed.program,
    }];
    let census = context.validate_raw_units(&inputs).unwrap();
    let unit = census.unit(0).unwrap();
    let original = f.original();
    let names = f.names();
    assert_eq!(
        f.parsed
            .original_syntax
            .catch_sites()
            .iter()
            .filter(|site| site.parameter_name() == "problemCode")
            .count(),
        2,
        "repeated raw camelCase names have distinct immutable sites"
    );
    assert!(
        f.parsed
            .original_syntax
            .catch_sites()
            .iter()
            .any(|site| site.parameter_name() == "innerCode"),
        "nested catch participates in complete census"
    );
    let mut native_raw = original.clone();
    if let Member::Method(method) = &mut native_raw {
        catches(&mut method.body.as_mut().unwrap().statements, &mut |arm| {
            assert!(
                arm.origin.original_site().is_none(),
                "ordinary native TYPE join must not enable catch VALUE origins"
            )
        });
    }
    assert!(
        f.parsed
            .original_syntax
            .uses
            .iter()
            .any(|u| u.declaration.kind == "catch_formal_parameter"
                && u.declaration.raw_name == "problemCode")
    );
    let mut current = original.clone();
    let coverage = unit
        .bind_platform_catch_types(
            &mut current,
            original,
            &names,
            "java.nio.charset.MalformedInputException",
        )
        .expect("exact existing ordinary catch TYPE row");
    assert!(
        catch_types(&coverage).iter().any(
            |t| matches!(t,JavaType::Unknown(n)if n.starts_with("__CoveredOriginalCatchType:"))
        )
    );
    let mut tampered = current.clone();
    if let Member::Method(method) = &mut tampered {
        catches(&mut method.body.as_mut().unwrap().statements, &mut |arm| {
            if arm.types.iter().any(|t| matches!(t, JavaType::Unknown(_))) {
                arm.types = vec![JavaType::Named {
                    name: "java.lang.Exception".into(),
                    args: vec![],
                }];
            }
        });
    }
    assert!(!unit.restore_platform_catch_types(
        &mut tampered,
        original,
        &names,
        "java.nio.charset.MalformedInputException",
        true
    ));
    assert!(unit.restore_platform_catch_types(
        &mut current,
        original,
        &names,
        "java.nio.charset.MalformedInputException",
        true
    ));
    assert!(catch_types(&current).contains(&JavaType::Named {
        name: "java.nio.charset.MalformedInputException".into(),
        args: vec![]
    }));
    let mut edited = original.clone();
    if let Member::Method(m) = &mut edited {
        m.body.as_mut().unwrap().statements.push(Stmt::Return(None));
    }
    assert!(
        unit.bind_platform_catch_types(
            &mut edited,
            original,
            &names,
            "java.nio.charset.MalformedInputException"
        )
        .is_none()
    );
    let mut renamed = original.clone();
    if let Member::Method(method) = &mut renamed {
        catches(&mut method.body.as_mut().unwrap().statements, &mut |arm| {
            if arm.source_name == "problem_code" {
                arm.source_name = "other_code".into();
                arm.name = "other_code".into();
            }
        });
    }
    assert!(
        unit.bind_platform_catch_types(
            &mut renamed,
            original,
            &names,
            "java.nio.charset.MalformedInputException"
        )
        .is_none(),
        "edited IR spelling cannot acquire the raw declaration's receipt"
    );
    let mut duplicate = original.clone();
    if let Member::Method(method) = &mut duplicate {
        if let Stmt::Try { catches, .. } = &mut method.body.as_mut().unwrap().statements[0] {
            catches.push(catches[0].clone());
        }
    }
    assert!(
        unit.bind_platform_catch_types(
            &mut duplicate,
            original,
            &names,
            "java.nio.charset.MalformedInputException"
        )
        .is_none(),
        "complete catch census rejects an extra current arm"
    );
    for mutation in 0..3 {
        let mut environment = (*f.environment).clone();
        let row = environment
            .type_bindings
            .iter_mut()
            .find(|r| {
                r.binder_kind == "EXCEPTION_PARAMETER" && r.slice == "MalformedInputException"
            })
            .unwrap();
        match mutation {
            0 => row.binder_kind = "LOCAL_VARIABLE".into(),
            1 => row.start_utf16 += 1,
            _ => row.selected_type = row.selected_type.replace("java.base", "wrong.module"),
        }
        let environment = Arc::new(environment);
        let context = f.context(&environment);
        let census = context.validate_raw_units(&inputs).unwrap();
        let unit = census.unit(0).unwrap();
        let mut current = original.clone();
        assert!(
            unit.bind_platform_catch_types(
                &mut current,
                original,
                &names,
                "java.nio.charset.MalformedInputException"
            )
            .is_none(),
            "wrong declaration kind/site/module {mutation}"
        );
    }
}
#[test]
fn platform_catch_type_preserves_source_same_leaf_and_refuses_missing_observation() {
    let f = Fixture::new(
        "class MalformedInputException extends Exception {} class CatchTypes {void probe(){try {throw new MalformedInputException();}catch(MalformedInputException problemCode){}}}",
    );
    let names = f.names();
    let inputs = [OriginalTypeSelectionInput {
        path: Some(f.path.as_path()),
        role: OriginalTypeUnitRole::Primary,
        source: &f.source,
        program: &f.parsed.program,
    }];
    let context = f.context(&f.environment);
    let census = context.validate_raw_units(&inputs).unwrap();
    let unit = census.unit(0).unwrap();
    let original = f.original();
    let mut current = original.clone();
    unit.bind_platform_catch_types(
        &mut current,
        original,
        &names,
        "java.nio.charset.MalformedInputException",
    )
    .expect("SOURCE catch graph");
    assert!(unit.restore_platform_catch_types(
        &mut current,
        original,
        &names,
        "java.nio.charset.MalformedInputException",
        true
    ));
    assert!(catch_types(&current).contains(&JavaType::Named {
        name: "MalformedInputException".into(),
        args: vec![]
    }));
    let mut environment = (*f.environment).clone();
    environment
        .type_bindings
        .retain(|r| r.binder_kind != "EXCEPTION_PARAMETER");
    let environment = Arc::new(environment);
    let context = f.context(&environment);
    let census = context.validate_raw_units(&inputs).unwrap();
    let unit = census.unit(0).unwrap();
    let mut current = original.clone();
    assert!(
        unit.bind_platform_catch_types(
            &mut current,
            original,
            &names,
            "java.nio.charset.MalformedInputException"
        )
        .is_none()
    );
}

#[test]
fn catch_owner_candidates_keep_exact_reparsed_context_and_unique_inventory() {
    let fixture = Fixture::new(SOURCE);
    let context = fixture.context(&fixture.environment);
    let reparsed = crate::parser::parse_java_source(&fixture.source);
    let original = fixture.original();
    let reparsed_original = reparsed
        .program
        .types
        .iter()
        .flat_map(|ty| &ty.members)
        .find(|member| matches!(member,Member::Method(method)if method.name=="probe"))
        .unwrap();
    let (Member::Method(before), Member::Method(after)) = (original, reparsed_original) else {
        unreachable!()
    };
    assert!(
        !Arc::ptr_eq(
            before.original_type_context.as_ref().unwrap(),
            after.original_type_context.as_ref().unwrap()
        ),
        "genuine distinct parser allocation"
    );
    assert_eq!(
        original, reparsed_original,
        "exact original contents remain authoritative"
    );
    let names = fixture.names();
    let inputs = [OriginalTypeSelectionInput {
        path: Some(fixture.path.as_path()),
        role: OriginalTypeUnitRole::Primary,
        source: &fixture.source,
        program: &reparsed.program,
    }];
    let census = context.validate_raw_units(&inputs).unwrap();
    let unit = census.unit(0).unwrap();
    assert_eq!(
        owner_binary(&fixture.parsed.program, reparsed_original),
        Some("CatchTypes")
    );
    let mut current = reparsed_original.clone();
    unit.bind_platform_catch_types(
        &mut current,
        reparsed_original,
        &names,
        "java.nio.charset.MalformedInputException",
    )
    .expect("distinct reparse still has exact catch authority");
    assert!(unit.restore_platform_catch_types(
        &mut current,
        reparsed_original,
        &names,
        "java.nio.charset.MalformedInputException",
        true
    ));

    let mut changed_body = reparsed_original.clone();
    if let Member::Method(method) = &mut changed_body {
        method
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Return(None));
    }
    let mut changed_context = reparsed_original.clone();
    let foreign = crate::parser::parse_java_source(
        &(fixture.source.clone() + "\n// different original context\n"),
    );
    if let Member::Method(method) = &mut changed_context {
        method.original_type_context = Some(Arc::new(foreign.original_syntax));
    }
    for changed in [changed_body, changed_context] {
        let Member::Method(method) = &changed else {
            unreachable!()
        };
        assert_eq!(
            (&method.name, method.span),
            (&after.name, after.span),
            "cheap selector keys alone agree"
        );
        assert!(
            owner_binary(&fixture.parsed.program, &changed).is_none(),
            "exact member/context comparison still rejects candidate"
        );
        let mut current = changed.clone();
        assert!(
            unit.bind_platform_catch_types(
                &mut current,
                &changed,
                &names,
                "java.nio.charset.MalformedInputException"
            )
            .is_none()
        );
    }
    let mut duplicate = fixture.parsed.program.clone();
    duplicate.types.push(duplicate.types[0].clone());
    assert!(
        owner_binary(&duplicate, reparsed_original).is_none(),
        "full inventory rejects duplicate matching owners"
    );
    let inputs = [OriginalTypeSelectionInput {
        path: Some(fixture.path.as_path()),
        role: OriginalTypeUnitRole::Primary,
        source: &fixture.source,
        program: &duplicate,
    }];
    assert!(
        context.validate_raw_units(&inputs).is_err(),
        "public raw TYPE admission also refuses duplicate declarations"
    );
}

#[test]
fn qualified_catch_ancillary_fragments_require_the_complete_owned_type() {
    const QUALIFIED: &str = "class CatchTypes { void probe() { try {throw new RuntimeException();} catch (java.nio.charset.CoderMalfunctionError problemCode) {} } }";
    let f = Fixture::new(QUALIFIED);
    let raw = f.original();
    let intervals = ancillary_type_ranges(&f.environment, &f.path, raw, "CatchTypes").unwrap();
    assert_eq!(intervals.len(), 1);
    assert_eq!(
        &f.source[intervals[0].0..intervals[0].1],
        "java.nio.charset.CoderMalfunctionError"
    );
    assert!(
        f.environment
            .callable_types
            .iter()
            .any(|row| row.role == "QUALIFIER"
                && matches!(
                    row.provenance,
                    initializer_types::InitializerTypeProvenance::PackageQualifier
                )
                && row.slice == "java.nio.charset"),
        "real independent package fragments reproduce the raw callable census"
    );
    let assert_join =
        |environment: &Arc<VerifiedOriginalEnvironment>, current: &mut Member, expected: bool| {
            let context = f.context(environment);
            let census = context
                .validate_raw_units(&[OriginalTypeSelectionInput {
                    path: Some(f.path.as_path()),
                    role: OriginalTypeUnitRole::Primary,
                    source: &f.source,
                    program: &f.parsed.program,
                }])
                .unwrap();
            let unit = census.unit(0).unwrap();
            assert_eq!(
                unit.bind_platform_callable_body_types(
                    current,
                    raw,
                    &f.names(),
                    "java.nio.charset.CoderMalfunctionError"
                )
                .is_some(),
                expected
            );
        };
    assert_join(&f.environment, &mut raw.clone(), true);
    let mut edited = raw.clone();
    if let Member::Method(method) = &mut edited {
        method
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Return(None));
    }
    assert_join(&f.environment, &mut edited, false);
    for duplicate in [false, true] {
        let mut environment = (*f.environment).clone();
        let rows = environment
            .type_bindings
            .iter()
            .filter(|row| {
                row.binder_kind == "EXCEPTION_PARAMETER"
                    && row.slice == "java.nio.charset.CoderMalfunctionError"
            })
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        if duplicate {
            environment.type_bindings.push(rows[0].clone());
        } else {
            environment.type_bindings.retain(|row| row != &rows[0]);
        }
        let environment = Arc::new(environment);
        assert!(
            ancillary_type_ranges(&environment, &f.path, raw, "CatchTypes")
                .unwrap()
                .is_empty(),
            "package fragments alone cannot donate the missing/duplicate complete catch TYPE"
        );
        assert_join(&environment, &mut raw.clone(), false);
    }
    let mut value_fragment = (*f.environment).clone();
    let fragment = value_fragment
        .callable_types
        .iter_mut()
        .find(|row| row.role == "QUALIFIER" && row.slice == "java.nio.charset")
        .unwrap();
    fragment.provenance = initializer_types::InitializerTypeProvenance::ValueQualifier;
    assert_join(&Arc::new(value_fragment), &mut raw.clone(), false);
    let context = f.context(&f.environment);
    std::fs::write(&f.path, format!("{}\n// changed original source", f.source)).unwrap();
    assert!(
        context
            .validate_raw_units(&[OriginalTypeSelectionInput {
                path: Some(&f.path),
                role: OriginalTypeUnitRole::Primary,
                source: &f.source,
                program: &f.parsed.program
            }])
            .is_err(),
        "stale source cannot donate ancillary intervals"
    );
    std::fs::write(&f.path, &f.source).unwrap();
    let source = Fixture::new(
        "package own; class CoderMalfunctionError extends Error {} class CatchTypes {void probe(){try {throw new RuntimeException();}catch(own.CoderMalfunctionError problemCode){}}}",
    );
    let context = source.context(&source.environment);
    let census = context
        .validate_raw_units(&[OriginalTypeSelectionInput {
            path: Some(&source.path),
            role: OriginalTypeUnitRole::Primary,
            source: &source.source,
            program: &source.parsed.program,
        }])
        .unwrap();
    let mut current = source.original().clone();
    assert!(
        census
            .unit(0)
            .unwrap()
            .bind_platform_callable_body_types(
                &mut current,
                source.original(),
                &source.names(),
                "java.nio.charset.CoderMalfunctionError"
            )
            .is_some()
    );
    assert_eq!(
        catch_types(&current),
        vec![JavaType::Named {
            name: "own.CoderMalfunctionError".into(),
            args: vec![]
        }],
        "qualified SOURCE origin stays SOURCE"
    );
}

#[test]
fn actual_builtin_coder_packet_qualified_catch_keeps_its_callable_lease() {
    let source = include_str!("../../tests/fixtures/native_charset_coders/CharsetCodersProbe.java");
    let root = std::env::temp_dir().join(format!(
        "actual_coder_catch_type_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("CharsetCodersProbe.java");
    std::fs::write(&path, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let context = environment
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let census = context
        .validate_raw_units(&[OriginalTypeSelectionInput {
            path: Some(&path),
            role: OriginalTypeUnitRole::Primary,
            source,
            program: &parsed.program,
        }])
        .unwrap();
    // Match production original_source_type_names: nested SOURCE owners
    // participate in the namespace, and duplicate identities stay ambiguous.
    fn source_names(ty: &TypeDecl, names: &mut HashMap<String, Option<String>>) {
        if let Some(source) = ty
            .source_names
            .as_ref()
            .filter(|source| source.original_declaration.is_some())
        {
            names
                .entry(source.binary.clone())
                .and_modify(|entry| *entry = None)
                .or_insert_with(|| Some(source.canonical.clone()));
        }
        for member in &ty.members {
            if let Member::Type(child) = member {
                source_names(child, names);
            }
        }
    }
    let mut names = HashMap::new();
    for ty in &parsed.program.types {
        source_names(ty, &mut names);
    }
    assert_eq!(
        names.get("CharsetCodersProbe$Holder"),
        Some(&Some("CharsetCodersProbe.Holder".into())),
        "actual nested SOURCE TYPE graph has its complete original namespace"
    );
    let raw = parsed
        .program
        .types
        .iter()
        .flat_map(|ty| &ty.members)
        .find(|member| matches!(member,Member::Method(method)if method.name=="verify"))
        .unwrap();
    let mut current = raw.clone();
    let unit = census.unit(0).unwrap();
    let mut incomplete = names.clone();
    incomplete.remove("CharsetCodersProbe$Holder");
    assert!(
        unit.bind_platform_callable_body_types(
            &mut raw.clone(),
            raw,
            &incomplete,
            "java.nio.charset.CoderMalfunctionError"
        )
        .is_none(),
        "a missing unrelated SOURCE TYPE owner cannot borrow a complete current-image proof"
    );
    assert!(
        unit.bind_platform_callable_body_types(
            &mut current,
            raw,
            &names,
            "java.nio.charset.CoderMalfunctionError"
        )
        .is_some(),
        "unchanged actual native API caller needs its full callable/catch TYPE lease: {:#?}",
        crate::original_java_authority::take_callable_type_diagnostics()
    );
    assert!(unit.restore_platform_callable_body_types(
        &mut current,
        raw,
        &names,
        "java.nio.charset.CoderMalfunctionError",
        true
    ));
    assert_eq!(
        current, *raw,
        "mask restoration preserves all values and original TYPE spellings"
    );
    let _ = std::fs::remove_dir_all(root);
}
