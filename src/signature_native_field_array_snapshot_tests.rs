use super::*;

#[test]
fn primitive_array_field_snapshot_ownership_covers_all_eight_header_payloads() {
    for (primitive, first, second) in [
        ("boolean", "false", "true"),
        ("byte", "(byte) 1", "(byte) 2"),
        ("short", "(short) 1", "(short) 2"),
        ("char", "'a'", "'b'"),
        ("int", "1", "2"),
        ("long", "1L", "2L"),
        ("float", "1.0f", "2.0f"),
        ("double", "1.0", "2.0"),
    ] {
        let source = format!(
            "class Owner {{ {primitive}[] values = new {primitive}[] {{{first}}};
                static int read(Owner holder) {{
                    {primitive}[] snapshot = holder.values;
                    holder.values = new {primitive}[] {{{second}}};
                    snapshot[0] = {second};
                    return 0;
                }} }}"
        );
        let parsed = crate::parser::parse_java_source(&source);
        assert!(
            !parsed.diagnostics.has_errors(),
            "{primitive}: {:?}",
            parsed.diagnostics
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let plan = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let read = plan
            .methods
            .iter()
            .find(|(key, _)| key.rust_name == "read")
            .unwrap()
            .1;
        let snapshot = read
            .locals
            .iter()
            .find(|local| local.name() == "snapshot")
            .unwrap()
            .shape();
        assert!(
            snapshot.native_allocation.shared(),
            "{primitive}: {snapshot:?}"
        );
        assert_eq!(
            snapshot.ownership,
            OwnershipShape::Owned,
            "{primitive}: {snapshot:?}"
        );
        assert_eq!(
            snapshot.view,
            ViewShape::Native,
            "{primitive}: {snapshot:?}"
        );
    }
}

#[test]
fn primitive_array_field_alias_locals_retain_owners_after_reference_replacement() {
    let parsed = crate::parser::parse_java_source(
        r#"class ArraySnapshotOwner {
            byte[] values = new byte[] {1};
            static byte[] global = new byte[] {2};
            int bare() {
                byte[] saved = values;
                values = new byte[] {9};
                saved[0] = 7;
                return saved[0];
            }
            int explicit() {
                byte[] saved = this.values;
                this.values = new byte[] {9};
                saved[0] = 7;
                return saved[0];
            }
            static int receiver(ArraySnapshotOwner holder) {
                byte[] saved = holder.values;
                holder.values = new byte[] {9};
                saved[0] = 7;
                return saved[0];
            }
            static int staticRead() {
                byte[] saved = global;
                global = new byte[] {9};
                saved[0] = 7;
                return saved[0];
            }
            int independent() {
                byte[] saved = new byte[] {3};
                saved[0] = 4;
                return saved[0];
            }
        }"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program,
        &resolved.facts,
        &FactSet::default(),
    );
    let representations =
        crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let plan = solve_signatures_with_facts(
        &resolved.program,
        &representations,
        &semantic.usage,
        &semantic.facts,
    );
    for method in ["bare", "explicit", "receiver", "static_read"] {
        let slots = plan
            .methods
            .iter()
            .find(|(key, _)| key.rust_name == method)
            .unwrap()
            .1;
        let saved = slots
            .locals
            .iter()
            .find(|local| local.name() == "saved")
            .unwrap()
            .shape();
        assert!(saved.native_allocation.shared(), "{method}: {saved:?}");
        assert_eq!(
            saved.ownership,
            OwnershipShape::Owned,
            "{method}: {saved:?}"
        );
        assert_eq!(saved.view, ViewShape::Native, "{method}: {saved:?}");
    }
    let independent = plan
        .methods
        .iter()
        .find(|(key, _)| key.rust_name == "independent")
        .unwrap()
        .1;
    let saved = independent
        .locals
        .iter()
        .find(|local| local.name() == "saved")
        .unwrap()
        .shape();
    assert!(
        !saved.native_allocation.shared(),
        "an unrelated local must not acquire a field header: {saved:?}"
    );
}
