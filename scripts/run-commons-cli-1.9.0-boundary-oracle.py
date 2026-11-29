#!/usr/bin/env python3
"""Verify the CLI boundary oracle against untouched Commons CLI 1.9.0 Java.

This runner supplies original-Java evidence only. It does not translate Java,
run Rust, or establish full CLI API coverage or component acceptance.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import time
import traceback

from checkpoint_process import run_child
from checkpoint_support import lifecycle_ok
from runtime_fixture import RuntimeFixture, load_manifest, run_observed_launch

PIN = "698b238276c0e22e97e4aec703a0b00201d29666"
ROOT = Path(__file__).resolve().parents[1]
CALLER = ROOT / "tests/corpus/cli/CliPublicBoundaryOracle.java"
EXPECTED = ROOT / "tests/corpus/cli/boundary-expected.tsv"
FIXTURE = ROOT / "tests/corpus/cli/cli-boundary-fixture.json"


def record(path):
    path = Path(path)
    if not path.is_file() or path.is_symlink():
        raise ValueError(f"Expected a regular input file: {path}")
    raw = path.read_bytes()
    return {"sha256": hashlib.sha256(raw).hexdigest(),
            "mode": stat.S_IMODE(path.stat().st_mode), "bytes": len(raw)}


def inventory(root, exclude_git=False):
    result = {}
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        if exclude_git and relative.parts[0] == ".git":
            continue
        if path.is_symlink():
            raise ValueError(f"Unexpected symlink: {path}")
        if path.is_file():
            result[str(relative)] = record(path)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True, help="Pristine pinned CLI checkout")
    parser.add_argument("--jdk", type=Path, required=True, help="JDK 19 home")
    parser.add_argument("--out", type=Path, required=True, help="Fresh output directory outside the checkout")
    args = parser.parse_args()
    checkout, jdk, output = args.checkout.resolve(), args.jdk.resolve(), args.out.resolve()
    if output.exists() or output.is_relative_to(checkout):
        parser.error("--out must be fresh and outside the pinned checkout")
    env = dict(os.environ)
    for key in list(env):
        if key.startswith(("JAVA2RUST_", "NEW_JAVA2RUST_", "CARGO_PROFILE_", "RNG_FACTORY_DIAGNOSTIC_")) or key in {
            "JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "JDK_JAVAC_OPTIONS", "_JAVA_OPTIONS", "CLASSPATH", "JAVA_HOME"
        }:
            env.pop(key)
    env["PYTHONDONTWRITEBYTECODE"] = "1"

    def git(*arguments):
        return subprocess.check_output(["git", "--no-optional-locks", "-C", str(checkout), *arguments], env=env)

    if git("rev-parse", "HEAD").decode().strip() != PIN:
        parser.error(f"--checkout must be exactly {PIN}")
    if git("status", "--porcelain=v1", "--untracked-files=all"):
        parser.error("--checkout must have no tracked or untracked changes")
    entries = git("ls-tree", "-rz", "--full-tree", "HEAD").split(b"\0")
    tracked = {}
    for entry in filter(None, entries):
        header, raw_name = entry.split(b"\t", 1)
        mode, kind, oid = header.split()
        name = raw_name.decode("utf-8")
        if kind != b"blob" or mode not in {b"100644", b"100755"}:
            raise ValueError(f"Unexpected pinned Git entry: {name}")
        path = checkout / name
        tracked[name] = record(path)
        raw = path.read_bytes()
        actual_oid = hashlib.sha1(b"blob " + str(len(raw)).encode("ascii") + b"\0" + raw).hexdigest()
        if actual_oid != oid.decode("ascii") or bool(path.stat().st_mode & 0o111) != (mode == b"100755"):
            raise ValueError(f"Pinned bytes/mode differ from Git: {name}")
    if len(tracked) != 116 or inventory(checkout, True) != tracked:
        parser.error("Expected the complete pristine 116-file CLI pin closure")
    files = sorted((checkout / "src/main/java").rglob("*.java"))
    if len(files) != 26 or any(str(path.relative_to(checkout)) not in tracked for path in files):
        parser.error("Expected all 26 original production Java units, including metadata")
    if not re.search(r'^JAVA_VERSION="19(?:[.+-][^\"]*)?"$', (jdk / "release").read_text(), re.MULTILINE):
        parser.error("--jdk must identify JDK 19")
    cases = re.findall(r'test\("([^\"]+)",CliPublicBoundaryOracle::', CALLER.read_text())
    golden = EXPECTED.read_bytes()
    rows = [line.split("\t", 1) for line in golden.decode("utf-8").splitlines()]
    if len(cases) != len(set(cases)) or len(cases) != 24 or [r[0] for r in rows] != cases or not all(len(r) == 2 and r[1].startswith("PASS|") for r in rows):
        raise ValueError("Caller and complete 24-row expected output disagree")
    protected = {str(path): record(path) for path in [
        Path(__file__).resolve(), CALLER, EXPECTED, FIXTURE,
        ROOT / "scripts/runtime_fixture.py", ROOT / "scripts/checkpoint_process.py", ROOT / "scripts/checkpoint_support.py", jdk / "bin/java", jdk / "bin/javac", jdk / "lib/modules", jdk / "release",
    ]}
    output.mkdir(parents=True)
    for name in ["classes", "logs", "tmp", "empty"]:
        (output / name).mkdir()
    archived_manifest = output / "runtime-fixture.json"
    archived_manifest.write_bytes(FIXTURE.read_bytes())
    if record(archived_manifest)["sha256"] != protected[str(FIXTURE)]["sha256"]:
        raise ValueError("Runtime fixture manifest changed during archive")
    protected[str(archived_manifest)] = record(archived_manifest)
    specification = load_manifest(archived_manifest)
    result = {"runtime_fixture": {"manifest_path": str(FIXTURE), "archived_path": str(archived_manifest),
              "sha256": specification["manifest_sha256"], "runs": []}, "status": "RUNNING_ORIGINAL_CLI_BOUNDARY24", "pin": PIN, "checkout": str(checkout),
              "source_count": 26, "expected_cases": cases, "inputs": protected,
              "pin_files": tracked, "commands": [], "guards": [], "runs": [],
              "translator": None, "Rust_parity": False, "full_CLI_acceptance": False,
              "controller_completed": False}

    def save():
        (output / "results.json").write_text(json.dumps(result, indent=2) + "\n")

    def guard(label):
        if git("rev-parse", "HEAD").decode().strip() != PIN or git("status", "--porcelain=v1", "--untracked-files=all"):
            raise ValueError(f"Pin changed at {label}")
        if inventory(checkout, True) != tracked or any(record(path) != wanted for path, wanted in protected.items()):
            raise ValueError(f"Input bytes/modes/census changed at {label}")
        result["guards"].append(label)
        save()

    def run(label, command):
        stdout, stderr = output / "logs" / (label + ".stdout"), output / "logs" / (label + ".stderr")
        outcome = run_child(command, output, env, stdout, stderr, 240)
        result["commands"].append({"label": label, "command": command, "exit": outcome["exit_code"],
            "outcome": outcome, "terminal_reaped": outcome["direct_child_reaped"]
                and all(row.get("terminal_reaped") is True for row in outcome["cleanup"]),
            "seconds": outcome["seconds"],
            "stdout": {"path": str(stdout), **record(stdout)}, "stderr": {"path": str(stderr), **record(stderr)}})
        save()
        if not lifecycle_ok(outcome):
            raise ValueError("Original child failed: " + label + "; outcome=" + repr(outcome))
        return outcome["exit_code"], stdout.read_bytes()

    failed = False
    try:
        guard("before-javac")
        code, _ = run("javac", [str(jdk / "bin/javac"), "--release", "8", "-encoding", "UTF-8", "-proc:none",
            "--class-path", str(output / "empty"), "--source-path", str(output / "empty"),
            "-d", str(output / "classes"), *map(str, files), str(CALLER)])
        guard("after-javac")
        if code:
            raise ValueError("Original javac failed; see retained stderr")
        classes = inventory(output / "classes")
        if not classes:
            raise ValueError("No original class files produced")
        for index in [1, 2]:
            fixture = RuntimeFixture(output / "tmp" / str(index), specification)
            fixture_row = {"index": index, "root": str(fixture.root), "events": fixture.events,
                           "observation_errors": {}}
            result["runtime_fixture"]["runs"].append(fixture_row)
            label = f"jvm{index}"
            guard(f"before-jvm{index}")
            command = [str(jdk / "bin/java"), "-Xss8m", "-Duser.language=en", "-Duser.country=US",
                "-Duser.timezone=UTC", "-Djava.io.tmpdir=" + str(fixture.root), "-cp", str(output / "classes"),
                "oracle.CliPublicBoundaryOracle"]
            def reaped():
                launched = [row for row in result["commands"] if row["label"] == label]
                return bool(launched) and all(row["terminal_reaped"] for row in launched)
            primary_failed = False
            try:
                code, actual = run_observed_launch(fixture, label, lambda: run(label, command),
                    reaped, save, fixture_row["observation_errors"])
            except BaseException:
                primary_failed = True
                raise
            finally:
                try:
                    # Empty launch set means no process was started, safe to clean.
                    fixture.cleanup(all(row["terminal_reaped"] for row in result["commands"]))
                    fixture_row["cleaned_after_reaping"] = True
                except BaseException as error:
                    fixture_row["cleanup_error"] = repr(error)
                    if not primary_failed:
                        raise
                finally:
                    save()
            result["runs"].append({"index": index, "exit": code, "exact_expected": actual == golden})
            if inventory(output / "classes") != classes:
                raise ValueError("Original class files changed during execution")
            guard(f"after-jvm{index}")
        result["class_files"] = classes
        if any(run["exit"] != 0 or not run["exact_expected"] for run in result["runs"]):
            raise ValueError("Original Java outcomes differ from the complete expected 24 rows")
        result["status"] = "PASS_ORIGINAL_CLI_BOUNDARY24_TWICE_NOT_RUST_PARITY"
    except BaseException as error:
        failed = True
        result["status"] = "FAIL_ORIGINAL_CLI_BOUNDARY24_PRESERVED"
        result["error"] = repr(error)
        traceback.print_exc()
    finally:
        try:
            guard("final")
            census = output / "output-census.json"
            census.write_text(json.dumps({name: inventory(output / name) for name in ["classes", "logs", "tmp", "empty"]}, indent=2) + "\n")
            result["output_census"] = record(census)
        except BaseException as error:
            failed = True
            result["guard_error"] = repr(error)
            result["status"] = "FAIL_ORIGINAL_CLI_BOUNDARY24_PRESERVED"
        result["controller_completed"] = True
        result["all_children_terminal_reaped"] = all(command["terminal_reaped"] for command in result["commands"])
        result["utc"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        save()
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
