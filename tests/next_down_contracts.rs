#[path = "common/mod.rs"]
mod common;

#[test]
fn native_next_down_preserves_overload_precision_and_bounded_draws() {
    let source = include_str!("corpus/commons-sweep/NextDownProbe.java");
    common::verify_java_sources_zero_contract(
        "NextDownProbe",
        &[("tests/corpus/commons-sweep/NextDownProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_next_down",
        &[new_java2rust::BatchSource::new(
            "NextDownProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::NextDownProbe::run().unwrap(), 0); }",
    );
}

#[test]
fn source_next_down_keeps_its_own_declaration() {
    let source = include_str!("corpus/commons-sweep/NextDownShadowProbe.java");
    let peer = include_str!("corpus/commons-sweep/NextDownPeerProbe.java");
    common::verify_java_sources_zero_contract(
        "NextDownShadowProbe",
        &[
            (
                "tests/corpus/commons-sweep/NextDownShadowProbe.java",
                source,
            ),
            ("tests/corpus/commons-sweep/NextDownPeerProbe.java", peer),
        ],
    );
    common::cargo_run_translated_batch_sources(
        "source_next_down_shadow",
        &[
            new_java2rust::BatchSource::new("NextDownShadowProbe.java", source),
            new_java2rust::BatchSource::new("NextDownPeerProbe.java", peer),
        ],
        "fn main() { assert_eq!(translated::NextDownShadowProbe::run(), 0); assert_eq!(translated::NextDownPeerProbe::run(), 0); }",
    );
}
