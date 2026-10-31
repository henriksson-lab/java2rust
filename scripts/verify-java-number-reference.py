#!/usr/bin/env python3
"""Check the Number reference runtime against independent original Java.

This gate exercises native boxed payloads and actual implementing source callers.
It does not establish translator support for boxing, Number subtype adaptation,
Object operations, native big numbers, or full Commons acceptance.
"""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import subprocess


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--translator', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--prerequisite-runtime', action='store_true',
                        help='Append the current production runtime to an older producer prefix; tests the runtime prerequisite only')
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    producer = args.translator.resolve()
    runtime = repo / 'src/java_number_reference.rs'
    oracle = repo / 'tests/corpus/commons-sweep/NumberReferenceRuntimeOracle.java'
    caller = repo / 'tests/corpus/commons-sweep/number-reference-runtime-oracle.rs'
    files = [runtime, oracle, caller, repo / 'src/lower.rs', Path(__file__).resolve()]
    report = {'scope': __doc__, 'mode': 'runtime prerequisite' if args.prerequisite_runtime else 'emitted runtime',
              'producer_sha256': sha(producer), 'inputs': {str(p): sha(p) for p in files},
              'status': 'running', 'steps': []}

    def save():
        (root / 'results.json').write_text(json.dumps(report, indent=2) + '\n')

    def run(name, command, *, failure=False):
        command = list(map(str, command))
        process = subprocess.run(command, text=True, capture_output=True, timeout=180)
        (root / (name + '.stdout')).write_text(process.stdout)
        (root / (name + '.stderr')).write_text(process.stderr)
        report['steps'].append({'name': name, 'command': command, 'exit_code': process.returncode,
                                'expected_failure': failure})
        save()
        if (process.returncode != 0) != failure:
            report['status'] = 'failed: ' + name
            save()
            raise RuntimeError(f'{name} unexpected exit {process.returncode}; see {root}')
        return process.stdout, process.stderr

    classes = root / 'classes'
    classes.mkdir()
    run('javac', ['javac', '-d', classes, oracle])
    expected, _ = run('java', ['java', '-cp', classes, 'NumberReferenceRuntimeOracle'])
    source = root / 'NumberRuntimeInventory.java'
    source.write_text('class NumberRuntimeInventory { Number value; Class<?> type; }\n')
    raw, _ = run('translation', [producer, source])
    (root / 'generated.rs').write_text(raw)
    prefix = raw
    if args.prerequisite_runtime:
        assert 'pub struct JavaBoxedNumber' not in raw
        prefix += '\n' + runtime.read_text()
    else:
        assert 'pub struct JavaBoxedNumber' in raw
    main_rs = root / 'main.rs'
    main_rs.write_text(prefix + '\n' + caller.read_text())
    run('rustc', ['rustc', '--edition=2021', main_rs, '-o', root / 'oracle'])
    actual, _ = run('rust', [root / 'oracle'])
    exact = actual == expected * 2
    if not exact:
        (root / 'oracle.diff').write_text(''.join(difflib.unified_diff(
            (expected * 2).splitlines(True), actual.splitlines(True), fromfile='Java twice', tofile='Rust local/sync')))
    negatives = []
    for name, body, fragments in [
        ('local-thread', 'fn require<T: Send + Sync>() {} fn main() { require::<JavaLocalNumber>(); }',
         ['Rc<', 'cannot be sent', 'cannot be shared']),
        ('local-upgrade', 'fn main() { fn upgrade(v: JavaLocalNumber) -> JavaSyncNumber { v.into() } }',
         ['From<JavaLocalNumber>', 'JavaSyncNumber']),
    ]:
        path = root / (name + '.rs')
        path.write_text(prefix + '\n' + body)
        _, stderr = run(name, ['rustc', '--edition=2021', path, '-o', root / name], failure=True)
        negatives.append({'name': name, 'expected_diagnostics': all(fragment in stderr for fragment in fragments)})
    report.update(exact=exact, observations_per_domain=len(expected.splitlines()),
                  negative_gates=negatives,
                  producer_unchanged=sha(producer) == report['producer_sha256'],
                  inputs_unchanged=all(sha(Path(p)) == digest for p, digest in report['inputs'].items()),
                  original_generated_prefix_unchanged=main_rs.read_text().startswith(raw),
                  translator_number_probe='pending: boxed demand propagation, source adapters, null/Object/native-big-number contracts')
    passed = (exact and len(expected.splitlines()) == 19 and all(n['expected_diagnostics'] for n in negatives)
              and report['producer_unchanged'] and report['inputs_unchanged']
              and report['original_generated_prefix_unchanged'])
    report['status'] = 'passed' if passed else 'failed'
    save()
    if not passed:
        raise SystemExit(f'Number runtime gate failed; see {root}')
    print(f'Number reference {report["mode"]}: 19 exact JVM observations in each local/sync domain, two negative domain gates.')


if __name__ == '__main__':
    main()
