#!/usr/bin/env python3
"""Export pinned fixed-pattern SDF number/calendar metadata (Python3.10+, stdlib).

No parser, defaults, locale fallback or compiler admission. Era rows are selection
inputs; this producer never freezes a current-era value or class-init clock.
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


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def validate(payload):
    at = 0

    def take(size):
        nonlocal at
        value = payload[at:at + size]
        if len(value) != size:
            raise ValueError("truncated FPF2")
        at += size
        return value

    def integer():
        return struct.unpack(">i", take(4))[0]

    def text():
        count = integer()
        if not 0 <= count <= 100000:
            raise ValueError("invalid UTF16 length")
        return list(struct.unpack(">" + "H" * count, take(count * 2)))

    def encoded_text(units):
        return struct.pack(">i", len(units)) + b"".join(struct.pack(">H", unit) for unit in units)

    def label(units):
        return b"".join(struct.pack(">H", unit) for unit in units).decode("utf-16-be")

    if take(4) != b"FPF2" or integer() != 1034:
        raise ValueError("unexpected FPF2 inventory")
    rebuilt = bytearray(b"FPF2" + struct.pack(">i", 1034))
    profiles = []
    for _ in range(1034):
        start = at
        identifiers = [text() for _ in range(5)]
        integer_only, grouping = take(2)
        if (integer_only, grouping) != (1, 0):
            raise ValueError("unexpected actual SDF number flags")
        affixes = [text() for _ in range(4)]
        numeric_symbols = [text() for _ in range(3)]
        minus_sign = struct.unpack(">H", take(2))[0]
        count = integer()
        if not -1 <= count <= 10000:
            raise ValueError("invalid YEAR LONG map size")
        names = None if count == -1 else [(text(), integer()) for _ in range(count)]
        if names is not None and [tuple(name) for name, _ in names] != sorted(set(tuple(name) for name, _ in names)):
            raise ValueError("YEAR map not strictly sorted")
        encoded = b"".join(encoded_text(value) for value in identifiers) + bytes([integer_only, grouping])
        encoded += b"".join(encoded_text(value) for value in affixes + numeric_symbols)
        encoded += struct.pack(">Hi", minus_sign, count)
        for name, value in names or []:
            encoded += encoded_text(name) + struct.pack(">i", value)
        if encoded != payload[start:at]:
            raise ValueError("profile roundtrip mismatch")
        rebuilt.extend(encoded)
        tag, key, kind, calendar_class, number_class = [label(value) for value in identifiers]
        profiles.append(dict(tag=tag, java_locale_key=key, calendar=kind,
            calendar_class=calendar_class, number_class=number_class,
            parse_integer_only=bool(integer_only), grouping_used=bool(grouping),
            positive_prefix=affixes[0], positive_suffix=affixes[1], negative_prefix=affixes[2],
            negative_suffix=affixes[3], exponent_separator=numeric_symbols[0],
            nan=numeric_symbols[1], infinity=numeric_symbols[2], minus_sign=minus_sign,
            year_long_names=names,
            encoded_sha256=hashlib.sha256(encoded).hexdigest()))
    keys = [(row["tag"], row["java_locale_key"]) for row in profiles]
    if keys != sorted(set(keys)) or len(set(row["java_locale_key"] for row in profiles)) != 1034:
        raise ValueError("duplicate/unordered locale identities")
    count = integer()
    if count != 5:
        raise ValueError("unexpected pinned Japanese era count")
    rebuilt.extend(struct.pack(">i", count))
    eras = []
    for expected in range(1, count + 1):
        index, name, abbreviation = integer(), text(), text()
        since = struct.unpack(">q", take(8))[0]
        local_time = take(1)[0]
        date = [integer() for _ in range(7)]
        if index != expected or local_time not in (0, 1):
            raise ValueError("invalid era input shape")
        rebuilt.extend(struct.pack(">i", index) + encoded_text(name) + encoded_text(abbreviation)
            + struct.pack(">qB", since, local_time) + b"".join(struct.pack(">i", value) for value in date))
        eras.append(dict(index=index, name=name, abbreviation=abbreviation,
            since_millis=since, local_time=bool(local_time), since_date=date))
    if at != len(payload) or bytes(rebuilt) != payload:
        raise ValueError("complete decoded-field FPF2 roundtrip mismatch")
    if any(a["since_millis"] >= b["since_millis"] for a, b in zip(eras, eras[1:])):
        raise ValueError("era inputs not increasing")
    return profiles, eras


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", type=Path, default=Path("/usr/lib/jvm/java-19-openjdk-amd64"))
    parser.add_argument("--output", type=Path, default=ROOT / "runtime/java-date/data")
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--standalone", action="store_true", help="data-only replay, no source inventory mutation")
    args = parser.parse_args()
    jdk = args.jdk.resolve()
    java_source = ROOT / "scripts/export-java-date-profile-data.java"
    protected = {"exporter.py": Path(__file__).resolve(), "exporter.java": java_source,
        "java": jdk / "bin/java", "javac": jdk / "bin/javac", "modules": jdk / "lib/modules",
        "tzdb.dat": jdk / "lib/tzdb.dat", "release": jdk / "release"}
    before = {key: digest(path) for key, path in protected.items()}
    receipt = dict(status="RUNNING", before=before, commands=[],
        protected_paths={key: str(value) for key, value in protected.items()})
    args.receipt.parent.mkdir(parents=True, exist_ok=True)

    def save():
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")

    def guard():
        if before != {key: digest(path) for key, path in protected.items()}:
            raise RuntimeError("protected exporter/JDK input changed")

    try:
        save()
        if any(before[key] != value for key, value in PINNED.items()):
            raise RuntimeError("exact pinned JDK19 tools/modules/tzdb required")
        with tempfile.TemporaryDirectory(prefix="java-date-profile-export-") as temporary:
            work = Path(temporary)
            env = dict(PATH=str(jdk / "bin") + ":/usr/bin:/bin", JAVA_HOME=str(jdk),
                LANG="C.UTF-8", LC_ALL="C.UTF-8", TZ="UTC", TMPDIR=str(work), RUST_MIN_STACK="8388608")

            def run(command, timeout):
                guard()
                started = time.monotonic()
                child = subprocess.Popen(command, cwd=work, env=env, stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE, start_new_session=True)
                try:
                    stdout, stderr = child.communicate(timeout=timeout)
                except BaseException as error:
                    os.killpg(child.pid, signal.SIGKILL)
                    stdout, stderr = child.communicate()
                    receipt["commands"].append(dict(command=[str(x) for x in command], environment=env,
                        timed_out=isinstance(error, subprocess.TimeoutExpired), exit_code=child.returncode,
                        direct_child_reaped=child.poll() is not None, stdout=stdout.decode("utf-8"), stderr=stderr.decode("utf-8")))
                    save()
                    raise
                row = dict(command=[str(x) for x in command], environment=env, timed_out=False,
                    exit_code=child.returncode, direct_child_reaped=child.poll() is not None,
                    seconds=round(time.monotonic() - started, 3), stdout=stdout.decode("utf-8"), stderr=stderr.decode("utf-8"))
                receipt["commands"].append(row)
                save()
                guard()
                if child.returncode:
                    raise RuntimeError("original child failed: " + repr(row))
                return row["stdout"], row["stderr"]

            _, version = run([str(jdk / "bin/java"), "-Xss8m", "-version"], 30)
            run([str(jdk / "bin/javac"), "-J-Xss8m", "-encoding", "UTF-8", "-d", str(work), str(java_source)], 60)
            profile = ["-Xss8m", "-Xmx256m", "-Djava.locale.providers=CLDR,COMPAT",
                "-Duser.language=en", "-Duser.country=US", "-Duser.timezone=UTC",
                "--add-opens=java.base/sun.util.calendar=ALL-UNNAMED",
                "--add-opens=java.base/java.text=ALL-UNNAMED"]
            metadata, _ = run([str(jdk / "bin/java"), *profile, "-cp", str(work),
                "ExportJavaDateProfileData", str(work / "format-profile-data.bin")], 60)
            payload = (work / "format-profile-data.bin").read_bytes()
            profiles, eras = validate(payload)
            manifest = dict(schema="FPF2", classification="fixed-pattern SDF metadata only; no parser/default/compiler admission",
                jdk_version=version.strip(), inputs_sha256=before, provider_profile=profile,
                environment={key: env[key] for key in ("LANG", "LC_ALL", "TZ", "RUST_MIN_STACK")},
                bytes=len(payload), sha256=hashlib.sha256(payload).hexdigest(), original_metadata=metadata.strip().splitlines(),
                counts=dict(locales=len(profiles), japanese_eras=len(eras), year_maps=sum(p["year_long_names"] is not None for p in profiles)),
                string_encoding="lossless UTF16, BE i32 code-unit length; signed BE i32 numeric values",
                japanese_era_policy="selection inputs only; no class-initialization clock or currently selected era exported; supplemental era property absent",
                validation="all exact locale keys and all decoded fields re-encoded byte-for-byte; every original integer negative prefix equals DecimalFormatSymbols.getMinusSignText", profiles=profiles, japanese_eras=eras)
            outputs = {"format-profile-data.bin": payload,
                "format-profile-manifest.json": (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()}
            guard()
            for name, content in outputs.items():
                path = args.output / name
                if args.check:
                    if not path.exists() or path.read_bytes() != content:
                        raise RuntimeError("stale profile export: " + str(path))
                else:
                    args.output.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(content)
            receipt.update(status="PASS", counts=manifest["counts"], bytes=len(payload), data_sha256=manifest["sha256"])
    except BaseException as error:
        receipt.update(status="FAIL", error=repr(error))
        raise
    finally:
        receipt["after"] = {key: digest(path) for key, path in protected.items()}
        receipt["bookends_equal"] = before == receipt["after"]
        receipt["all_children_reaped"] = all(row["direct_child_reaped"] for row in receipt["commands"])
        save()
    print(json.dumps({key: receipt[key] for key in ("status", "counts", "bytes", "data_sha256", "bookends_equal", "all_children_reaped")}))


if __name__ == "__main__":
    main()
