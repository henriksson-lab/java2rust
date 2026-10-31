#[path = "common/mod.rs"]
mod common;

#[test]
fn appendable_source_overrides_keep_original_and_alternate_references_and_checked_order() {
    let source = include_str!("corpus/commons-sweep/AppendableContractsProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.AppendableContractsProbe",
        &[(
            "tests/corpus/commons-sweep/AppendableContractsProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_appendable_source",
        &[new_java2rust::BatchSource::new(
            "sweep/appendable/AppendableContractsProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::AppendableContractsProbe::run().unwrap(), 0); }",
    );
}

#[test]
fn inherited_appendable_overrides_and_generic_owners_retain_erased_tokens() {
    let source = include_str!("corpus/commons-sweep/AppendableInheritanceProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.AppendableInheritanceProbe",
        &[(
            "tests/corpus/commons-sweep/AppendableInheritanceProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_appendable_inheritance",
        &[new_java2rust::BatchSource::new(
            "sweep/appendable/AppendableInheritanceProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::AppendableInheritanceProbe::run().unwrap(), 0); }",
    );
}

#[test]
fn synchronized_appendable_storage_keeps_source_identity_and_escaping_aliases() {
    let source = include_str!("corpus/commons-sweep/SynchronizedAppendableProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.SynchronizedAppendableProbe",
        &[(
            "tests/corpus/commons-sweep/SynchronizedAppendableProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_appendable_synchronized",
        &[new_java2rust::BatchSource::new(
            "sweep/appendable/SynchronizedAppendableProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::SynchronizedAppendableProbe::run().unwrap(), 0); }",
    );
}
