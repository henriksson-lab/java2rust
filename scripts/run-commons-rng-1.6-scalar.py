#!/usr/bin/env python3
"""Verify all scalar RNG1.6 defaults against the complete pinned original API.

This is a scalar-family gate. Stream, jump, split and restoration acceptance
requires the separate full-component gates.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import time

CALLER_SHA = '8187395a0309a24839f0298e3a57bee710cb789a2f432c091d308889472be040'
PIN = '618490cf3f072ddc327de90109fac04f404831cb'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_inventory(tree):
    current = {}
    for directory, folders, files in os.walk(tree):
        folders[:] = [name for name in folders
                      if name not in {'.git', '.tmp', 'target', '__pycache__'}]
        for name in files:
            path = Path(directory) / name
            if path.is_file():
                current[str(path.relative_to(tree))] = {
                    'sha256': digest(path), 'mode': stat.S_IMODE(path.stat().st_mode)}
    return current


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument('--producer-metadata', type=Path, required=True)
    parser.add_argument('--caller', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--jobs', type=int, default=1)
    parser.add_argument('--cargo-home', type=Path)
    args = parser.parse_args()
    repo = args.repo.resolve()
    caller = (args.caller or repo / 'tests/corpus/rng16/RngScalarDefaultsProbe.java').resolve()
    assert digest(caller) == CALLER_SHA, 'The independent Java caller must remain unchanged'
    metadata = args.producer_metadata.resolve()
    producer_info = json.loads(metadata.read_text())
    producer = Path(producer_info['path']).resolve()
    profile = producer_info.get('profile') or producer_info.get('artifact', {}).get('profile') or producer_info.get('actual_cargo_artifact', {}).get('profile')
    assert profile and not profile['test'] and profile['opt_level'] in ('0', '1')
    producer_sha = producer_info['sha256']
    assert digest(producer) == producer_sha
    metadata_sha = digest(metadata)
    registry = repo / 'scripts/corpus-sweep-candidates.json'
    row = next(r for r in json.loads(registry.read_text())['first_sweep']
               if r['id'] == 'commons-rng-client-api-1.6')
    assert row['commit'] == PIN and row['closure_files'] == 8
    checkout = repo / row['checkout']
    root = checkout / row['source_roots'][0]
    tracked = subprocess.check_output(
        ['git', '-C', str(checkout), 'ls-tree', '-r', '--name-only', PIN, '--', row['source_roots'][0]],
        text=True).splitlines()
    names = sorted(n for n in tracked if n.endswith('.java'))
    assert len(names) == 8
    assert {str(p.relative_to(checkout)) for p in root.rglob('*.java')} == set(names)
    sources = [checkout / n for n in names]
    for name, source in zip(names, sources):
        original = subprocess.check_output(['git', '-C', str(checkout), 'show', PIN + ':' + name])
        assert original == source.read_bytes()
        assert original.decode('UTF-8').encode('UTF-8') == original
    poms = [checkout / 'pom.xml', checkout / 'commons-rng-client-api/pom.xml']
    for pom in poms:
        relative = str(pom.relative_to(checkout))
        assert subprocess.check_output(['git', '-C', str(checkout), 'show', PIN + ':' + relative]) == pom.read_bytes()
    protected = sources + [caller, metadata, registry, repo / 'scripts/run-apache-commons-corpus.py', Path(__file__).resolve(), *poms]
    inventory = {str(p): {'sha256': digest(p), 'mode': stat.S_IMODE(p.stat().st_mode)} for p in protected}
    source_manifest = producer_info.get('source_manifest') or producer_info.get('manifest')
    source_root = producer_info.get('source_root') or producer_info.get('source')
    assert bool(source_manifest) == bool(source_root), 'Source manifest and root must be supplied together'
    manifest = json.loads(Path(source_manifest).read_text()) if source_manifest else None
    manifest_sha = digest(Path(source_manifest)) if manifest is not None else None
    execution_inputs = source_inventory(repo)

    def inspect_guard():
        errors = [name for name, entry in inventory.items()
                  if not Path(name).is_file() or digest(Path(name)) != entry['sha256']
                  or stat.S_IMODE(Path(name).stat().st_mode) != entry['mode']]
        if not producer.is_file() or not metadata.is_file() or digest(producer) != producer_sha or digest(metadata) != metadata_sha:
            errors.append('producer/metadata')
        if subprocess.check_output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], text=True).strip() != PIN:
            errors.append('pin HEAD')
        if subprocess.check_output(['git', '-C', str(checkout), 'status', '--porcelain']):
            errors.append('pin cleanliness')
        if manifest is not None:
            if not Path(source_manifest).is_file() or digest(Path(source_manifest)) != manifest_sha:
                errors.append('producer source manifest')
            tree = Path(source_root)
            if source_inventory(tree) != manifest:
                errors.append('producer source SHA/modes/census')
        if source_inventory(repo) != execution_inputs:
            errors.append('execution repository SHA/modes/census')
        return errors

    def guard():
        # Guard failures must survive in the report even if a protected file or
        # checkout disappears while a child command is running.
        try:
            return inspect_guard()
        except (OSError, subprocess.CalledProcessError, ValueError) as error:
            return ['guard inspection failed: ' + str(error)]

    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    env = os.environ.copy()
    for key in list(env):
        if key.startswith('JAVA2RUST_ORIGINAL_ANALYSIS_'):
            env.pop(key)
    if args.cargo_home:
        env['CARGO_HOME'] = str(args.cargo_home.resolve())
    env.setdefault('RUST_MIN_STACK', '8388608')
    env.update(NEW_JAVA2RUST_BIN=str(producer),
               NEW_JAVA2RUST_BUILD_PROFILE='observed-normal-opt' + profile['opt_level'] + '-testfalse',
               CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0',
               CARGO_BUILD_JOBS=str(args.jobs), CARGO_PROFILE_DEV_DEBUG='0', CARGO_PROFILE_TEST_DEBUG='0',
               CARGO_TARGET_DIR=str(out / 'target'), PYTHONDONTWRITEBYTECODE='1')
    report = {'status': 'running', 'started': time.time(), 'family': 'scalar only',
              'corpus_acceptance': False, 'producer_metadata': producer_info,
              'protected': inventory, 'execution_inputs': execution_inputs,
              'steps': [], 'guard_before': guard()}

    def save():
        (out / 'results.json').write_text(json.dumps(report, indent=2) + '\n')

    def run(name, command):
        assert not guard()
        with (out / (name + '.stdout')).open('wb') as stdout, (out / (name + '.stderr')).open('wb') as stderr:
            result = subprocess.run(command, cwd=repo, env=env, stdout=stdout, stderr=stderr)
        after = guard()
        report['steps'].append({'name': name, 'command': command, 'exit': result.returncode,
                                'guard_after': after})
        save()
        if after:
            raise RuntimeError('Protected inputs changed after ' + name + ': ' + str(after))
        return result.returncode

    save()
    code = 1
    try:
        assert not report['guard_before']
        (out / 'empty').mkdir()
        (out / 'classes').mkdir()
        code = run('javac', ['javac', '-proc:none', '-encoding', 'UTF-8', '--class-path', str(out / 'empty'),
                            '--source-path', str(out / 'empty'), '-d', str(out / 'classes'),
                            *map(str, sources), str(caller)])
        if code == 0:
            for index in (1, 2):
                code = run('jvm-' + str(index), ['java', '-cp', str(out / 'classes'), 'RngScalarDefaultsProbe'])
                if code:
                    break
        if code == 0:
            expected = (out / 'jvm-1.stdout').read_bytes()
            assert expected == (out / 'jvm-2.stdout').read_bytes() and len(expected.splitlines()) == 187
            code = run('translation', ['python3', str(repo / 'scripts/run-apache-commons-corpus.py'),
                                      row['id'], '--out', str(out / 'corpus'), '--jobs', str(args.jobs),
                                      '--extra-source', str(caller)])
        if code == 0:
            pipeline = out / 'corpus/translation'
            summary = dict(line.split('\t', 1) for line in (pipeline / 'summary.tsv').read_text().splitlines())
            for key in ('translate_failed_files', 'parse_failures', 'unsupported_statements', 'unsupported_members',
                        'unsupported_expressions', 'stubbed_constants', 'invalid_pattern_files', 'cargo_check_errors'):
                assert summary[key] == '0', (key, summary[key])
            assert summary['noop_facade_call_sites'] == '0'
            assert summary['cargo_type_errors_valid'] == '1'
            assert summary['files'] == '9' and summary['cargo_check'] == 'ok'
            assert summary['translation_producer_sha256'] == producer_sha
            provenance = json.loads((out / 'corpus/input-provenance.json').read_text())
            assert len(provenance['sources']) == 8 and len(provenance['extensions']) == 1
            thin = out / 'observer'
            (thin / 'src').mkdir(parents=True)
            (thin / 'Cargo.toml').write_text('[package]\nname="rng16-scalar-observer"\nversion="0.0.0"\nedition="2024"\n'
                '[dependencies]\ntranslated={package="new-java2rust-focused-output",path='
                + json.dumps(str(pipeline / 'generated-crate')) + '}\n')
            (thin / 'src/main.rs').write_text('fn main() { translated::RngScalarDefaultsProbe::main(&[]).unwrap(); }\n')
            code = run('rust', ['cargo', 'run', '--quiet', '--offline', '--manifest-path', str(thin / 'Cargo.toml')])
            observed = (out / 'rust.stdout').read_bytes()
            report['java_rows'] = len(expected.splitlines())
            report['rust_rows'] = len(observed.splitlines())
            report['byte_equal'] = observed == expected
            if not report['byte_equal']:
                code = code or 1
    except Exception as error:
        report['failure'] = str(error)
        code = code or 1
    finally:
        final_guard = guard()
        code = code or int(bool(final_guard))
        report.update(status='terminal', exit=code, guard_after=final_guard, ended=time.time())
        save()
    return code


if __name__ == '__main__':
    raise SystemExit(main())
