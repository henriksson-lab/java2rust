use super::*;
use crate::original_java_authority::current_capture_declaration_projection;

fn assert_object_plan<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
    prepared: &PreparedOriginalTypeReplay,
) {
    let plan = plan_for_with_prepared_original_types_and_external_interfaces(
        owner, program, Some(prepared), |_| None,
    ).unwrap_or_else(|error| panic!("{}: {error:?}", owner.name));
    assert!(std::ptr::eq(plan.owner, owner));
    assert!(matches!(plan.dependencies.as_slice(),
        [InitializationDependency::ExternalSuperclass(name)] if name == "java.lang.Object"));
}

#[test]
fn scalar_fixture_capture_projection_preserves_named_and_local_initialization_headers() {
    let (program, _, _, _, prepared, _) =
        crate::lower::publication_test_planning_context_with_signatures(
            vec![("BufferScalarProbe.java", include_str!("../tests/fixtures/native_buffer_scalar/BufferScalarProbe.java"))],
            "BufferScalarProbe", "run",
        );
    assert!(prepared.matches_current_declaration_census(program));
    let projection = current_capture_declaration_projection(program).unwrap();
    let mut local_copies = 0;
    for root in &program.types {
        if root.source_names.is_none() {
            let lexical = projection.logical_owner(root).expect("only recorded actual roots");
            assert!(!std::ptr::eq(root, lexical));
            assert_eq!(root.original_declaration, lexical.original_declaration);
            assert_eq!(lexical.original_declaration.as_ref().unwrap().original_name(), "ByteBuffer");
            assert_object_plan(root, program, &prepared);
            local_copies += 1;
        }
    }
    assert_eq!(local_copies, 1);
    for site in projection.declarations() {
        assert_object_plan(site.owner(), program, &prepared);
    }
    // Header continuation cannot authorize constructor/method body replay of
    // the capture-expanded support program.
    assert!(prepared.constructor_body_scope(program).unwrap().is_none());
}

#[test]
fn fieldless_capture_headers_require_actual_sealed_roots_and_exact_current_image() {
    let source = "package p; interface Marker {} class CapturePlan { static int run() { class Empty implements Marker {} class Local { int seen; } return 0; } }";
    let (program, _, _, _, prepared, _) =
        crate::lower::publication_test_planning_context_with_signatures(
            vec![("p/CapturePlan.java", source)], "p.CapturePlan", "run",
        );
    let projection = current_capture_declaration_projection(program).unwrap();
    assert!(prepared.matches_current_declaration_census(program));
    assert_eq!(projection.declarations().len(), 4);
    let copies = program.types.iter().filter(|root| root.source_names.is_none()).collect::<Vec<_>>();
    assert_eq!(copies.len(), 2, "fieldless declarations participate without field observations");
    for copy in &copies {
        let lexical = projection.logical_owner(copy).unwrap();
        assert!(!std::ptr::eq(*copy, lexical));
        assert_object_plan(copy, program, &prepared);
        let detached = (**copy).clone();
        assert!(projection.logical_owner(&detached).is_none());
    }
    let index = program.types.iter().position(|root| std::ptr::eq(root, copies[0])).unwrap();
    let other = program.types.iter().position(|root| std::ptr::eq(root, copies[1])).unwrap();
    let reject = |changed: Program| {
        assert!(current_capture_declaration_projection(&changed).is_err());
        assert!(!prepared.matches_current_declaration_census(&changed));
        assert!(plan_for_with_prepared_original_types_and_external_interfaces(
            &changed.types[index], &changed, Some(&prepared), |_| None,
        ).is_err());
    };
    let mut duplicate = program.clone();
    duplicate.types.push(duplicate.types[index].clone());
    reject(duplicate);
    let mut edited = program.clone();
    edited.types[index].extends = Some("java.lang.RuntimeException".into());
    reject(edited);
    let mut transplanted = program.clone();
    transplanted.types[index].original_declaration = transplanted.types[other].original_declaration.clone();
    reject(transplanted);
    let mut unrecorded = program.clone();
    let extra = crate::parser::parse_java_source("class Unrecorded {}").program.types.remove(0);
    let mut extra = extra;
    extra.source_names = None;
    unrecorded.types.push(extra);
    reject(unrecorded);
}
