#!/usr/bin/env python3
"""Compare actual emitted native Pattern/Matcher operations with the original JVM.

This gate covers native Pattern/Matcher only. Its explicit deferred tags remain required
by the complete Pattern/String/source-protocol acceptance gates.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess


DEFERRED = {
    'no-match-identity',
}


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def rows(output):
    result = {}
    for line in output.splitlines():
        tag, separator, _ = line.partition('=')
        if not separator or tag in result:
            raise ValueError(f'malformed or duplicate observation: {line!r}')
        result[tag] = line
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--translator', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path,
                        help='fresh evidence directory; must not already exist')
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    binary = args.translator.resolve()
    root = args.out.resolve()
    root.mkdir(parents=True)
    classes = root / 'classes'
    classes.mkdir()
    java = repo / 'tests/corpus/commons-sweep/RegexObjectOracle.java'
    caller = repo / 'tests/corpus/commons-sweep/regex-matcher-oracle.rs'
    inputs = [java, caller, Path(__file__).resolve(),
              repo / 'src/java_sequence_access.rs', repo / 'src/java_regex_pattern.rs', repo / 'src/java_regex_matcher.rs', repo / 'src/java_regex_runtime.rs',
              repo / 'src/stdlib.rs']
    report = {
        'scope': 'Actual emitted native Pattern/Matcher only; complete String/source gates remain pending.',
        'producer_sha256': sha(binary),
        'inputs': {str(path): sha(path) for path in inputs},
        'steps': [],
        'full_object_gate': 'pending',
    }

    def save():
        (root / 'results.json').write_text(json.dumps(report, indent=2) + '\n')

    def run(label, command, env=None):
        command = list(map(str, command))
        process = subprocess.run(command, capture_output=True, text=True, env=env)
        (root / (label + '.stdout')).write_text(process.stdout)
        (root / (label + '.stderr')).write_text(process.stderr)
        report['steps'].append({'name': label, 'command': command,
                                'exit_code': process.returncode})
        save()
        if process.returncode:
            raise RuntimeError(f'{label} failed; see {root / (label + ".stderr")}')
        return process.stdout

    run('javac', ['javac', '-d', classes, java])
    expected = run('java', ['java', '-cp', classes, 'RegexObjectOracle'])
    source = root / 'RegexMatcherInventory.java'
    source.write_text('import java.util.regex.Pattern; class RegexMatcherInventory { Pattern value; }\n')
    raw = run('translation', [binary, source])
    (root / 'generated.rs').write_text(raw)
    (root / 'src').mkdir()
    generated = root / 'src/main.rs'
    generated.write_text(raw + '\n' + caller.read_text())
    (root / 'Cargo.toml').write_text(
        '[package]\nname="native-matcher-oracle"\nversion="0.0.0"\nedition="2021"\n[workspace]\n')
    env = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_TARGET_DIR=str(root / 'target'))
    actual = run('cargo', ['cargo', 'run', '--offline', '--quiet', '--manifest-path', root / 'Cargo.toml'], env)
    expected_rows, actual_rows = rows(expected), rows(actual)
    required = set(expected_rows) - DEFERRED
    report.update(
        matcher_observations=len(actual_rows),
        deferred_original_tags=sorted(DEFERRED),
        observation_tags_complete=set(actual_rows) == required and DEFERRED <= set(expected_rows),
        generated_output_is_unmodified_prefix=generated.read_text().startswith(raw),
        input_hashes_unchanged=all(sha(path) == digest for path, digest in report['inputs'].items()),
        producer_unchanged=sha(binary) == report['producer_sha256'],
    )
    wanted = '\n'.join(expected_rows[tag] for tag in actual_rows if tag in expected_rows) + '\n'
    (root / 'matcher-java.stdout').write_text(wanted)
    report['matcher_byte_identical'] = wanted == actual
    save()
    if wanted != actual:
        (root / 'matcher.diff').write_text(''.join(difflib.unified_diff(
            wanted.splitlines(True), actual.splitlines(True), fromfile='Java', tofile='Rust')))
    gates = ['observation_tags_complete', 'generated_output_is_unmodified_prefix',
             'input_hashes_unchanged', 'producer_unchanged', 'matcher_byte_identical']
    if not all(report[gate] for gate in gates):
        raise SystemExit(f'Matcher comparison failed; see {root / "results.json"}')
    print(f'Native Pattern/Matcher: {len(actual_rows)} exact JVM observations; full String/source gates pending.')


if __name__ == '__main__':
    main()
