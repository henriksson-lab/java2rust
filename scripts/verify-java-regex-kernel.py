#!/usr/bin/env python3
"""Compare the actual emitted regex kernel with independent original-JVM behavior.

This is a kernel gate, not full translated Codec acceptance. It loads the pinned
Codec's original resource-backed Lang/Rule registries without altering sources.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess

REPO = Path(__file__).resolve().parents[1]
FIXTURES = REPO / 'tests/corpus/commons-sweep'


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True, help='New evidence directory')
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    registry = json.loads((REPO / 'scripts/corpus-sweep-candidates.json').read_text())
    corpus = next(row for row in registry['first_sweep'] + registry['later_gathered']
                  if row['id'] == 'commons-codec-1.17.1')
    checkout = REPO / corpus['checkout']
    pin = subprocess.check_output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], text=True).strip()
    assert pin == corpus['commit'], (pin, corpus['commit'])
    assert not subprocess.check_output(['git', '-C', str(checkout), 'status', '--porcelain'])
    java = sorted((checkout / 'src/main/java').rglob('*.java'))
    resources = sorted(path for path in (checkout / 'src/main/resources').rglob('*') if path.is_file())
    assert len(java) == corpus['closure_files'] == 80
    assert len(resources) == corpus['resource_files'] == 128
    helpers = [REPO / 'scripts/GenerateJavaCodecRegexInventory.java',
               FIXTURES / 'RegexUtf16KernelOracle.java', FIXTURES / 'RegexResourceKernelOracle.java',
               FIXTURES / 'RegexReaderOracle.java', FIXTURES / 'RegexReadContractOracle.java']
    kernel = REPO / 'src/java_regex_runtime.rs'
    caller = FIXTURES / 'regex-kernel-oracle.rs'
    read_caller = FIXTURES / 'regex-read-contract-oracle.rs'
    inputs = FIXTURES / 'regex-kernel-resource-inputs.tsv'
    expected_matrix = FIXTURES / 'regex-utf16-kernel-jvm.tsv'
    recorded = {str(path.relative_to(REPO)): sha(path)
                for path in [*java, *resources, *helpers, kernel, caller, read_caller, inputs, expected_matrix, Path(__file__)]}
    report = {'scope': 'Native emitted kernel only; public Pattern/Matcher, source CharSequence and full Codec acceptance remain separate gates',
              'codec_pin': pin, 'source_files': len(java), 'resource_files': len(resources),
              'inputs': recorded, 'steps': [], 'status': 'running'}

    def save():
        (out / 'results.json').write_text(json.dumps(report, indent=2) + '\n')

    def run(name, command):
        step = {'name': name, 'command': list(map(str, command)), 'status': 'running'}
        report['steps'].append(step)
        save()
        with (out / (name + '.stdout')).open('w') as stdout, (out / (name + '.stderr')).open('w') as stderr:
            result = subprocess.run(list(map(str, command)), cwd=REPO, stdout=stdout, stderr=stderr)
        step.update(exit_code=result.returncode, status='pass' if result.returncode == 0 else 'fail')
        save()
        assert result.returncode == 0, (name, out / (name + '.stderr'))
        return out / (name + '.stdout')

    def compare(label, expected, actual):
        left, right = Path(expected).read_bytes(), Path(actual).read_bytes()
        if left != right:
            (out / (label + '.diff')).write_text(''.join(difflib.unified_diff(
                left.decode().splitlines(True), right.decode().splitlines(True), fromfile=str(expected), tofile=str(actual))))
            report['status'] = 'fail: ' + label
            save()
            raise AssertionError(label)
        return {'observations': len(left.splitlines()), 'sha256': hashlib.sha256(left).hexdigest()}

    classes = out / 'classes'
    classes.mkdir()
    run('javac', ['javac', '-encoding', corpus.get('source_encoding', 'UTF-8'), '-d', classes, *java, *helpers])
    # Use the checkout's actual resource tree; no replacement tables or mocks.
    classpath = str(classes) + os.pathsep + str(checkout / 'src/main/resources')
    inventory = run('inventory', ['java', '-cp', classpath, 'GenerateJavaCodecRegexInventory'])
    inventory_rows = inventory.read_text().splitlines()[1:]
    report.update(resource_pattern_texts=len(inventory_rows),
                  resource_pattern_objects=sum(int(row.split('\t', 1)[0]) for row in inventory_rows))
    assert len(inventory_rows) == 310 and report['resource_pattern_objects'] == 538
    matrix = run('jvm-utf16', ['java', '-cp', classpath, 'RegexUtf16KernelOracle'])
    report['original_matrix_unchanged'] = compare('original-matrix', expected_matrix, matrix)
    original = run('jvm-resources', ['java', '-cp', classpath, 'RegexResourceKernelOracle', inventory, inputs])
    original_reader = run('jvm-reader', ['java', '-cp', classpath, 'RegexReaderOracle'])
    production_inventory = run('production-inventory', ['java', '-cp', classpath, 'GenerateJavaCodecRegexInventory', 'include-statics'])
    original_statics = run('jvm-production', ['java', '-cp', classpath, 'RegexResourceKernelOracle', production_inventory, inputs])
    original_contract = run('jvm-read-contract', ['java', '-cp', classpath, 'RegexReadContractOracle'])
    source = out / 'kernel-oracle.rs'
    source.write_text(kernel.read_text() + '\n' + caller.read_text() + '\n' + read_caller.read_text())
    binary = out / 'kernel-oracle'
    run('rustc', ['rustc', '--edition=2021', source, '-o', binary])
    native_matrix = run('rust-utf16', [binary])
    report['utf16'] = compare('utf16', matrix, native_matrix)
    native = run('rust-resources', [binary, inventory, inputs])
    report['resources'] = compare('resources', original, native)
    native_statics = run('rust-production', [binary, production_inventory, inputs])
    report['production'] = compare('production', original_statics, native_statics)
    native_reader = run('rust-reader', [binary, '--live-reader'])
    report['reader'] = compare('reader', original_reader, native_reader)
    native_contract = run('rust-read-contract', [binary, '--read-contract'])
    report['read_contract'] = compare('read-contract', original_contract, native_contract)
    assert all(sha(REPO / path) == digest for path, digest in recorded.items()), 'Input changed during verification'
    report.update(status='pass', input_hashes_unchanged=True)
    save()
    print(json.dumps({key: report[key] for key in ['status', 'resource_pattern_texts', 'resource_pattern_objects', 'utf16', 'resources', 'production', 'reader', 'read_contract']}, indent=2))


if __name__ == '__main__':
    main()
