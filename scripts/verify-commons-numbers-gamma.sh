#!/usr/bin/env bash
# Complete pinned Gamma/Core/Fraction + translated Java client; no implementation repairs.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="${GAMMA_GATE_ROOT:-$repo_root/.tmp/commons-numbers-gamma-gate}"
mkdir -p "$root"
out="$(mktemp -d "$root/run.XXXXXX")"
printf '%s\n' "$out" > "$root/latest-run.txt"
trap 'echo "artifacts: $out" >&2' EXIT
python3 "$repo_root/scripts/run-apache-commons-corpus.py" numbers-gamma-1.3 \
  --out "$out/corpus" --jobs "${JOBS:-2}" \
  --extra-source "$repo_root/tests/corpus/numbers/gamma-acceptance/GammaContractsOracle.java" \
  > "$out/driver.log" 2>&1
summary="$out/corpus/translation/summary.tsv"
require_metric() {
  local actual
  actual="$(awk -F '\t' -v key="$1" '$1 == key { print $2 }' "$summary")"
  [[ "$actual" == "$2" ]] || { echo "$1: expected $2, got $actual" >&2; exit 1; }
}
require_metric files 48
for metric in translate_failed_files parse_failures unsupported_statements unsupported_members \
  unsupported_expressions stubbed_constants invalid_pattern_files noop_facade_call_sites cargo_check_errors; do
  require_metric "$metric" 0
done
require_metric cargo_check ok
java -Xmx256m -cp "$out/corpus/java-classes" \
  org.apache.commons.numbers.gamma.GammaContractsOracle > "$out/java.out"
expected_rows=361
[[ "$(wc -l < "$out/java.out")" -eq "$expected_rows" ]] || { echo "Gamma original observation count: expected $expected_rows" >&2; exit 1; }
crate="$out/corpus/translation/generated-crate"
mkdir -p "$crate/examples"
cat > "$crate/examples/gamma_contracts.rs" <<'RUST'
fn main() {
    new_java2rust_focused_output::GammaContractsOracle::main(&[]).unwrap();
}
RUST
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/.tmp/focused-cargo-target}" \
  cargo run --quiet --offline --manifest-path "$crate/Cargo.toml" \
    --example gamma_contracts > "$out/rust.out" 2> "$out/rust.stderr.log"
[[ "$(wc -l < "$out/rust.out")" -eq "$expected_rows" ]] || { echo "Gamma Rust observation count: expected $expected_rows" >&2; exit 1; }
diff -u "$out/java.out" "$out/rust.out" > "$out/diff.txt"
printf 'Gamma: complete 47-file production closure compiles; %s original JVM observations match exactly\n' "$(wc -l < "$out/java.out")"
