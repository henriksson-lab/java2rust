#!/usr/bin/env bash
# Independent Java reference for the complete Field operation client.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checkout="${NUMBERS_SOURCE_ROOT:-$repo_root/.tmp/commons-numbers-1.3-src}"
output="${FIELD_JAVA_OUT:-$repo_root/.tmp/field-continuation/contracts-java-oracle}"
bash "$repo_root/scripts/prepare-commons-numbers-1.3.sh" > /dev/null
python3 - "$repo_root" "$checkout" "$output" <<'PY'
import hashlib, json, pathlib, subprocess, sys
repo, checkout, output = map(pathlib.Path, sys.argv[1:])
manifest = (repo / 'scripts/focus-sets/commons-numbers-1.3-all.txt').read_text().splitlines()
paths = []
for module, count in [('core', 11), ('fraction', 6), ('field', 8)]:
    prefix = f'commons-numbers-{module}/src/main/java/'
    selected = sorted(path for path in manifest if path.startswith(prefix))
    actual = sorted(str(path.relative_to(checkout)) for path in (checkout / prefix).rglob('*.java'))
    assert selected == actual and len(selected) == count, (module, selected, actual)
    paths.extend(checkout / path for path in selected)
probe = repo / 'tests/real_world/commons_numbers_field_1_3/FieldContractsOracle.java'
classes = output / 'classes'
classes.mkdir(parents=True, exist_ok=True)
subprocess.run(['javac', '-d', str(classes), *map(str, paths), str(probe)], check=True)
with (output / 'output.txt').open('w') as stream:
    subprocess.run(['java', '-Xmx256m', '-cp', str(classes), 'FieldContractsOracle'], stdout=stream, check=True)
provenance = {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths + [probe]}
(output / 'provenance.json').write_text(json.dumps(provenance, indent=2) + '\n')
sys.stdout.write((output / 'output.txt').read_text())
PY
