#!/usr/bin/env bash
# Fresh complete Field/Core/Fraction translation and independent JVM differential gate.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_root="${FIELD_GATE_ROOT:-$repo_root/.tmp/commons-numbers-field-gate}"
mkdir -p "$out_root"
out="$(mktemp -d "$out_root/run.XXXXXX")"
printf '%s\n' "$out" > "$out_root/latest-run.txt"
trap 'echo "artifacts: $out" >&2' EXIT
FIELD_JAVA_OUT="$out/java" \
  bash "$repo_root/scripts/run-commons-numbers-1.3-field-contracts-java-oracle.sh" \
    > "$out/java-driver.log" 2>&1
NUMBERS_EXTRA_SOURCE="$repo_root/tests/real_world/commons_numbers_field_1_3/FieldContractsOracle.java" \
NUMBERS_STAGING_ROOT="$out/staged" NUMBERS_TRANSLATION_ROOT="$out/translation" \
  bash "$repo_root/scripts/run-commons-numbers-1.3-field.sh" --skip-resolver-bench \
    > "$out/translation-driver.log" 2>&1
summary="$out/translation/summary.tsv"
require_metric() {
  local actual
  actual="$(awk -F '\t' -v key="$1" '$1 == key { print $2 }' "$summary")"
  [[ "$actual" == "$2" ]] || { echo "$1: expected $2, got $actual" >&2; exit 1; }
}
require_metric files 26
for metric in translate_failed_files parse_failures unsupported_statements unsupported_members \
  unsupported_expressions stubbed_constants invalid_pattern_files noop_facade_call_sites cargo_check_errors; do
  require_metric "$metric" 0
done
require_metric cargo_check ok
crate="$out/translation/generated-crate"
mkdir -p "$crate/examples"
cat > "$crate/examples/field_contracts.rs" <<'RUST'
fn main() {
    new_java2rust_focused_output::FieldContractsOracle::main(&[]).unwrap();
}
RUST
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/.tmp/focused-cargo-target}" \
  cargo run --quiet --offline --manifest-path "$crate/Cargo.toml" \
    --example field_contracts > "$out/rust.out" 2> "$out/rust.stderr.log"
diff -u "$out/java/output.txt" "$out/rust.out"
python3 - "$repo_root" "$out" <<'PY'
import csv, hashlib, json, pathlib, sys
repo, out = map(pathlib.Path, sys.argv[1:])
source = pathlib.Path(__import__('os').environ.get('NUMBERS_SOURCE_ROOT', str(repo / '.tmp/commons-numbers-1.3-src')))
summary = dict(csv.reader((out / 'translation/summary.tsv').open(), delimiter='\t'))
producer = pathlib.Path(summary['translation_producer_binary'])
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(producer) == summary['translation_producer_sha256']
original = json.loads((out / 'java/provenance.json').read_text())
paths = []
for path, expected in original.items():
    path = pathlib.Path(path)
    relative = path.relative_to(source) if path.is_relative_to(source) else pathlib.Path('acceptance') / path.name
    staged = out / 'staged' / relative
    assert sha(path) == expected == sha(staged), path
    paths.extend([path, staged])
assert len(original) == 26
paths += [producer, out / 'translation/summary.tsv', out / 'translation/batch-manifest.tsv',
          out / 'java/output.txt', out / 'rust.out']
paths += sorted((out / 'translation/generated-crate').rglob('*.rs'))
paths += sorted((out / 'translation/generated-raw-before-support-strip').rglob('*.rs'))
(out / 'acceptance-sha256.json').write_text(json.dumps({str(p): sha(p) for p in paths}, indent=2) + '\n')
print(f'Commons Numbers Field: all 25 production files + client compile; {len((out / "rust.out").read_text().splitlines())} JVM observations match exactly')
PY
