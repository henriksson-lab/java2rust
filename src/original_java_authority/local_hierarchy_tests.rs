use super::*;

#[test]
fn owned_local_headers_keep_fieldless_identity_parents_and_written_selections() {
    const SOURCE: &str = "interface Mark {} class Base {} class Host { void first() { class Empty {} class Selected extends Base implements Mark {} } void second() { class Empty {} } }";
    let root = std::env::temp_dir().join(format!(
        "java2rust-local-hierarchy-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("Host.java");
    std::fs::write(&path, SOURCE).unwrap();
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap(),
    );
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let units = [(path.clone(), OriginalTypeUnitRole::Primary, &parsed)];
    let context = environment.type_selection_context(&units).unwrap();
    let inputs = [OriginalTypeSelectionInput {
        path: Some(&path),
        role: OriginalTypeUnitRole::Primary,
        source: SOURCE,
        program: &parsed.program,
    }];
    let raw = context
        .validate_raw_units(&inputs)
        .unwrap()
        .hierarchy_owners();
    let prepared = raw
        .prepare_captured_units(&[parsed.program.clone()])
        .unwrap();
    let locals = lexical_locals(&parsed.program.types);
    assert_eq!(locals.len(), 3);
    let mut empty_ids = Vec::new();
    for (local, parent) in locals {
        let id = local.original_declaration.as_ref().unwrap();
        let header = prepared.local_original_header(id).unwrap();
        assert!(exact_type_image(header.original(), local));
        assert_eq!(
            header.parent(),
            parent.original_declaration.as_ref().unwrap()
        );
        assert!(header.original().source_names.is_none());
        assert!(
            header.original().members.is_empty(),
            "fieldless proof cannot depend on ConstantValue rows"
        );
        if local.name == "Empty" {
            assert!(header.original().extends.is_none());
            empty_ids.push(id.clone());
        } else {
            for (relation, ordinal, written, expected) in [
                (OriginalHierarchyRelation::Extends, 0, "Base", "Base"),
                (OriginalHierarchyRelation::Implements, 0, "Mark", "Mark"),
            ] {
                let selected = header
                    .selected_owner(
                        relation,
                        ordinal,
                        &crate::parser::parse_hierarchy_type(written),
                    )
                    .unwrap();
                assert!(
                    matches!(selected,OriginalHierarchySelectedOwner::Source {canonical,..} if canonical==expected)
                );
                assert!(
                    header
                        .selected_owner(
                            relation,
                            ordinal + 1,
                            &crate::parser::parse_hierarchy_type(written)
                        )
                        .is_none()
                );
                assert!(
                    header
                        .selected_owner(
                            relation,
                            ordinal,
                            &crate::parser::parse_hierarchy_type("Host")
                        )
                        .is_none()
                );
            }
        }
    }
    assert_ne!(
        empty_ids[0], empty_ids[1],
        "same spelling in distinct executable scopes stays distinct"
    );
    let mut forged = empty_ids[0].clone();
    forged.start = empty_ids[1].start;
    assert!(prepared.local_original_header(&forged).is_none());
    let host = parsed
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Host")
        .unwrap();
    assert!(
        prepared
            .local_original_header(host.original_declaration.as_ref().unwrap())
            .is_none()
    );
    let mut duplicate = raw.as_ref().clone();
    let local = duplicate.units[0].locals[0].clone();
    duplicate.units[0].locals.push(local);
    let duplicate = Arc::new(duplicate)
        .prepare_captured_units(&[parsed.program.clone()])
        .unwrap();
    assert!(duplicate.local_original_header(&empty_ids[0]).is_none());
    std::fs::remove_dir_all(root).unwrap();
}
