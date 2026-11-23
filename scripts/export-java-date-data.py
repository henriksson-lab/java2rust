#!/usr/bin/env python3
"""Export exact JDK19 available-locale observations; never selects runtime defaults.

No third-party Python packages or JDK implementation source are used. The complete
child/guard receipt goes to --receipt; committed manifest/data are deterministic.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import struct
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent.parent
MAGIC = b"JDATE001"


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def u32(value):
    return struct.pack(">I", value)


def encode_observations(path):
    strings, string_ids, rows, row_ids, tables, table_ids, locales = [], {}, [], {}, [], {}, []
    observations = []
    with path.open("rb") as source:
        def integer():
            value = source.read(4)
            if len(value) != 4:
                raise ValueError("truncated original inventory")
            return struct.unpack(">I", value)[0]

        def text():
            size = integer()
            value = source.read(size * 2)
            if len(value) != size * 2:
                raise ValueError("truncated UTF16")
            return value

        def intern(value):
            if value not in string_ids:
                string_ids[value] = len(strings)
                strings.append(value)
            return string_ids[value]

        count = integer()
        for _ in range(count):
            tag_raw, key_raw, kind_raw = text(), text(), text()
            tag, key, kind = (value.decode("utf-16-be") for value in (tag_raw, key_raw, kind_raw))
            zero = source.read(2)
            if len(zero) != 2:
                raise ValueError("truncated zero digit")
            raw_symbols = [tuple(text() for _ in range(integer())) for _ in range(6)]
            symbols = [tuple(intern(value) for value in group) for group in raw_symbols]
            symbol_bytes = b"".join(u32(len(group)) + b"".join(u32(len(value) // 2) + value
                for value in group) for group in raw_symbols)
            raw_rows, table = [], []
            for _ in range(integer()):
                row = tuple(text() for _ in range(integer()))
                if len(row) != 7:
                    raise ValueError("new zone row shape; review exporter and consumer")
                raw_rows.append(row)
                indexed = tuple(intern(value) for value in row)
                if indexed not in row_ids:
                    row_ids[indexed] = len(rows)
                    rows.append(indexed)
                table.append(row_ids[indexed])
            table = tuple(table)
            if table not in table_ids:
                table_ids[table] = len(tables)
                tables.append(table)
            # Roundtrip every locale's exact ordered original UTF16 table.
            original = u32(len(raw_rows)) + b"".join(u32(len(row)) + b"".join(
                u32(len(value) // 2) + value for value in row) for row in raw_rows)
            rebuilt = u32(len(table)) + b"".join(u32(7) + b"".join(
                u32(len(strings[n]) // 2) + strings[n] for n in rows[r]) for r in table)
            if rebuilt != original:
                raise ValueError("zone table roundtrip mismatch")
            locales.append((intern(tag_raw), intern(key_raw), intern(kind_raw), zero, symbols, table_ids[table]))
            observations.append(dict(tag=tag, java_locale_key=key, calendar=kind, zero_digit=int.from_bytes(zero, "big"),
                symbol_sha256=hashlib.sha256(symbol_bytes).hexdigest(),
                zone_rows=len(table), zone_sha256=hashlib.sha256(original).hexdigest()))
        if source.read(1):
            raise ValueError("trailing original inventory")
    if [(x["tag"], x["java_locale_key"]) for x in observations] != sorted((x["tag"], x["java_locale_key"]) for x in observations):
        raise ValueError("locale keys must be strictly ordered")
    if len({x["java_locale_key"] for x in observations}) != len(observations):
        raise ValueError("duplicate locale key")
    result = bytearray(MAGIC)
    result += u32(len(strings))
    for value in strings:
        result += u32(len(value) // 2) + value
    result += u32(len(rows))
    for row in rows:
        for value in row:
            result += u32(value)
    result += u32(len(tables))
    for table in tables:
        result += u32(len(table))
        for value in table:
            result += u32(value)
    result += u32(len(locales))
    for tag, key, kind, zero, symbols, table in locales:
        result += u32(tag) + u32(key) + u32(kind) + zero
        for group in symbols:
            result += u32(len(group))
            for value in group:
                result += u32(value)
        result += u32(table)
    return bytes(result), observations, dict(strings=len(strings), zone_rows=len(rows),
        zone_tables=len(tables), locales=len(locales))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", type=Path, default=Path("/usr/lib/jvm/java-19-openjdk-amd64"))
    parser.add_argument("--output", type=Path, default=ROOT / "runtime/java-date/data")
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--check", action="store_true", help="compare regenerated data without modifying it")
    parser.add_argument("--standalone", action="store_true", help="reproduce bundle data without a translator source inventory")
    args = parser.parse_args()
    jdk = args.jdk.resolve()
    java_source = ROOT / "scripts/export-java-date-data.java"
    protected = {"exporter.py": Path(__file__).resolve(), "exporter.java": java_source,
        "java": jdk / "bin/java", "javac": jdk / "bin/javac", "modules": jdk / "lib/modules",
        "tzdb.dat": jdk / "lib/tzdb.dat", "release": jdk / "release",
        "cldr.md": jdk / "legal/java.base/cldr.md", "unicode.md": jdk / "legal/java.base/unicode.md"}
    before = {key: digest(path) for key, path in protected.items()}
    receipt = dict(status="RUNNING", before=before, protected_paths={k: str(v) for k, v in protected.items()}, commands=[])
    args.receipt.parent.mkdir(parents=True, exist_ok=True)

    def save():
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")

    def guard():
        if before != {key: digest(path) for key, path in protected.items()}:
            raise RuntimeError("protected exporter/JDK input changed")

    try:
        save()
        with tempfile.TemporaryDirectory(prefix="java-date-export-") as temporary:
            work = Path(temporary)
            env = dict(PATH=str(jdk / "bin") + ":/usr/bin:/bin", JAVA_HOME=str(jdk),
                LANG="C.UTF-8", LC_ALL="C.UTF-8", TZ="UTC", TMPDIR=str(work), RUST_MIN_STACK="8388608")

            def run(command, timeout):
                guard()
                started = time.monotonic()
                child = subprocess.Popen(command, cwd=work, env=env, stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE, start_new_session=True)
                timed_out = False
                try:
                    stdout, stderr = child.communicate(timeout=timeout)
                except subprocess.TimeoutExpired:
                    timed_out = True
                    os.killpg(child.pid, signal.SIGKILL)
                    stdout, stderr = child.communicate()
                row = dict(command=[str(x) for x in command], environment=env, exit_code=child.returncode,
                    direct_child_reaped=child.poll() is not None, timed_out=timed_out,
                    seconds=round(time.monotonic() - started, 3), stdout=stdout.decode("utf-8"),
                    stderr=stderr.decode("utf-8"))
                receipt["commands"].append(row)
                save()
                guard()
                if timed_out or child.returncode:
                    raise RuntimeError("original export child failed: " + repr(row))
                return row["stdout"], row["stderr"]

            _, version = run([str(jdk / "bin/java"), "-version"], 30)
            if 'version "19.0.2"' not in version:
                raise RuntimeError("this export profile requires pinned JDK 19.0.2")
            run([str(jdk / "bin/javac"), "-encoding", "UTF-8", "-d", str(work), str(java_source)], 60)
            profile = ["-Xmx768m", "-Djava.locale.providers=CLDR,COMPAT", "-Duser.language=en",
                "-Duser.country=US", "-Duser.timezone=UTC"]
            metadata, _ = run([str(jdk / "bin/java"), *profile, "-cp", str(work),
                "ExportJavaDateData", str(work / "observations.bin")], 180)
            payload, locales, counts = encode_observations(work / "observations.bin")
            manifest = dict(schema="JDATE001", classification="observations; no parser, defaults or timezone rules",
                provider_profile=profile, environment={"LANG": "C.UTF-8", "LC_ALL": "C.UTF-8", "TZ": "UTC"},
                jdk_version=version.strip(), original_metadata=metadata.strip().splitlines(),
                inputs_sha256=before, counts=counts, bytes=len(payload), sha256=hashlib.sha256(payload).hexdigest(),
                validation="every ordered locale zone table reconstructed byte-for-byte from indexed pools",
                locales=locales)
            outputs = {"date-data.bin": payload, "manifest.json": (json.dumps(manifest, indent=2,
                sort_keys=True) + "\n").encode()}
            for name, content in outputs.items():
                destination = args.output / name
                if args.check:
                    if not destination.exists() or destination.read_bytes() != content:
                        raise RuntimeError("stale export: " + str(destination))
                else:
                    args.output.mkdir(parents=True, exist_ok=True)
                    destination.write_bytes(content)
            # Preserve the notices accompanying the observed JDK locale data.
            for name in ("cldr.md", "unicode.md"):
                destination = args.output.parent / "licenses" / name
                content = protected[name].read_bytes()
                if args.check:
                    if not destination.exists() or destination.read_bytes() != content:
                        raise RuntimeError("stale data notice: " + str(destination))
                else:
                    destination.parent.mkdir(parents=True, exist_ok=True)
                    destination.write_bytes(content)
            if not args.standalone and args.output.resolve() == (ROOT / "runtime/java-date/data").resolve():
                paths = sorted(path.relative_to(ROOT).as_posix() for path in (ROOT / "runtime/java-date").rglob("*")
                    if path.is_file() and "target" not in path.relative_to(ROOT / "runtime/java-date").parts)
                paths += ["scripts/export-java-date-data.java", "scripts/export-java-date-data.py"]
                lines = ["// Generated by scripts/export-java-date-data.py; do not edit.",
                    "pub(crate) const FILES: &[crate::runtime_assets::RuntimeAsset] = &["]
                lines += ['    crate::runtime_assets::RuntimeAsset { path: "' + path +
                    '", bytes: include_bytes!("../' + path + '") },' for path in sorted(paths)]
                inventory = ("\n".join(lines + ["];"]) + "\n").encode()
                destination = ROOT / "src/java_date_assets.rs"
                if args.check:
                    if not destination.exists() or destination.read_bytes() != inventory:
                        raise RuntimeError("stale date bundle inventory")
                else:
                    destination.write_bytes(inventory)
            receipt.update(status="PASS", counts=counts, data_sha256=manifest["sha256"], bytes=len(payload))
    except BaseException as error:
        receipt.update(status="FAIL", error=repr(error))
        raise
    finally:
        receipt["after"] = {key: digest(path) for key, path in protected.items()}
        receipt["bookends_equal"] = receipt["after"] == before
        receipt["all_children_reaped"] = all(x["direct_child_reaped"] for x in receipt["commands"])
        save()
    print(json.dumps({k: receipt[k] for k in ("status", "counts", "bytes", "data_sha256", "bookends_equal", "all_children_reaped")}))


if __name__ == "__main__":
    main()
