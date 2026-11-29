#!/usr/bin/env python3
"""Check/embed the pinned JDK19 char identifier table; --regenerate uses development Java only."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / 'runtime/java-character/data/jdk19-identifier-part-char.bin'
PROVENANCE = DATA.with_suffix('.provenance.json')
ORACLE = ROOT / 'runtime/java-character/tools/CharacterIdentifierOracle.java'
RUST = ROOT / 'src/java_text.rs'
BEGIN = '// BEGIN GENERATED JDK19 IDENTIFIER PART CHAR DATA'
END = '// END GENERATED JDK19 IDENTIFIER PART CHAR DATA'
PIN = '4139375572c911fc60e56a047ae250dfa8540c30494730a7133f5c479e491fe4'

def digest(data):
    return hashlib.sha256(data).hexdigest()

def rust_data(data):
    rows = ['    ' + ', '.join(f'0x{value:02x}' for value in data[index:index + 16]) + ','
            for index in range(0, len(data), 16)]
    return (BEGIN + '\n'
            '// scripts/update-java-identifier-char-data.py; see runtime/java-character/data provenance.\n'
            '#[rustfmt::skip]\nconst JAVA19_IDENTIFIER_PART_CHAR_BITS: [u8; 8192] = [\n'
            + '\n'.join(rows) + '\n];\n' + END)

def class_hashes(jdk):
    with zipfile.ZipFile(jdk / 'jmods/java.base.jmod') as archive:
        names = sorted(name for name in archive.namelist()
                       if name == 'classes/java/lang/Character.class'
                       or name.startswith('classes/java/lang/CharacterData') and name.endswith('.class'))
        return {name: digest(archive.read(name)) for name in names}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Check data, provenance and embedded Rust without Java')
    parser.add_argument('--regenerate', action='store_true', help='Run the pinned development oracle before embedding')
    parser.add_argument('--jdk-home', type=Path)
    args = parser.parse_args()
    if args.check and args.regenerate:
        parser.error('--check and --regenerate are separate operations')
    provenance = json.loads(PROVENANCE.read_text())
    if digest(ORACLE.read_bytes()) != provenance['generator_source_sha256']:
        raise SystemExit('oracle source hash differs from the pinned preparation')
    if args.regenerate:
        if args.jdk_home is None:
            parser.error('--regenerate requires --jdk-home')
        jdk = args.jdk_home.resolve()
        before = class_hashes(jdk)
        if before != provenance['jdk_class_sha256']:
            raise SystemExit('JDK Character classes differ from the pinned JDK19 preparation')
        with tempfile.TemporaryDirectory(prefix='java-identifier-char-data-') as temporary:
            out = Path(temporary)
            subprocess.run([str(jdk / 'bin/javac'), '-encoding', 'UTF-8', '-d', str(out), str(ORACLE)], check=True)
            result = subprocess.run([str(jdk / 'bin/java'), '-cp', str(out), 'CharacterIdentifierOracle', str(out / 'bits.bin')],
                                    check=True, capture_output=True, text=True)
            observed = dict(line.split('\t', 1) for line in result.stdout.splitlines())
            if observed.get('java.specification.version') != '19':
                raise SystemExit('oracle must run on Java19')
            data = (out / 'bits.bin').read_bytes()
            if digest(data) != PIN or observed.get('true_count') != str(provenance['true_count']):
                raise SystemExit('oracle output differs from the pinned complete char property')
        if class_hashes(jdk) != before:
            raise SystemExit('JDK Character classes changed during preparation')
        DATA.write_bytes(data)
    data = DATA.read_bytes()
    if len(data) != 8192 or digest(data) != PIN or provenance['data_sha256'] != PIN:
        raise SystemExit('native char bitmap length/hash mismatch')
    if sum(value.bit_count() for value in data) != provenance['true_count']:
        raise SystemExit('native char bitmap cardinality mismatch')
    rust = RUST.read_text()
    before, selected = rust.split(BEGIN, 1)
    _, after = selected.split(END, 1)
    expected = before + rust_data(data) + after
    if args.check:
        if rust != expected:
            raise SystemExit('embedded native char data is stale; run script without --check')
    else:
        RUST.write_text(expected)
    print('JDK19 char identifier table: 65536 inputs, 8192 bytes, pinned provenance and embedded native data agree')

if __name__ == '__main__':
    main()
