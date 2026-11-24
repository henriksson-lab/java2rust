#!/usr/bin/env python3
"""Reproduce pinned JDK19 legacy ZoneInfo observations (Python 3.10+, no packages).

Pure data only: no translator, inventory mutation, runtime defaults or parser
admission. --standalone is explicit documentation of this independent replay.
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
PINNED = {
    "java": "0fbad263c2e14d55f8c9b5d0ef158b6b99fe66bbc272dd4f39256a55b86e7f17",
    "javac": "00679fe445bda79e87b11b683a42a6e90144934a68a559ac64b33847b6ca1954",
    "modules": "9c2ee3f24d3a06e14e2776a82333a3cd2c9bfcd8e150cef242f46350ad476d60",
    "tzdb.dat": "bb4f4d771d79ed49bd7f09e2be97c934625b672d393ad178b09cae82e996e999",
}
DATA_SHA256 = "12115e7d36c0f8e54cb3adcd6fdabdf38567c56da11061f1dadf222541c74998"


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def validate(payload):
    """Decode/re-encode every field; validate all three legacy search domains."""
    cursor = 0
    rebuilt = bytearray()

    def encoded_text(value):
        raw = value.encode("utf-8")
        return struct.pack(">i", len(raw)) + raw

    def encoded_array(values, kind):
        return struct.pack(">i", -1 if values is None else len(values)) + b"".join(
            struct.pack(">" + kind, value) for value in values or [])

    def take(size):
        nonlocal cursor
        value = payload[cursor:cursor + size]
        if len(value) != size:
            raise ValueError("truncated JZL1")
        cursor += size
        return value

    def integer():
        return struct.unpack(">i", take(4))[0]

    def text():
        size = integer()
        if not 0 <= size <= 65536:
            raise ValueError("invalid JZL1 text length")
        return take(size).decode("utf-8", errors="strict")

    def array(kind):
        count = integer()
        if count == -1:
            return None
        if not 0 <= count <= 100000:
            raise ValueError("invalid JZL1 array length")
        width = 8 if kind == "q" else 4
        return [struct.unpack(">" + kind, take(width))[0] for _ in range(count)]

    if take(4) != b"JZL1" or text() != "2022f":
        raise ValueError("unexpected JZL1 version")
    count = integer()
    if count != 630:
        raise ValueError("unexpected profile count")
    rebuilt.extend(b"JZL1" + encoded_text("2022f") + struct.pack(">i", count))
    profiles = []
    for _ in range(count):
        start = cursor
        identity = text()
        raw, difference, dst, checksum = (integer() for _ in range(4))
        flag = take(1)[0]
        transitions, offsets, tail = array("q"), array("i"), array("i")
        if flag not in (0, 1) or difference != 0 or (tail is not None and len(tail) != 10):
            raise ValueError("unexpected legacy profile shape: " + identity)
        keys = [[], [], []]
        for transition in transitions or []:
            total_index = transition & 15
            dst_index = (transition >> 4) & 15
            if offsets is None or max(total_index, dst_index) >= len(offsets):
                raise ValueError("invalid transition offset index: " + identity)
            total = offsets[total_index]
            daylight = 0 if dst_index == 0 else offsets[dst_index]
            utc = transition >> 12
            for values, key in zip(keys, (utc, utc + total, utc + total - daylight)):
                values.append(key)
        for values in keys:
            if any(a >= b for a, b in zip(values, values[1:])):
                raise ValueError("non-increasing UTC/wall/standard transition keys: " + identity)
        encoded = (encoded_text(identity) + struct.pack(">iiiiB", raw, difference, dst, checksum, flag)
            + encoded_array(transitions, "q") + encoded_array(offsets, "i") + encoded_array(tail, "i"))
        if encoded != payload[start:cursor]:
            raise ValueError("decoded profile roundtrip mismatch: " + identity)
        rebuilt.extend(encoded)
        profiles.append(dict(id=identity, raw_offset=raw, raw_offset_diff=difference,
            dst_savings=dst, checksum=checksum, will_gmt_offset_change=bool(flag),
            transitions=None if transitions is None else len(transitions),
            offsets=None if offsets is None else len(offsets),
            tail_parameters=tail, encoded_sha256=hashlib.sha256(payload[start:cursor]).hexdigest()))
    ids = [profile["id"] for profile in profiles]
    if ids != sorted(set(ids)):
        raise ValueError("profile IDs not strictly sorted")
    if integer() != 266:
        raise ValueError("unexpected alias count")
    rebuilt.extend(struct.pack(">i", 266))
    aliases = []
    for _ in range(266):
        key, value = text(), text()
        if key not in ids or value not in ids:
            raise ValueError("alias outside exact available-ID inventory")
        aliases.append([key, value])
        rebuilt.extend(encoded_text(key) + encoded_text(value))
    if [key for key, _ in aliases] != sorted(set(key for key, _ in aliases)):
        raise ValueError("aliases not strictly sorted")
    if cursor != len(payload) or bytes(rebuilt) != payload:
        raise ValueError("JZL1 complete-field roundtrip mismatch")
    if hashlib.sha256(payload).hexdigest() != DATA_SHA256:
        raise ValueError("observations differ from independently measured pinned JDK19 inventory")
    return profiles, aliases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", type=Path, default=Path("/usr/lib/jvm/java-19-openjdk-amd64"))
    parser.add_argument("--output", type=Path, default=ROOT / "runtime/java-date/data")
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--standalone", action="store_true", help="data-only replay; no source inventory required")
    args = parser.parse_args()
    jdk = args.jdk.resolve()
    java_source = ROOT / "scripts/export-java-legacy-zone-data.java"
    protected = {"exporter.py": Path(__file__).resolve(), "exporter.java": java_source,
        "java": jdk / "bin/java", "javac": jdk / "bin/javac",
        "modules": jdk / "lib/modules", "tzdb.dat": jdk / "lib/tzdb.dat", "release": jdk / "release"}
    before = {key: digest(path) for key, path in protected.items()}
    receipt = dict(status="RUNNING", before=before,
        protected_paths={key: str(path) for key, path in protected.items()}, commands=[])
    args.receipt.parent.mkdir(parents=True, exist_ok=True)

    def save():
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")

    def guard():
        if before != {key: digest(path) for key, path in protected.items()}:
            raise RuntimeError("protected exporter/JDK input changed")

    try:
        save()
        if any(before[key] != expected for key, expected in PINNED.items()):
            raise RuntimeError("this export requires exact pinned JDK19 tools/modules/tzdb")
        with tempfile.TemporaryDirectory(prefix="java-legacy-zone-export-") as temporary:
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
                except BaseException as error:
                    timed_out = isinstance(error, subprocess.TimeoutExpired)
                    os.killpg(child.pid, signal.SIGKILL)
                    child.communicate()
                    receipt["commands"].append(dict(command=[str(x) for x in command],
                        environment=env, exit_code=child.returncode, timed_out=timed_out,
                        direct_child_reaped=child.poll() is not None))
                    save()
                    raise
                row = dict(command=[str(x) for x in command], environment=env, exit_code=child.returncode,
                    direct_child_reaped=child.poll() is not None, timed_out=timed_out,
                    seconds=round(time.monotonic() - started, 3), stdout=stdout.decode("utf-8"),
                    stderr=stderr.decode("utf-8"))
                receipt["commands"].append(row)
                save()
                guard()
                if child.returncode:
                    raise RuntimeError("original export child failed: " + repr(row))
                return row["stdout"], row["stderr"]

            _, version = run([str(jdk / "bin/java"), "-Xss8m", "-version"], 30)
            run([str(jdk / "bin/javac"), "-J-Xss8m", "-encoding", "UTF-8", "-d", str(work), str(java_source)], 60)
            profile = ["-Xss8m", "-Xmx256m", "-Dsun.timezone.ids.oldmapping=false",
                "-Djava.locale.providers=CLDR,COMPAT", "-Duser.language=en", "-Duser.country=US",
                "-Duser.timezone=UTC", "--add-opens=java.base/sun.util.calendar=ALL-UNNAMED"]
            metadata, _ = run([str(jdk / "bin/java"), *profile, "-cp", str(work),
                "ExportJavaLegacyZoneData", str(work / "legacy-zone-data.bin")], 60)
            payload = (work / "legacy-zone-data.bin").read_bytes()
            profiles, aliases = validate(payload)
            manifest = dict(schema="JZL1", tzdb_version="2022f",
                classification="decoded legacy ZoneInfo observations; no parser or compiler admission",
                jdk_version=version.strip(), provider_profile=profile,
                environment={key: env[key] for key in ("LANG", "LC_ALL", "TZ", "RUST_MIN_STACK")},
                inputs_sha256=before, original_metadata=metadata.strip().splitlines(),
                bytes=len(payload), sha256=hashlib.sha256(payload).hexdigest(),
                counts=dict(profiles=len(profiles), aliases=len(aliases),
                    transitions=sum(p["transitions"] or 0 for p in profiles),
                    null_transition_profiles=sum(p["transitions"] is None for p in profiles)),
                validation="complete-field byte roundtrip; all exact IDs/aliases; all UTC/wall/standard keys increasing; independent original inventory SHA256",
                string_encoding="standard UTF8, signed BE i32 byte length (not modified UTF8)",
                profiles=profiles, aliases=aliases)
            outputs = {"legacy-zone-data.bin": payload,
                "legacy-zone-manifest.json": (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()}
            guard()
            for name, content in outputs.items():
                destination = args.output / name
                if args.check:
                    if not destination.exists() or destination.read_bytes() != content:
                        raise RuntimeError("stale legacy export: " + str(destination))
                else:
                    args.output.mkdir(parents=True, exist_ok=True)
                    destination.write_bytes(content)
            receipt.update(status="PASS", counts=manifest["counts"], bytes=len(payload), data_sha256=manifest["sha256"])
    except BaseException as error:
        receipt.update(status="FAIL", error=repr(error))
        raise
    finally:
        receipt["after"] = {key: digest(path) for key, path in protected.items()}
        receipt["bookends_equal"] = receipt["after"] == before
        receipt["all_children_reaped"] = all(row["direct_child_reaped"] for row in receipt["commands"])
        save()
    print(json.dumps({key: receipt[key] for key in ("status", "counts", "bytes", "data_sha256",
        "bookends_equal", "all_children_reaped")}))


if __name__ == "__main__":
    main()
