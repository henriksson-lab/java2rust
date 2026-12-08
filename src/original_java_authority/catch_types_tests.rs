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
