# Reproducing the BinaryCodec native slice

This reproduces the exact nine-file slice, not whole Commons Codec. Use JDK19, the recorded Rust toolchain, an offline-populated Cargo cache and fresh evidence/build directories. Large outputs belong under `/big/temp`. Keep at least 2 GiB free on the repository filesystem and the runner's additional output reserve. Run builds serially.

The registry entry `commons-codec-binary-1.17.1` selects nine exact files at Commons Codec commit `965109705c5236b05011e1c45f47d991abfa521e`, with no resources/extra facts. Its checkout is `.tmp/corpus-sweep-candidates/commons-codec-1.17.1`. Provision that exact Git checkout separately if absent; the runner verifies every selected blob against the pin and refuses dirty selected inputs, symlinks or incomplete census. Do not copy corrected Java into it.

From the repository root, create a fresh authenticated producer checkpoint:

```bash
JAVA_HOME=/usr/lib/jvm/java-19-openjdk-amd64 \
RUST_MIN_STACK=8388608 PYTHONDONTWRITEBYTECODE=1 \
python3 scripts/verify-native-translator-contracts.py \
  --cohort native-codec-inherited-throwable-display \
  --out /big/temp/codec-display-component-NEW \
  --build-root /big/temp/codec-display-build-NEW
```

Require terminal PASS, equal final guards, all children reaped, and exact normal CLI/regular-rlib roles in `ROLES.json`. This focused final batch has 10 compiler contracts and 4 native hosts/5 cases. The preceding canonical primitive-array batch is independently reproducible with cohort `native-codec-canonical-primitive-arrays` (42 contracts, 8 native hosts/10 cases); run it serially when revalidating that representation batch.

Generate/check the complete production closure plus the unchanged observer:

```bash
PYTHONDONTWRITEBYTECODE=1 \
CARGO=/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
RUSTC=/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc \
CARGO_HOME=/path/to/verified/offline-cargo-home \
python3 scripts/run-apache-commons-corpus.py commons-codec-binary-1.17.1 \
  --out /big/temp/codec-binary-baseline-NEW --jobs 2 \
  --jdk-home /usr/lib/jvm/java-19-openjdk-amd64 \
  --producer-checkpoint /big/temp/codec-display-component-NEW \
  --extra-source scripts/corpus-observers/CodecBinaryOracle.java \
  --timeout-sec 2400 --profile-lowering
```

Use a new baseline, never historical failed output. If only reviewed uncompiled scripts/documents changed after producer capture, supply an exact `--approved-recipe-delta` receipt; compiled inputs remain ineligible. A fresh producer from the final source state avoids this delta. Do not use the failed-component diagnostic override for acceptance. Omit paired mains here: raw shared-scaffold counters remain visible and require separate body/runtime review, not a bypass of the paired runner's strict gate.

Then use the actual CLI and regular-rlib SHA256 values from the new component, not hashes copied from a historical build:

```bash
PYTHONDONTWRITEBYTECODE=1 \
python3 scripts/verify-commons-statistics-ranking.py \
  --probe codec-binary --baseline /big/temp/codec-binary-baseline-NEW \
  --component /big/temp/codec-display-component-NEW \
  --expected-cli-sha256 ACTUAL_NEW_CLI_SHA256 \
  --expected-regular-sha256 ACTUAL_NEW_REGULAR_RLIB_SHA256 \
  --jdk-home /usr/lib/jvm/java-19-openjdk-amd64 \
  --rust-tools /home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin \
  --out /big/temp/codec-binary-parity-NEW
```

The fixed verifier requires 6633 complete byte-identical output rows and empty stderr, all ten inputs and original declaration metadata, the exact thin Rust caller, native ELF/dependency closure, source/tool/producer bookends and complete process reaping. It runs the native executable with empty PATH, invalid JAVA_HOME and 8 MiB Rust stack. Java executes only for independent compilation/analysis/oracle operations.

Behavioral PASS remains explicitly diagnostic rather than body admission. Combine it with the original43 explicit-declaration+derived-constructor map, selected algorithm/runtime/initialization reviews, counter exclusions, native resource/dependency audit and previous-delivery preservation. Keep every rejection/failure visible.

Preservation uses the same generic runner and fixed verifier, serially: RNG corpus `commons-rng-client-api-1.6` with the Scalar, Stream and Provider observers under `tests/corpus/rng/client-api-acceptance`, probes `rng-scalar`, `rng-stream`, `rng-provider`; Ranking corpus `commons-statistics-ranking-1.3`, probes `matrix` (production only), `functional`, `random`, `boundary`, `reentry` with their fixed Java observers under `tests/corpus/statistics/ranking-acceptance`. The fixed reentry verifier owns its two launches. Require all terminal guards/reaping and all eight behavioral results. These checks preserve earlier deliveries; they do not re-admit unreviewed runtime APIs.

## Accepted checkpoint

The reviewed producer CLI SHA256 is `17ac56d2ff4acc05a5cf39f05ccbe7f534a30acd6896c03a72ca33d38a149ebd`, regular rlib `976c6b31522139f54c1a57984ed4f9ee24ad830b8d94652e19ee21cdc0702c01`. Its checkpoint is `/big/temp/java2rust-codec-throwable-display-component-20261203-r5`. The original exact documentation-only reuse delta is `.tmp/codec-binary-entry/display-R5-reviewed-doc-delta.json`; do not reuse it after further file changes. Build a fresh component from the final source state or independently review a new exact eligible delta. Never waive compiled inputs.

See the [completion audit](commons-codec-binary-completion-audit.md) for admission, scope and exact historical evidence. Fresh successful diagnostics do not automatically replace that explicit review.
