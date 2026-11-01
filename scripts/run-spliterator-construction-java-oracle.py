#!/usr/bin/env python3
"""Record JVM source-callback timing before implementing the native stream bridge.

This is an independent diagnostic oracle, not Commons or translator acceptance.
Metadata call traces describe the selected JVM implementation; they do not turn
every internal query count into a portable Java compatibility requirement.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    source = root / "tests/corpus/commons-sweep/SpliteratorConstructionOracle.java"
    output = args.out_dir.resolve()
    output.mkdir(parents=True, exist_ok=True)
    report_path = output / "audit.json"
    report_path.unlink(missing_ok=True)
    classes = output / "classes"
    classes.mkdir(exist_ok=True)
    source_before = digest(source)
    version = subprocess.run(
        ["java", "-version"], check=True, text=True, capture_output=True
    )
    compiler_version = subprocess.run(
        ["javac", "-version"], check=True, text=True, capture_output=True
    )
    subprocess.run(["javac", "-d", str(classes), str(source)], check=True)
    runs = []
    for index in (1, 2):
        result = subprocess.run(
            ["java", "-Xmx256m", "-cp", str(classes), "SpliteratorConstructionOracle"],
            check=True, capture_output=True,
        )
        path = output / f"run-{index}.out"
        path.write_bytes(result.stdout)
        (output / f"run-{index}.err").write_bytes(result.stderr)
        runs.append(path)
    if runs[0].read_bytes() != runs[1].read_bytes():
        raise RuntimeError("independent JVM runs produced different observations")
    rows = runs[0].read_text().splitlines()
    if len(rows) != 257 or rows[-1] != "checks\t600":
        raise RuntimeError("incomplete JVM observation/assertion census")
    observations = dict(row.split("\t", 1) for row in rows[:-1])
    expected_keys = {
        f"{kind}:{supplied}:{flags}:{failure}:{count}"
        for kind in range(4)
        for supplied in ("false", "true")
        for flags in (0, 64, 4, 68)
        for failure in range(4)
        for count in ("false", "true")
    }
    if observations.keys() != expected_keys:
        raise RuntimeError("missing or duplicate construction scenarios")
    if source_before != digest(source):
        raise RuntimeError("Java source changed during oracle run")
    report = {
        "status": "JVM_DIAGNOSTIC_ONLY_NOT_TRANSLATOR_ACCEPTANCE",
        "java_version": (version.stdout + version.stderr).strip(),
        "javac_version": (compiler_version.stdout + compiler_version.stderr).strip(),
        "runner_sha256": digest(Path(__file__)),
        "source": str(source.relative_to(root)),
        "source_sha256": source_before,
        "rows_per_run": 256,
        "java_assertions_per_run": 600,
        "runs_identical": True,
        "output_sha256": digest(runs[0]),
        "observations": observations,
        "scope": "Four facets; direct/supplier; sized/sorted; metadata failures; count/forEach. "
                 "Empty traversal. No Rust, RNG, parallel or general callback recovery acceptance.",
    }
    report_path.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({key: value for key, value in report.items() if key != "observations"}, indent=2))


if __name__ == "__main__":
    main()
