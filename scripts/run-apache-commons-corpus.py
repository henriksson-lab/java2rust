#!/usr/bin/env python3
"""Run a complete, pinned, audited corpus closure through the standard pipeline."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

REPO = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('corpus')
    parser.add_argument('--out', type=Path, required=True, help='New evidence root; must not exist')
    parser.add_argument('--jobs', type=int, default=2)
    parser.add_argument('--extra-source', type=Path, action='append', default=[])
    args = parser.parse_args()
    registry = REPO / 'scripts/corpus-sweep-candidates.json'
    entries = json.loads(registry.read_text())
    candidates = entries['first_sweep'] + entries['later_gathered']
    row = next((row for row in candidates if row['id'] == args.corpus), None)
    if row is None:
        parser.error('Unknown Commons corpus')
    if 'closure_files' not in row:
        parser.error('Dependency closure must be audited and recorded before running this corpus')
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    (out / 'staged').mkdir()
    originals = {}
    resources = {}
    source_paths = []
    for component in [row, *row.get('dependencies', [])]:
        checkout = REPO / component['checkout']
        commit = subprocess.check_output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], text=True).strip()
        assert commit == component['commit'], (commit, component['commit'])
        assert not subprocess.check_output(['git', '-C', str(checkout), 'status', '--porcelain']), checkout
        prefix = Path() if component is row else Path('dependencies') / component['id']
        for root in component['source_roots']:
            for source in sorted((checkout / root).rglob('*')):
                if not source.is_file():
                    continue
                relative = prefix / source.relative_to(checkout)
                target = out / 'staged' / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
                assert sha(source) == sha(target)
                if source.suffix == '.java':
                    originals[str(relative)] = {'path': str(source), 'sha256': sha(source)}
                    source_paths.append(str(source))
            resource_root = checkout / root.replace('/java', '/resources')
            if resource_root.is_dir():
                for source in sorted(resource_root.rglob('*')):
                    if source.is_file():
                        relative = prefix / source.relative_to(checkout)
                        resources[str(relative)] = {'path': str(source), 'sha256': sha(source)}
                        target = out / 'resources' / relative
                        target.parent.mkdir(parents=True, exist_ok=True)
                        shutil.copy2(source, target)
    assert len(originals) == row['closure_files'], len(originals)
    if 'resource_files' in row:
        assert len(resources) == row['resource_files'], len(resources)
    extensions = {}
    for source in args.extra_source:
        source = source.resolve()
        assert source.is_file() and source.suffix == '.java', source
        target = out / 'staged/acceptance' / source.name
        target.parent.mkdir(parents=True, exist_ok=True)
        assert not target.exists(), target
        shutil.copy2(source, target)
        extensions[str(target.relative_to(out / 'staged'))] = {'path': str(source), 'sha256': sha(source)}
        source_paths.append(str(source))
    javac = ['javac', '-encoding', row.get('source_encoding', 'UTF-8'), '-d', str(out / 'java-classes'), *source_paths]
    with (out / 'javac.log').open('w') as stream:
        result = subprocess.run(javac, stdout=stream, stderr=subprocess.STDOUT)
    assert result.returncode == 0, out / 'javac.log'
    (out / 'input-provenance.json').write_text(json.dumps({
        'corpus': row, 'registry_sha256': sha(registry), 'runner_sha256': sha(Path(__file__)),
        'sources': originals, 'resources': resources, 'extensions': extensions,
        'javac_exit': result.returncode,
    }, indent=2) + '\n')
    command = ['bash', str(REPO / 'scripts/translate-focused-package.sh'),
               '--primary', str(out / 'staged'), '--out', str(out / 'translation'),
               '--jobs', str(args.jobs), '--skip-resolver-bench', '--offline-cargo',
               '--external-pack-manifest', str(REPO / 'runtime/java-math/manifests/big-integer.facts')]
    if 'source_encoding' in row:
        command += ['--source-encoding', row['source_encoding']]
    (out / 'translation-command.json').write_text(json.dumps(command, indent=2) + '\n')
    with (out / 'translation-driver.log').open('w') as stream:
        result = subprocess.run(command, cwd=REPO, stdout=stream, stderr=subprocess.STDOUT)
    for relative, record in {**originals, **extensions}.items():
        assert sha(Path(record['path'])) == record['sha256'] == sha(out / 'staged' / relative)
    for relative, record in resources.items():
        assert sha(Path(record['path'])) == record['sha256'] == sha(out / 'resources' / relative)
    print(f'{args.corpus}: pipeline exit {result.returncode}; artifacts: {out}', flush=True)
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(main())
