use super::*;
use crate::java_ir::Member;
const SOURCE: &str = r#"public class CallableTypeProbe {
 CallableTypeProbe(java.lang.String token,int... rest){}
 java.lang.String actual(java.lang.String token){return token;}
 java.lang.String getString(){return "value";}
 String shadow(String token){return token;}
 <T>T generic(T token){return token;}
 static class String {}
 static class Nested { java.lang.String actual(java.lang.String token){return token;}
 java.lang.String getString(){return "value";} }
}"#;
fn request() -> (PathBuf, PathBuf, PathBuf, OwnedOriginalAnalysisRequest) {
    let work = std::env::temp_dir().join(format!(
        "owned-callable-types-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("CallableTypeProbe.java");
    let other = work.join("OtherTypeProbe.java");
    std::fs::write(&source, SOURCE).unwrap();
    std::fs::write(&other,"public class OtherTypeProbe {java.lang.String other(java.lang.String token){return token;}}").unwrap();
    let request = OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![source.clone(), other.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("owned"),
    };
    (work, source, other, request)
}
fn declaration(parsed: &crate::parser::ParsedProgram, name: &str) -> OriginalDeclarationId {
    let member = parsed.program.types[0]
        .members
        .iter()
        .find(|member| matches!(member,Member::Method(method)if method.name==name))
        .unwrap();
    let Member::Method(method) = member else {
        unreachable!()
    };
    parsed
        .original_syntax
        .named_declaration_at(method.span, "method_declaration")
        .unwrap()
        .clone()
}
#[test]
fn owned_cached_callable_types_preserve_string_shadow_binder_varargs_and_cross_unit_identity() {
    let (work, source, other, request) = request();
    let env = VerifiedOriginalEnvironment::analyze_jvm(&request).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let actual = declaration(&parsed, "actual");
    let get_string = declaration(&parsed, "getString");
    let shadow = declaration(&parsed, "shadow");
    let generic = declaration(&parsed, "generic");
    let ctor = parsed.program.types[0]
        .members
        .iter()
        .find_map(|m| {
            if let Member::Constructor(c) = m {
                parsed
                    .original_syntax
                    .named_declaration_at(c.span, "constructor_declaration")
            } else {
                None
            }
        })
        .unwrap();
    let other_parsed = crate::parser::parse_java_source(&std::fs::read_to_string(&other).unwrap());
    let other_id = declaration(&other_parsed, "other");
    env.with_planning_queries(|q| {
        let selected_return = q
            .declared_method_return(&source, &get_string)?
            .expect("genuine getString return TYPE");
        assert!(selected_return.selected().is_jdk_string());
        assert_eq!(
            selected_return.original().declaration().original_name(),
            "getString"
        );
        let first = q.raw_unit(&source)?;
        let second = q.raw_unit(&source)?;
        assert!(Arc::ptr_eq(&first, &second));
        assert!(
            q.declared_callable_parameter(&source, &actual, 0)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        assert!(
            q.declared_method_return(&source, &actual)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        assert!(
            !q.declared_callable_parameter(&source, &shadow, 0)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        assert!(
            !q.declared_method_return(&source, &shadow)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        assert!(matches!(
            q.declared_callable_parameter(&source, &generic, 0)?
                .unwrap()
                .selected(),
            OriginalJavaTypeSelection::TypeVariable { .. }
        ));
        assert!(
            q.declared_callable_parameter(&source, ctor, 0)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        assert!(matches!(
            q.declared_callable_parameter(&source, ctor, 1)?
                .unwrap()
                .selected(),
            OriginalJavaTypeSelection::Array(_)
        ));
        assert!(q.declared_method_return(&source, ctor)?.is_none());
        assert!(
            q.declared_callable_parameter(&source, &actual, 1)?
                .is_none()
        );
        assert!(q.declared_method_return(&source, &other_id)?.is_none());
        assert!(
            q.declared_method_return_for_declaration(&other_id)?
                .unwrap()
                .selected()
                .is_jdk_string()
        );
        let mut foreign = actual.clone();
        foreign.raw_name = "different".into();
        assert!(q.declared_method_return(&source, &foreign)?.is_none());
        Ok(())
    })
    .unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
#[test]
fn duplicate_missing_and_stale_callable_type_facts_never_choose_first_match() {
    let (work, source, _, request) = request();
    let env = VerifiedOriginalEnvironment::analyze(&request).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let actual = declaration(&parsed, "actual");
    let mut duplicate = env.clone();
    let row = duplicate
        .type_bindings
        .iter()
        .find(|row| row.source == source && row.role == "RETURN:actual")
        .unwrap()
        .clone();
    duplicate.type_bindings.push(row);
    duplicate
        .with_planning_queries(|q| {
            assert!(q.declared_method_return(&source, &actual)?.is_none());
            Ok(())
        })
        .unwrap();
    let mut missing = env.clone();
    missing
        .type_bindings
        .retain(|row| !(row.source == source && row.role == "RETURN:actual"));
    missing
        .with_planning_queries(|q| {
            assert!(q.declared_method_return_for_declaration(&actual)?.is_none());
            Ok(())
        })
        .unwrap();
    let mut duplicate_formal = env.clone();
    let row = duplicate_formal
        .formal_bindings
        .iter()
        .find(|row| {
            row.source == source
                && utf16_to_original_utf8(SOURCE, row.callable.0) == Some(actual.start)
        })
        .unwrap()
        .clone();
    duplicate_formal.formal_bindings.push(row);
    duplicate_formal
        .with_planning_queries(|q| {
            assert!(
                q.declared_callable_parameter(&source, &actual, 0)?
                    .is_none()
            );
            Ok(())
        })
        .unwrap();
    // The production cross-unit resolver refuses duplicate exact IDs even
    // when both entries derive from the same genuine raw snapshot.
    let records = env
        .declared_callable_types_snapshot(&source, &parsed)
        .unwrap();
    assert!(select_method_return(records.iter().chain(records.iter()), &actual).is_err());
    std::fs::write(&source, format!("{SOURCE}\n")).unwrap();
    assert!(
        env.declared_method_return_selection(&source, &actual)
            .is_err()
    );
    std::fs::remove_dir_all(work).unwrap();
}

#[test]
fn return_type_self_context_normalization_keeps_all_other_identity_axes_exact() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    let declaration = declaration(&parsed, "getString");
    let origin = parsed
        .original_syntax
        .return_at(crate::diagnostics::Span::new(
            declaration.start,
            declaration.end,
        ))
        .unwrap();
    assert_eq!(
        origin.declaration.enclosing_callable,
        Some((declaration.start, declaration.end))
    );
    assert!(return_origin_matches(origin, &declaration));
    for enclosing in [
        None,
        Some((declaration.start + 1, declaration.end)),
        Some((declaration.start, declaration.end - 1)),
    ] {
        let mut changed = origin.clone();
        changed.declaration.enclosing_callable = enclosing;
        assert!(!return_origin_matches(&changed, &declaration));
    }
    for axis in 0..5 {
        let mut changed = origin.clone();
        match axis {
            0 => changed.declaration.raw_name = "other".into(),
            1 => changed.declaration.kind = "constructor_declaration".into(),
            2 => changed.declaration.lexical_owners.push("foreign".into()),
            3 => {
                changed.declaration.unit =
                    Arc::from(SOURCE.replace("CallableTypeProbe", "ForeignProbe"))
            }
            _ => changed.role = "RETURN:other".into(),
        }
        assert!(
            !return_origin_matches(&changed, &declaration),
            "axis {axis}"
        );
    }
}
