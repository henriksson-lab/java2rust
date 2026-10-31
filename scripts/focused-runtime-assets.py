#!/usr/bin/env python3
"""Capture or verify a frozen producer's portable runtime assets for assembly."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(directory):
    files = {}
    for path in sorted(directory.rglob('*')):
        if path.is_symlink():
            raise ValueError(f'asset tree contains a symlink: {path}')
        if path.is_file():
            files[path.relative_to(directory).as_posix()] = sha(path)
    if not files:
        raise ValueError('empty runtime asset tree')
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('producer', type=Path)
    parser.add_argument('producer_sha256')
    parser.add_argument('kind')
    parser.add_argument('cache', type=Path)
    parser.add_argument('--copy-to', type=Path)
    args = parser.parse_args()
    if not re.fullmatch('[0-9a-f]{64}', args.producer_sha256) or not re.fullmatch('[a-z0-9-]+', args.kind):
        parser.error('runtime assets require known translation producer provenance')
    cache = args.cache.resolve()
    assets = cache / 'assets'
    metadata = cache / 'provenance.json'
    if cache.exists():
        record = json.loads(metadata.read_text())
        if (record.get('schema') != 1 or record.get('producer_sha256') != args.producer_sha256
                or record.get('kind') != args.kind or record.get('file_sha256') != inventory(assets)):
            raise ValueError(f'runtime asset snapshot provenance mismatch: {cache}')
    else:
        if sha(args.producer) != args.producer_sha256:
            raise ValueError('translation producer changed before runtime asset export')
        cache.parent.mkdir(parents=True, exist_ok=True)
        pending = Path(tempfile.mkdtemp(prefix=cache.name + '.pending.', dir=cache.parent))
        destination = pending / 'assets'
        result = subprocess.run([str(args.producer.resolve()), 'emit-runtime-assets', args.kind, str(destination)],
                                capture_output=True, text=True, check=True)
        if sha(args.producer) != args.producer_sha256:
            raise ValueError('translation producer changed during runtime asset export')
        files = inventory(destination)
        records = [line.split('\t') for line in result.stdout.splitlines()]
        if not records or len(records[0]) != 3 or records[0][0] != 'cargo-package':
            raise ValueError('producer did not export a Cargo package descriptor')
        declared = {}
        for row in records[1:]:
            if len(row) != 3 or row[0] != 'asset' or row[1] in declared:
                raise ValueError('invalid producer asset descriptor')
            declared[row[1]] = int(row[2])
        if set(declared) != set(files) or any((destination / name).stat().st_size != size for name, size in declared.items()):
            raise ValueError('producer asset descriptor differs from exported tree')
        record = {'schema': 1, 'producer_sha256': args.producer_sha256, 'kind': args.kind,
                  'cargo_package': records[0][1], 'cargo_path': records[0][2], 'file_sha256': files}
        (pending / 'provenance.json').write_text(json.dumps(record, indent=2, sort_keys=True) + '\n')
        pending.rename(cache)
    if args.copy_to:
        destination = args.copy_to.resolve()
        if args.copy_to.is_symlink():
            raise ValueError('runtime asset destination is a symlink')
        if destination.exists():
            if inventory(destination) != record['file_sha256']:
                raise ValueError(f'assembled runtime assets differ from producer snapshot: {destination}')
        else:
            shutil.copytree(assets, destination)
        print(destination)
    else:
        print(assets)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f'runtime asset capture/verification failed: {error}', file=sys.stderr)
        if isinstance(error, subprocess.CalledProcessError) and error.stderr:
            print(error.stderr, file=sys.stderr)
        sys.exit(1)
