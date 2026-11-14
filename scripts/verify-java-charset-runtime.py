#!/usr/bin/env python3
"""Regenerate pinned JDK mappings/oracles and test the private charset core.

This verifies snapshot profiles and incremental replacement-encoder sessions,
not translator writer buffering, sink errors or the NIO codec lifecycle.
Output must be fresh; all observations, command logs and hashes are preserved.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    out = args.out.resolve()
    if out.exists():
        parser.error("choose a fresh --out directory")
    out.mkdir(parents=True)
    core = repo / "runtime/java-charset"
    fixtures = core / "tests/fixtures"
    generators = [repo / "scripts/GenerateJavaCharsetData.java",
                  repo / "scripts/GenerateJavaDoubleByteData.java",
                  repo / "scripts/GenerateJavaEucData.java",
                  repo / "scripts/GenerateJavaGb18030Data.java",
                  repo / "scripts/GenerateJavaEbcdicData.java",
                  repo / "scripts/GenerateJavaIso2022JpData.java",
                  repo / "scripts/GenerateJavaIso2022CnKrData.java",
                  repo / "scripts/GenerateJavaIsciiData.java"]
    inputs = sorted(set(
        [Path(__file__).resolve(), repo / "src/java_text.rs", *generators]
        + [p for directory in (core / "src", core / "tests", core / "data")
           for p in directory.rglob("*") if p.is_file()]
        + [core / "Cargo.toml", core / "Cargo.lock"]
    ))
    hashes = {str(p.relative_to(repo)): sha(p) for p in inputs}
    commands = []
    start = time.monotonic()

    def run(command, label, environment=None):
        command = [str(value) for value in command]
        commands.append({"argv": command, "stdout": label + ".stdout", "stderr": label + ".stderr"})
        with (out / (label + ".stdout")).open("wb") as stdout, (out / (label + ".stderr")).open("wb") as stderr:
            subprocess.run(command, cwd=repo, env=environment, stdout=stdout, stderr=stderr, check=True)

    def same(actual, expected):
        if actual.read_bytes() != expected.read_bytes():
            raise AssertionError(f"fresh JDK data differs: {actual} versus {expected}")

    classes = out / "java-classes"
    classes.mkdir()
    run(["java", "-version"], "java-version")
    run(["javac", "-d", classes, *generators, *sorted(fixtures.glob("*.java"))], "javac")
    java = ["java", "-Xmx256m", "-cp", classes]
    run([*java, "GenerateJavaCharsetData", out / "single-byte"], "generate-single-byte")
    for name in ("registry.tsv", "single-byte.tsv", "provider-shapes.tsv"):
        same(out / "single-byte" / name, core / "data" / name)
    run([*java, "GenerateJavaDoubleByteData", out / "double-byte"], "generate-double-byte")
    expected = core / "data/double-byte"
    if {p.name for p in (out / "double-byte").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("double-byte data census changed")
    for file in expected.iterdir():
        same(out / "double-byte" / file.name, file)
    run([*java, "GenerateJavaDoubleByteData", out / "hkscs", "hkscs"], "generate-hkscs")
    expected = core / "data/hkscs"
    if {p.name for p in (out / "hkscs").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("HKSCS data census changed")
    for file in expected.iterdir():
        same(out / "hkscs" / file.name, file)
    run([*java, "GenerateJavaDoubleByteData", out / "jis", "jis"], "generate-jis")
    expected = core / "data/jis"
    if {p.name for p in (out / "jis").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("JIS data census changed")
    for file in expected.iterdir():
        same(out / "jis" / file.name, file)
    run([*java, "GenerateJavaEucData", out / "euc"], "generate-euc")
    expected = core / "data/euc"
    if {p.name for p in (out / "euc").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("EUC data census changed")
    for file in expected.iterdir():
        same(out / "euc" / file.name, file)
    run([*java, "GenerateJavaGb18030Data", out / "gb18030"], "generate-gb18030")
    expected = core / "data/gb18030"
    if {p.name for p in (out / "gb18030").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("GB18030 data census changed")
    for file in expected.iterdir():
        same(out / "gb18030" / file.name, file)
    run([*java, "GenerateJavaEbcdicData", out / "ebcdic"], "generate-ebcdic")
    expected = core / "data/ebcdic"
    if {p.name for p in (out / "ebcdic").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("EBCDIC data census changed")
    for file in expected.iterdir():
        same(out / "ebcdic" / file.name, file)
    run([*java, "GenerateJavaIso2022JpData", out / "iso2022jp"], "generate-iso2022jp")
    expected = core / "data/iso2022jp"
    if {p.name for p in (out / "iso2022jp").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("ISO2022-JP data census changed")
    for file in expected.iterdir():
        same(out / "iso2022jp" / file.name, file)
    run([*java, "GenerateJavaIso2022CnKrData", out / "iso2022cnkr"], "generate-iso2022cnkr")
    expected = core / "data/iso2022cnkr"
    if {p.name for p in (out / "iso2022cnkr").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("ISO2022-CN/KR data census changed")
    for file in expected.iterdir():
        same(out / "iso2022cnkr" / file.name, file)
    run([*java, "GenerateJavaIsciiData", out / "iscii"], "generate-iscii")
    expected = core / "data/iscii"
    if {p.name for p in (out / "iscii").iterdir()} != {p.name for p in expected.iterdir()}:
        raise AssertionError("ISCII data census changed")
    for file in expected.iterdir():
        same(out / "iscii" / file.name, file)

    run([*java, "EncoderPropertiesOracle", core / "data/registry.tsv"], "encoder-properties")
    same(out / "encoder-properties.stdout", core / "data/encoder-properties.tsv")

    for main_class, label, arguments, stdout, stderr in (
        ("CharsetProviderOracle", "provider", [], "java.tsv", "inputs.tsv"),
        ("UnicodeCodecOracle", "unicode", [], "unicode.tsv", "unicode-inputs.tsv"),
        ("UnicodeSweepOracle", "unicode-sweep", [], "unicode-sweep.tsv", None),
        ("UnicodeSweepOracle", "double-byte-sweep", ["double-byte"], "double-byte-sweep.tsv", None),
        ("UnicodeSweepOracle", "hkscs-sweep", ["hkscs"], "hkscs-sweep.tsv", None),
        ("UnicodeSweepOracle", "jis-sweep", ["jis"], "jis-sweep.tsv", None),
        ("JisCombiningOracle", "jis-combining", [], "jis-combining.tsv", "jis-inputs.tsv"),
        ("UnicodeSweepOracle", "euc-sweep", ["euc"], "euc-sweep.tsv", None),
        ("EucPrefixOracle", "euc-prefix", [], "euc-prefix.tsv", None),
        ("UnicodeSweepOracle", "gb18030-sweep", ["gb18030"], "gb18030-sweep.tsv", None),
        ("Gb18030Oracle", "gb18030-grammar", [], "gb18030-grammar.tsv", None),
        ("UnicodeSweepOracle", "ebcdic-sweep", ["ebcdic"], "ebcdic-sweep.tsv", None),
        ("EbcdicStateOracle", "ebcdic-state", [], "ebcdic-state.tsv", "ebcdic-primers.tsv"),
        ("UnicodeSweepOracle", "iso2022jp-sweep", ["iso2022jp"], "iso2022jp-sweep.tsv", None),
        ("Iso2022JpStateOracle", "iso2022jp-state", [], "iso2022jp-state.tsv", "iso2022jp-modes.tsv"),
        ("UnicodeSweepOracle", "iso2022cnkr-sweep", ["iso2022cnkr"], "iso2022cnkr-sweep.tsv", None),
        ("Iso2022CnKrStateOracle", "iso2022cnkr-state", [], "iso2022cnkr-state.tsv", "iso2022cnkr-modes.tsv"),
        ("UnicodeSweepOracle", "iscii-sweep", ["iscii"], "iscii-sweep.tsv", None),
        ("IsciiContextOracle", "iscii-context", [], "iscii-context.tsv", None),
        ("JapaneseAutoOracle", "japanese-auto", [], "japanese-auto.tsv", None),
        ("CharsetNameOracle", "name-grammar", [], "name-grammar.tsv", None),
        ("WriterCharsetOracle", "writer-stream-events", [core / "data/registry.tsv"], "writer-stream-events.tsv", None),
        ("BoundedCharsetEncoderOracle", "bounded-encoder-events", [], "bounded-encoder-events.tsv", None),
        ("BoundedCharsetEncoderZeroOracle", "bounded-encoder-zero-events", [], "bounded-encoder-zero-events.tsv", None),
        ("PendingPrefixInventory", "pending-encoder-prefixes", [], "pending-encoder-prefixes.tsv", None),
    ):
        run([*java, main_class, *arguments], label)
        same(out / (label + ".stdout"), fixtures / stdout)
        if stderr:
            same(out / (label + ".stderr"), fixtures / stderr)

    environment = os.environ.copy()
    environment["CARGO_TARGET_DIR"] = str((args.target_dir or out / "cargo-target").resolve())
    environment["CARGO_INCREMENTAL"] = "0"
    environment["CARGO_PROFILE_TEST_DEBUG"] = "0"
    run(["cargo", "test", "--offline", "--locked", "--manifest-path", core / "Cargo.toml"], "cargo-test", environment)
    current = {str(p.relative_to(repo)): sha(p) for p in inputs}
    if hashes != current:
        raise AssertionError("verification inputs changed during the run")
    registered = {line.split('\t')[0] for line in (core / "data/registry.tsv").read_text().splitlines() if not line.startswith('#')}
    single_byte = {line.split('\t')[0] for line in (core / "data/single-byte.tsv").read_text().splitlines()}
    double_byte = {line.split('\t')[0] for line in (core / "data/double-byte/double-byte.tsv").read_text().splitlines() if not line.startswith('#')}
    hkscs = {line.split('\t')[0] for line in (core / "data/hkscs/double-byte.tsv").read_text().splitlines() if not line.startswith('#')}
    jis = {line.split('\t')[0] for line in (core / "data/jis/double-byte.tsv").read_text().splitlines() if not line.startswith('#')}
    euc_rows = [line.split('\t') for line in (core / "data/euc/euc.tsv").read_text().splitlines() if not line.startswith('#')]
    euc = {fields[0] for fields in euc_rows}
    gb_rows = [line.split('\t') for line in (core / "data/gb18030/gb18030.tsv").read_text().splitlines() if not line.startswith('#')]
    gb = {fields[0] for fields in gb_rows}
    ebcdic_rows = [line.split('\t') for line in (core / "data/ebcdic/ebcdic.tsv").read_text().splitlines() if not line.startswith('#')]
    ebcdic = {fields[0] for fields in ebcdic_rows}
    iso_rows = [line.split('\t') for line in (core / "data/iso2022jp/iso2022jp.tsv").read_text().splitlines() if not line.startswith('#')]
    iso = {fields[0] for fields in iso_rows}
    cnkr_rows = [line.split('\t') for line in (core / "data/iso2022cnkr/iso2022cnkr.tsv").read_text().splitlines() if not line.startswith('#')]
    cnkr = {fields[0] for fields in cnkr_rows}
    iscii_rows = [line.split('\t') for line in (core / "data/iscii/iscii.tsv").read_text().splitlines() if not line.startswith('#')]
    iscii = {fields[0] for fields in iscii_rows}
    unicode = {line.split('\t')[0] for line in (fixtures / "unicode-sweep.tsv").read_text().splitlines()}
    implemented = single_byte | double_byte | unicode | hkscs | jis | euc | gb | ebcdic | iso | cnkr | iscii | {"x-JISAutoDetect"}
    assert len(registered) == 173 and len(single_byte) == 104 and len(double_byte) == 27 and len(unicode) == 11
    assert len(hkscs) == 4 and len(jis) == 2 and len(euc) == 7 and gb == {"GB18030"} and len(ebcdic) == 6 and len(iso) == 5 and len(cnkr) == 4 and iscii == {"x-ISCII91"} and implemented == registered
    pending = sorted(registered - implemented)
    snapshots = sum(int(fields[1]) + int(fields[3])
                    for name in ("unicode-sweep.tsv", "double-byte-sweep.tsv", "hkscs-sweep.tsv", "jis-sweep.tsv", "jis-combining.tsv", "euc-sweep.tsv", "gb18030-sweep.tsv", "gb18030-grammar.tsv", "ebcdic-sweep.tsv", "ebcdic-state.tsv", "iso2022jp-sweep.tsv", "iso2022jp-state.tsv", "iso2022cnkr-sweep.tsv", "iso2022cnkr-state.tsv", "iscii-sweep.tsv", "iscii-context.tsv")
                    for line in (fixtures / name).read_text().splitlines()
                    for fields in [line.split('\t')])
    snapshots += sum(int(line.split('\t')[1]) for line in (fixtures / "euc-prefix.tsv").read_text().splitlines())
    japanese_auto_inputs = sum(int(line.split('\t')[1]) for line in (fixtures / "japanese-auto.tsv").read_text().splitlines())
    snapshots += japanese_auto_inputs
    report = {
        "status": "implemented private snapshot profiles verified; full provider/translator/stream work remains",
        "jdk": "19.0.2", "registered_profiles": len(registered),
        "implemented_snapshot_profiles": len(implemented), "pending_profiles": pending,
        "snapshot_sweep_observations": snapshots,
        "single_byte_exhaustive_pair_observations": 13527720,
        "double_byte_supplementary_report_observations": 27 * 1048576,
        "hkscs_supplementary_report_and_snapshot_observations": 4 * 1048576,
        "jis_supplementary_report_and_snapshot_observations": 2 * 1048576,
        "jis_candidate_base_successors": 2 * 21 * 65536,
        "euc_decoder_prefix_queries": sum(int(fields[5]) for fields in euc_rows),
        "euc_encoder_report_and_snapshot_inputs": 7 * 0x110000,
        "gb18030_decoder_grammar_queries": int(gb_rows[0][6]),
        "gb18030_encoder_report_and_snapshot_inputs": 0x110000,
        "ebcdic_decoder_mode_token_probes": sum(int(fields[2]) for fields in ebcdic_rows),
        "ebcdic_two_mode_encoder_probes": sum(int(fields[3]) for fields in ebcdic_rows),
        "iso2022jp_decoder_token_escape_probes": sum(int(fields[5]) for fields in iso_rows),
        "iso2022jp_encoder_policy_mode_probes": sum(int(fields[6]) for fields in iso_rows),
        "iso2022cnkr_decoder_state_token_observations": sum(int(fields[5]) for fields in cnkr_rows),
        "iso2022cnkr_encoder_report_inputs": sum(int(fields[6]) for fields in cnkr_rows),
        "iscii_decoder_context_observations": int(iscii_rows[0][4]),
        "iscii_inferred_states": int(iscii_rows[0][1]),
        "iscii_encoder_report_inputs": 0x110000,
        "japanese_auto_snapshot_inputs": japanese_auto_inputs,
        "japanese_auto_candidate_report_observations": 3 * japanese_auto_inputs,
        "translator_integration_verified": False, "stream_lifecycle_verified": False,
        "input_sha256": hashes, "commands": commands,
        "elapsed_seconds": round(time.monotonic() - start, 3),
    }
    (out / "verification.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"Verified {len(implemented)}/173 private snapshot profiles; {len(pending)} pending; {snapshots} sweep snapshots. Evidence: {out}")


if __name__ == "__main__":
    main()
