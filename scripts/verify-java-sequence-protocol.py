#!/usr/bin/env python3
"""Compare checked local/sync sequence providers with original JVM callbacks.

This exercises the emitted runtime with real implementing callers, not translated
source adapters. Source emission and allocation-domain propagation remain gates.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--translator', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    root = args.out.resolve()
    root.mkdir(parents=True)
    binary = args.translator.resolve()
    oracle = repo / 'tests/corpus/commons-sweep/RegexSequenceProtocolOracle.java'
    caller = repo / 'tests/corpus/commons-sweep/regex-sequence-protocol-oracle.rs'
    files = [oracle, caller, Path(__file__).resolve(), repo / 'src/stdlib.rs',
             repo / 'src/java_sequence_access.rs', repo / 'src/java_regex_matcher.rs',
             repo / 'src/java_regex_pattern.rs', repo / 'src/java_regex_runtime.rs']
    report = {'scope': __doc__, 'producer_sha256': sha(binary),
              'inputs': {str(path): sha(path) for path in files}, 'steps': []}

    def save():
        (root / 'results.json').write_text(json.dumps(report, indent=2) + '\n')

    def run(name, command, *, env=None, failure=False):
        process = subprocess.run(list(map(str, command)), capture_output=True, text=True, env=env, timeout=180)
        (root / (name + '.stdout')).write_text(process.stdout)
        (root / (name + '.stderr')).write_text(process.stderr)
        report['steps'].append({'name': name, 'command': list(map(str, command)),
                                'exit_code': process.returncode, 'expected_failure': failure})
        save()
        if (process.returncode != 0) != failure:
            raise RuntimeError(f'{name}: unexpected exit {process.returncode}; see {root}')
        return process.stdout, process.stderr

    classes = root / 'classes'
    classes.mkdir()
    run('javac', ['javac', '-d', classes, oracle])
    expected, _ = run('java', ['java', '-cp', classes, 'RegexSequenceProtocolOracle'])
    source = root / 'CheckedSequenceInventory.java'
    source.write_text('import java.util.regex.Pattern; class CheckedSequenceInventory { Pattern pattern; }\n')
    raw, _ = run('translation', [binary, source])
    (root / 'generated.rs').write_text(raw)
    (root / 'src').mkdir()
    generated = root / 'src/main.rs'
    generated.write_text(raw + '\n' + caller.read_text())
    (root / 'Cargo.toml').write_text(
        '[package]\nname="checked-sequence-oracle"\nversion="0.0.0"\nedition="2021"\n[workspace]\n')
    env = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_TARGET_DIR=str(root / 'target'))
    comparisons = []
    for domain in ['local', 'sync']:
        actual, _ = run(domain, ['cargo', 'run', '--quiet', '--offline', '--manifest-path', root / 'Cargo.toml', '--', domain], env=env)
        comparisons.append({'domain': domain, 'observations': len(actual.splitlines()), 'byte_identical': actual == expected})
        if actual != expected:
            (root / (domain + '.diff')).write_text(''.join(difflib.unified_diff(
                expected.splitlines(True), actual.splitlines(True), fromfile='JVM', tofile=domain)))
    negative = []
    for name, bounds, types, diagnostic in [
        ('local-thread', 'Send + Sync', ['JavaLocalCharSequence', 'JavaLocalMatcher'], ['Rc<', 'cannot be sent', 'cannot be shared']),
        ('checked-text', 'JavaTextView + JavaAppendValue', ['JavaLocalCharSequence', 'JavaSyncCharSequence'], ['JavaTextView', 'JavaAppendValue']),
    ]:
        probe = root / (name + '.rs')
        probe.write_text(raw + '\nfn require<T: ' + bounds + '>() {}\nfn main() {' +
                         ''.join('require::<'+ty+'>();' for ty in types) + '}\n')
        _, stderr = run(name, ['rustc', '--edition=2021', probe, '-o', root / name], failure=True)
        negative.append({'name': name, 'expected_diagnostics_present': all(text in stderr for text in diagnostic)})
    probe = root / 'local-upgrade.rs'
    probe.write_text(raw + '\nfn main() { let local = JavaLocalCharSequence::default(); let _: JavaSyncCharSequence = local.into(); }\n')
    _, stderr = run('local-upgrade', ['rustc', '--edition=2021', probe, '-o', root / 'local-upgrade'], failure=True)
    negative.append({'name': 'local-upgrade', 'expected_diagnostics_present': all(
        text in stderr for text in ['From<', 'JavaLocalSequenceSource', 'JavaSyncSequenceSource'])})
    report.update(comparisons=comparisons, negative_gates=negative,
                  generated_output_is_unmodified_prefix=generated.read_text().startswith(raw),
                  input_hashes_unchanged=all(sha(path) == digest for path, digest in report['inputs'].items()),
                  producer_unchanged=sha(binary) == report['producer_sha256'],
                  translated_source_adapter_gate='pending')
    save()
    if not (all(row['byte_identical'] for row in comparisons)
            and all(row['expected_diagnostics_present'] for row in negative)
            and report['generated_output_is_unmodified_prefix']
            and report['input_hashes_unchanged'] and report['producer_unchanged']):
        raise SystemExit(f'Checked sequence protocol gate failed; see {root}')
    print(f'Checked sequence protocol: {len(expected.splitlines())} exact JVM observations in each local/sync domain; source adapters pending.')


if __name__ == '__main__':
    main()
