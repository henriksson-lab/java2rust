//! Reconstruct only outputs of the actual raw merge, including its root rename.
use super::*;

const A: &str = include_str!(
    "../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/a/Outer.java"
);
const B: &str = include_str!(
    "../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/b/Outer.java"
);
const HOST: &str = include_str!(
    "../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/client/Host.java"
);

fn merged(sources: &[&str], mode: PreparedNamespaceMerge) -> Program {
    let mut units = sources
        .iter()
        .map(|source| {
            let parsed = crate::parser::parse_java_source(source);
            assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            parsed.program
        })
        .collect::<Vec<_>>();
    let mut result = match mode {
        PreparedNamespaceMerge::Empty => Program::default(),
        PreparedNamespaceMerge::PrimaryInput => units.remove(0),
    };
    for unit in units {
        crate::merge_program_context(&mut result, unit);
    }
    result
}
fn declined(program: &Program, mode: PreparedNamespaceMerge, label: &str) {
    assert!(
        exact_raw_unit_images(program, mode).is_none(),
        "{mode:?}: {label}"
    );
}

#[test]
fn raw_images_replay_actual_colliding_root_merge_in_both_namespace_modes() {
    for mode in [
        PreparedNamespaceMerge::Empty,
        PreparedNamespaceMerge::PrimaryInput,
    ] {
        let program = merged(&[A, B, HOST], mode);
        assert_eq!(program.types[0].name, "Outer");
        assert_eq!(
            program.types[1].name, "b.Outer",
            "actual merge collision spelling"
        );
        let images = exact_raw_unit_images(&program, mode).expect("genuine complete raw merge");
        assert_eq!(images.len(), 3);
        assert_eq!(images[0].0.as_ref(), A);
        assert_eq!(images[1].0.as_ref(), B);
        assert_eq!(images[2].0.as_ref(), HOST);
        assert_eq!(
            images[1].1.types[0].name, "Outer",
            "original parser image retained"
        );
    }
}

#[test]
fn raw_images_reject_arbitrary_names_bodies_headers_and_incomplete_retained_units() {
    let a = format!("{A}\nclass Extra {{ int value; }}\n");
    for mode in [
        PreparedNamespaceMerge::Empty,
        PreparedNamespaceMerge::PrimaryInput,
    ] {
        let original = merged(&[&a, B, HOST], mode);
        assert!(exact_raw_unit_images(&original, mode).is_some());
        let mut changed = original.clone();
        changed.types[0].name = "invented.Outer".into();
        declined(&changed, mode, "arbitrary first root rename");
        let mut changed = original.clone();
        changed
            .types
            .iter_mut()
            .find(|ty| ty.name == "b.Outer")
            .unwrap()
            .name = "Outer".into();
        declined(&changed, mode, "undo the exact collision rename");
        let mut changed = original.clone();
        changed.types[0].extends = Some("invented.Parent".into());
        declined(&changed, mode, "changed header");
        let mut changed = original.clone();
        let host = changed
            .types
            .iter_mut()
            .find(|ty| ty.name == "Host")
            .unwrap();
        let method = host
            .members
            .iter_mut()
            .find_map(|m| match m {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        method.body.as_mut().unwrap().statements.clear();
        declined(&changed, mode, "changed method body");
        let mut changed = original.clone();
        let nested = changed.types[0]
            .members
            .iter_mut()
            .find_map(|m| match m {
                Member::Type(ty) => Some(ty),
                _ => None,
            })
            .unwrap();
        nested.name.push_str("Changed");
        declined(&changed, mode, "nested name is not a merge-only root name");
        let mut changed = original.clone();
        changed.types.retain(|ty| ty.name != "Extra");
        declined(&changed, mode, "missing root from a retained source image");
        let mut changed = original.clone();
        changed.types.push(changed.types[0].clone());
        declined(&changed, mode, "duplicate original root");
        let mut changed = original.clone();
        changed.types.swap(0, 1);
        declined(&changed, mode, "within-unit root order changed");
        let mut changed = original.clone();
        changed.package = Some("invented".into());
        declined(&changed, mode, "changed package frame");
    }
}
