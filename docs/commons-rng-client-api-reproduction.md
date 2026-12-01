# Reproduce the pinned RNG client-api native evidence

Run from the translator repository. These are **instructions**, not a claim that setup, fetching or rebuilding was executed again while this guide was written. Preserve existing receipts and use fresh output directories. Run one heavy compilation/workflow at a time, wait for terminal guards and child reaping, and keep maintained sources fixed during each guarded run.

The target is only Commons RNG 1.6 client-api's eight production Java files at `618490cf3f072ddc327de90109fac04f404831cb`. Other RNG modules are not translation inputs. Build-time Java analysis and independent original-Java oracles are allowed; delivered programs run native Rust without JVM, JNI or Java subprocesses.

## 1. Pin and verify the source and tools

The checkout location below is the maintained registry's location. Create it only if absent; never reset an existing checkout to hide changes.

```bash
set -euo pipefail
export RNG_REPO="$(pwd -P)"
export RNG_CHECKOUT="$RNG_REPO/.tmp/commons-rng-1.6-src"
export RNG_JDK_HOME=/usr/lib/jvm/java-19-openjdk-amd64
export RNG_RUST_TOOLS=/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin
export RNG_CARGO_CACHE="$RNG_REPO/.tmp/commons-sweep/s41/a99-numbers-complete-execution-cache-C-preparation/cargo-home"

mkdir -p "$RNG_REPO/.tmp"
if [ ! -e "$RNG_CHECKOUT" ]; then
  git clone --depth 1 --branch rel/commons-rng-1.6 \
    https://github.com/apache/commons-rng.git "$RNG_CHECKOUT"
fi
unset JAVA_TOOL_OPTIONS JDK_JAVA_OPTIONS JDK_JAVAC_OPTIONS _JAVA_OPTIONS CLASSPATH LD_PRELOAD LD_AUDIT
python3 - <<'PY'
import os, re, subprocess
from pathlib import Path
checkout = Path(os.environ['RNG_CHECKOUT'])
pin = '618490cf3f072ddc327de90109fac04f404831cb'
source_root = 'commons-rng-client-api/src/main'
def git(*args):
    return subprocess.check_output(['git', '-C', str(checkout), *args])
assert git('rev-parse', 'HEAD').decode().strip() == pin
assert not git('status', '--porcelain', '--untracked-files=all')
expected = git('ls-tree', '-r', '--name-only', pin, source_root).decode().splitlines()
assert len(expected) == 8
assert any(p.endswith('/package-info.java') for p in expected)
assert all(p.startswith(source_root + '/java/') and p.endswith('.java') for p in expected)
paths = list((checkout / source_root).rglob('*'))
assert not any(p.is_symlink() for p in paths)
actual = sorted(str(p.relative_to(checkout)) for p in paths if p.is_file())
assert actual == sorted(expected)
for relative in expected:
    assert (checkout / relative).read_bytes() == git('show', pin + ':' + relative)
jdk = Path(os.environ['RNG_JDK_HOME'])
assert re.search(r'^JAVA_VERSION="19(?:[.+-][^"]*)?"$', (jdk / 'release').read_text(), re.M)
for name in ['java', 'javac']:
    assert (jdk / 'bin' / name).is_file()
for name in ['cargo', 'rustc']:
    tool = Path(os.environ['RNG_RUST_TOOLS']) / name
    assert tool.is_file() and tool.resolve().name != 'rustup'
    assert tool.read_bytes()[:4] == b'\x7fELF'
print('Verified clean RNG pin: exactly 8 unchanged Java files, including package-info; 0 resources')
PY
"$RNG_JDK_HOME/bin/java" -version
"$RNG_RUST_TOOLS/rustc" --version
"$RNG_RUST_TOOLS/cargo" --version
```

The normal verifier currently **hardcodes** the Rust tools directory above and the cache path ending in `a99-numbers-complete-execution-cache-C-preparation/cargo-home` (`scripts/verify-native-translator-contracts.py`, around line 1396). The historical name of that cache does not add Numbers to this corpus. Setting an arbitrary ambient `CARGO_HOME`, `CARGO` or `RUSTC` cannot override those verifier inputs. On another machine, provide the real tools at the maintained location or review a recipe change and build a new authenticated normal component; do not silently substitute rustup proxies or an old role pair.

## 2. Prepare locked build dependencies, then run offline

This is the only network dependency-preparation step besides cloning. Both lockfiles are required. The selected charset, text-case and date path crates/assets come from this repository; the module has zero external production Java dependencies.

```bash
mkdir -p "$RNG_CARGO_CACHE"
CARGO_HOME="$RNG_CARGO_CACHE" CARGO_NET_OFFLINE=false \
  RUSTC="$RNG_RUST_TOOLS/rustc" "$RNG_RUST_TOOLS/cargo" fetch --locked \
  --manifest-path "$RNG_REPO/Cargo.toml"
CARGO_HOME="$RNG_CARGO_CACHE" CARGO_NET_OFFLINE=false \
  RUSTC="$RNG_RUST_TOOLS/rustc" "$RNG_RUST_TOOLS/cargo" fetch --locked \
  --manifest-path "$RNG_REPO/runtime/java-math/Cargo.toml"
```

## 3. Build and verify a fresh normal producer

Keep at least the verifier's required 2 GiB reserve and use fresh, separate evidence/build paths. Do not edit sources or documentation while this command runs. Preserve the unrelated unverified array-erasure candidate; it is not part of this RNG cohort's acceptance.

```bash
export RNG_RUN_TAG="$(date -u +%Y%m%dT%H%M%SZ)"
export RNG_COMPONENT="/big/temp/java2rust-rng-reproduce-$RNG_RUN_TAG-component"
export RNG_BUILD_ROOT="/big/temp/java2rust-rng-reproduce-$RNG_RUN_TAG-build"
export RNG_PACKET_PREFIX="/big/temp/java2rust-rng-reproduce-$RNG_RUN_TAG"
export RNG_RECEIPTS="$RNG_REPO/.tmp/rng-reproduce-$RNG_RUN_TAG"
test -d /big/temp
test -w /big/temp
test ! -e "$RNG_COMPONENT"
test ! -e "$RNG_BUILD_ROOT"
mkdir "$RNG_RECEIPTS"
JAVA_HOME="$RNG_JDK_HOME" RUST_MIN_STACK=8388608 \
  python3 scripts/verify-native-translator-contracts.py \
  --cohort native-rng-stream-physical-slots \
  --out "$RNG_COMPONENT" --build-root "$RNG_BUILD_ROOT"
```

Proceed only after terminal `PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE`, equal final guards and all children reaped. This normal cohort has exactly 13 native hosts and 93 compiler selectors. It authenticates a normal CLI **and regular rlib**, not a libtest executable. A pass here is not full RNG delivery.

Derive hashes from that actual authenticated component, never an assumed repository `target/debug`:

```bash
python3 - <<'PY' > "$RNG_RECEIPTS/normal-producer.json"
import hashlib, json, os, sys
from pathlib import Path
repo = Path(os.environ['RNG_REPO'])
sys.path.insert(0, str(repo / 'scripts'))
from checkpoint_support import check_frozen_tree
from jvm_component_dep_info import recreate_proof
component = Path(os.environ['RNG_COMPONENT'])
load = lambda p: json.loads(p.read_bytes())
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
record = load(component / 'RESULT.json')
assert record['status'] == 'PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE'
assert record['cohort'] == 'native-rng-stream-physical-slots'
assert record['final_guards_equal'] is True and record['all_started_children_reaped'] is True
assert record['environment']['RUST_MIN_STACK'] == '8388608'
assert Path(record['environment']['CARGO_HOME']) == Path(os.environ['RNG_CARGO_CACHE'])
source = component / 'source'
check_frozen_tree(source, load(component / 'SOURCE-ROWS.json'))
roles = load(component / 'ROLES.json')
assert set(roles) == {'cli', 'regular-rlib'}
for name, role in roles.items():
    profile = role['cargo_artifact']['profile']
    assert profile['test'] is False and profile['opt_level'] == '1' and profile['debuginfo'] == 0
    assert sha(Path(role['path'])) == role['sha256']
proof = load(component / 'DEP-INFO-PROOF.json')
assert recreate_proof(proof, roles, component / 'build.stdout', source, proof['waived_roots'])
print(json.dumps({'component': str(component), 'component_result_sha256': sha(component / 'RESULT.json'),
                  'roles': {name: {'path': row['path'], 'sha256': row['sha256']}
                            for name, row in roles.items()}}, indent=2))
PY
export RNG_COMPONENT_SHA="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["component_result_sha256"])' "$RNG_RECEIPTS/normal-producer.json")"
export RNG_CLI_SHA="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["cli"]["sha256"])' "$RNG_RECEIPTS/normal-producer.json")"
export RNG_REGULAR_SHA="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["regular-rlib"]["sha256"])' "$RNG_RECEIPTS/normal-producer.json")"
```

The maintained sequencer additionally replays exact frozen host/unit commands, nonempty verdicts, real tool bytes, stack settings and lifecycle before launching any corpus packet.

## 4. Review the exact live-versus-producer recipe delta

A fresh build of an unchanged checkout normally gives `{}`. Even then the sequencer requires the exact receipt. If scripts/docs or explicitly allowed standalone recipes changed after producer freeze, prepare this **candidate**, preserving all compiled-input vetoes:

```bash
python3 - <<'PY' > "$RNG_RECEIPTS/recipe-delta.CANDIDATE.json"
import importlib.util, json, os, sys
from pathlib import Path
repo = Path(os.environ['RNG_REPO']); component = Path(os.environ['RNG_COMPONENT'])
sys.path.insert(0, str(repo / 'scripts'))
from checkpoint_support import source_paths, relative_rows
old = json.loads((component / 'SOURCE-ROWS.json').read_bytes())
live = relative_rows(repo, source_paths(repo))
proof = json.loads((component / 'DEP-INFO-PROOF.json').read_bytes())
source = component / 'source'; compiled = {}
for role in proof['roles'].values():
    for raw, digest in role['dependencies'].items():
        path = Path(raw)
        if path.is_relative_to(source):
            compiled[str(path.relative_to(source))] = digest
assert compiled and all(live.get(p) == digest for p, digest in compiled.items())
spec = importlib.util.spec_from_file_location('rng_baseline_recipe', repo / 'scripts/run-apache-commons-corpus.py')
recipe = importlib.util.module_from_spec(spec); spec.loader.exec_module(recipe)
delta = {p: {'producer': old.get(p), 'current': live.get(p)}
         for p in sorted(old.keys() | live.keys()) if old.get(p) != live.get(p)}
assert all(recipe.recipe_only_path(p, compiled) for p in delta)
print(json.dumps(delta, indent=2))
PY
```

Stop for independent review of the exact JSON and affected recipe semantics. This candidate generation is **not approval**. A compiled-input change requires a new normal build, not a delta waiver. After the reviewer supplies an approved receipt path and sealed SHA, set `RNG_REVIEWED_DELTA` and `RNG_REVIEWED_DELTA_SHA` to those exact values. Do not automatically rename a candidate or derive a purported review approval by hashing unreviewed content. If no changes exist, `{}` still needs its explicit recorded review.

## 5. Run all three complete worlds sequentially

The variables below must come from the actual normal authentication above and the independently approved recipe receipt. Each world contains all eight production files plus its fixed observer, compiles the entire generated crate, then compares independent original Java and native Rust execution. The order is stream, provider, scalar. Native commands use empty `PATH`, invalid `JAVA_HOME` and an 8 MiB Rust stack; original Java remains a separate oracle command.

```bash
: "${RNG_REVIEWED_DELTA:?Set the independently reviewed receipt path}"
: "${RNG_REVIEWED_DELTA_SHA:?Set its reviewer-supplied exact SHA256}"
python3 scripts/run_rng_client_api_delivery.py \
  --repo "$RNG_REPO" --component "$RNG_COMPONENT" \
  --expected-component-result-sha256 "$RNG_COMPONENT_SHA" \
  --expected-cli-sha256 "$RNG_CLI_SHA" --expected-regular-sha256 "$RNG_REGULAR_SHA" \
  --jdk-home "$RNG_JDK_HOME" --rust-tools "$RNG_RUST_TOOLS" \
  --approved-recipe-delta "$RNG_REVIEWED_DELTA" \
  --expected-recipe-delta-sha256 "$RNG_REVIEWED_DELTA_SHA" \
  --out-prefix "$RNG_PACKET_PREFIX"
```

Do not run another heavy compilation concurrently. Keep the driver's `RESULT.json`, every packet's receipts/manifests, actual role executables, frozen producer source/proofs, locked dependency cache and native outputs. The expected terminal driver status is `PASS_THREE_WORLD_DIAGNOSTIC_NOT_BODY_ADMISSION`, with guards equal and children reaped. It deliberately leaves `native_translation_accepted=false`.

## 6. Review bodies and replay explicit final admission

Prepare a new ledger bound to the **new** packets: all 118 production IDs in all three worlds; original-derived census; all observer/allocated implicit-constructor obligations; 26 behavior IDs and their exact current callgraph/assertion joins; finite counter dispositions; selected runtime/initialization/dependency/resource closure; and same-pair affected-contract preservation. Preserve verified Ranking `83dff11` with its separate complete matrix (207 rows), functional, random, boundary and two-argument-mode reentry packets; the RNG checker alone only requires two bounded affected Ranking tests. Do not transfer a prior producer's body approvals or count-based placeholder exclusions.

Only after an independent reviewer approves the exact complete current ledger, supplies its sealed SHA and records its contract limits, run:

```bash
: "${RNG_FINAL_REVIEW:?Set the independently approved current delivery-review JSON}"
: "${RNG_FINAL_REVIEW_SHA:?Set its reviewer-supplied exact SHA256}"
export RNG_FINAL_REPORT="/big/temp/java2rust-rng-reproduce-$RNG_RUN_TAG-final-review.json"
test ! -e "$RNG_FINAL_REPORT"
python3 scripts/verify_rng_client_api_delivery.py \
  --repo "$RNG_REPO" --review "$RNG_FINAL_REVIEW" \
  --expected-review-sha256 "$RNG_FINAL_REVIEW_SHA" --out "$RNG_FINAL_REPORT"
```

Never flip approval booleans automatically. A final PASS requires the reviewed semantic closure, not just successful compilation or one matching zero row. Commit coherent verified translator/tooling/docs changes, excluding scratch/build outputs, pinned Java and unrelated unverified candidates; retain exact proof locations/hashes in the handover.

The emitted interface ABI is specialized to the analysed AOT SOURCE callers and implementations. New Java callers or implementations require retranslation/replanning; these artifacts do not promise a stable public Rust ABI for unanalysed implementations or arbitrary runtime Java loading.

## Already observed results, separate from the setup above

These retained runs were observed and reviewed as current evidence; the commands in this guide were **not** executed fresh while drafting it:

- Normal component `/big/temp/java2rust-a1094-rng-source-local-native-r1`: 13 native hosts and 93 compiler contracts passed; RESULT SHA `644136ad5f72b6aecf7fb7566f2a2c8d74396fa5eb965dd96ec46a5e021b38eb`.
- Its actual normal CLI `/big/temp/java2rust-a1094-rng-source-local-native-build-r1/target/debug/new-java2rust`: SHA `0f3165253e244b97f481b6f5c567d8ff437ddba9e5e07b01190f2571b5f25fa6`; regular `libnew_java2rust.rlib` in the same directory: SHA `37ac2153de0583ad170e4d65bd60f630cf8524f94d5c01a05d1aa70add08758c`.
- Maintained three-world driver `/big/temp/java2rust-a1095-rng-driver`: all three full compile/parity packets passed with terminal guards/reaping; RESULT SHA `2aece218a8a11ce17dec8691471e3162227958197ae84d845655fdf159fd0aae`.
- Same-pair full five-mode Ranking preservation: `.tmp/a1095-ranking-five-mode-preservation.json`, SHA `454a923434902933f1076fe671fa58e22f66d41448a4a935b384faf8963f9be4`, including matrix207 and reentry `primitive`/`ranking` argv cases.

Current packet RESULT hashes (all have terminal guards equal and children reaped):

| World | Baseline SHA-256 | Parity SHA-256 |
| --- | --- | --- |
| Stream | `f5355c23aef1dba43b9a9ad5a7f141de92e530983487ad90a9a443c194e1745e` | `5fe5e1606f86db350ab35e0b1c0bed2fe04b08bc6727bf93624ef23380e1049b` |
| Provider | `5421711876b04c0dd32d33a5cb012e53ae42381e8574f1af67218f3b9a144c3c` | `779aa2580556a0ca74d10b68d25c86aaaf3eb0e069f25e526b86a4eb3a3760d4` |
| Scalar | `a2978636e9f2f2b572292e9665cf4b8f2f8ec0938d2f9ca2a9a577e7cec826ea` | `423179930c11c0dd892a5a7acd5fd288c1cb0f18b073627c56ca07b277c1860e` |

After the independent SOURCE/runtime/init/counter reviews were complete, the unchanged maintained final checker returned `PASS_EXPLICITLY_REVIEWED_RNG_CLIENT_API_DELIVERY`. The actual sealed [review](evidence/commons-rng-client-api-reviewed-delivery.json) has SHA-256 `43aa6b5479cd92d517f9134a02abdc0e735cad67fd0d5d763c4bf6ce62a0dd11`; the [result](evidence/commons-rng-client-api-delivery-result.json) has SHA-256 `ef88b6d5be66a388968ad1d8a48f125e56cce735f02c34d00f8ad8873e2fca97`. This is a separate explicit admission, not a promotion of the earlier diagnostic flags. See the [completion audit](commons-rng-client-api-completion-audit.md) and [handover](commons-rng-client-api-handover.md).
