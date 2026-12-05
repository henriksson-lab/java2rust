# Native Hex cause-text integration

Current verified component (2026-12-05): **30 compiler contracts and the
original-Java/native `NativeThrowableCauseTextProbe` pass**. The seven isolated
runtime contracts also pass with the established `RUST_MIN_STACK=8388608`.
Fresh whole-Hex generation/compilation and all **15,935 V5 Java/native rows**
also pass with this component. Whole-Hex body/runtime admission remains unfinished.

## Changes and execution boundary

Original constructor selections now join exact prepared inputs or outputs
published only by the actual resolver. The current-body scope checks complete
program structure, lexical owner, executable context, arguments and constructor
chain. Copied origins do not authorize a changed expression. Multiple genuine
resolver outputs can be retained; caller-supplied snapshots cannot mint permits.

A shared native constructor-state plan distinguishes no-arg/String open-cause
construction, checked virtual cause rendering and explicit message/cause
construction by original formal descriptor. It checks the current native
backend and independently bounded JDK constructor families. This state contract
is not a complete allocation/stack-state contract: known SOURCE
`fillInStackTrace` overrides require implementation and are rejected explicitly.
Missing AssertionError Object-detail support is likewise a repair, not an
ordinary Throwable-cause constructor.

SOURCE Throwable exports carry a noncapturing text dispatcher on their original
owner view. The dispatcher joins original ancestry/method identities, exact
current bodies and the actual emitted owning companion signatures. It preserves
nullable logical String results and Java exception results without holding a
payload loan. Native fallbacks export the original owner before bypassing only
their own slot. Cross-module From exports use crate-visible certified dispatchers.

Cause constructors execute virtual text once at construction, before wrapping
successful completion or retagging the native base. Effects propagate through
SOURCE constructors and their existing delegation graph, direct native NEW and
field initialization. Flattened superclass replay retains the actual delegated
constructor identity. Owned missing/declined cause-constructor contracts cannot
fall back to the old operand-type heuristic.

`initCause` overwrite diagnostics now invoke checked virtual cause text, render
a null String as `null`, distinguish a null cause reference as `a null`, and
propagate callback exceptions unchanged. Its SOURCE guard shares semantic text
preparation with the mandatory later emitted-endpoint gate. Callback effects
remain possible after catches for validation exceptions; catch Throwable handles
that whole completion channel.

The probe also exposed and repaired two general issues: qualified SOURCE field
receivers now use their selected field declaration/signature for inherited native
access, and class initialization honors ordinary local/parameter shadowing.
Exact lexical value-field lookup excludes nested-type selectors before inherited
field hiding. The Source-Throwable unit fixture retains its original files for
the context lifetime and uses production callable analysis and ancestry framing.
Production authority checks were not relaxed to accept deleted fixture inputs.

## Verified evidence

- Component: `/tmp/java2rust-codec-hex-throwable-text-component-20261205-r4`.
  RESULT SHA-256 `37c451658b7f9fb022cea01d482f5159bcf689c9480b23c332b016db4234c7dc`.
  Status `PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE`; final guards match
  and every started child was reaped.
- Actual CLI:
  `/big/temp/java2rust-codec-hex-throwable-text-build-20261205-r4/target/debug/new-java2rust`,
  SHA-256 `cce8a53683a793a1d745291a249ea8a74c60404e0caa0c314470558120c84078`.
  Regular rlib SHA-256
  `9811fd1c1c4ec61eb1faeb43c098d0e18a37499d14b3c57e8f9b23b971aa5421`.
- The unchanged Java/native probe covers cached String identity with raw UTF-16,
  null text and null causes, explicit-message callback suppression, exact thrown
  callback identity, this/super delegation, native versus SOURCE constructors,
  open/closed cause state, and instance/static field/block initialization.
  Native execution disables Java paths; Java is a separate oracle.
- Isolated runtime receipt:
  `/tmp/codec-throwable-virtual-text-runtime-20261205/overwrite-r1/RESULT.json`,
  SHA-256 `3db415ab65c9c8cae4d3e0ee93a848c2bb270958e643ab7586bcac0c0a259dfe`.
  Seven tests pass, including reentrant cause-state access without a retained loan.
- The unchanged pinned EncoderException/DecoderException plus original
  KnownCauseProbe reproducer now passes: separate Java and native stdout are
  both `0\n`, stderr is empty, source/producer guards match, and all children
  are reaped. The native ELF has no JVM linkage. Receipt:
  `/big/temp/java2rust-codec-hex-pinned-cause-text-20261205-r1/RESULT.json`,
  SHA-256 `ac4b75ac81ea27afeee288cdbac1a0f3578d4e50abb054a1e339b67b9d870fed`.
  This is `PASS_THREE_SOURCE_CAUSE_TEXT_DIAGNOSTIC`, not ten-file admission.
  The new reusable `scripts/verify-codec-hex-cause-text.py` takes explicitly
  authenticated component/pin-baseline receipts; it stages original production
  bytes and never patches generated Rust algorithms. Its diagnostic JDK is
  selected explicitly from the guarded baseline, independently of absent JDK
  environment variables on the component launcher.

- Fresh complete ten-file Hex plus unchanged V5 observer baseline:
  `/big/temp/java2rust-codec-hex-throwable-text-baseline-20261205-r4/RESULT.json`,
  SHA-256 `32546582ed9d8a0806a7676cc5c1417184a7b6ffd579e7aee599b9b2f01e8f93`.
  Status `COMPLETE_NATIVE_FULL_CLOSURE_COMPILE_DIAGNOSTIC_NOT_EXECUTION_ACCEPTANCE`;
  zero Rust errors and independent original census of 65 production declarations.
- Strict unchanged V5 parity:
  `/big/temp/java2rust-codec-hex-throwable-text-parity-20261205-r4/RESULT.json`,
  SHA-256 `e59bbbf459e3e91c0b949044cd224fe36445be0fe542f181a5cf56f365e37e62`.
  Status `PASS_CODEC_HEX15935_DIAGNOSTIC_NOT_BODY_ADMISSION`.
  Both baseline/parity final guards match and all children are reaped.
- Current native boundary preservation tail passes two Ranking callback/array
  contracts and one RNG inherited-default/retained-state contract, with actual
  8 MiB stack. Receipt:
  `/tmp/java2rust-codec-hex-throwable-preservation-tail-20261205-r1/RESULT.json`,
  SHA-256 `1bbc80a390a3425d45cc68e423155214de546fd2dbe52fcff489ae3396196446`.
  These are boundary checks, not renewed acceptance of those pinned algorithms.
- The full preservation cohort is **not green**: unchanged Codec String-producer
  production compilation fails with eight E0308 errors. A required interned
  constant producer is cloned with nullable field-storage type. Receipt:
  `/tmp/java2rust-codec-hex-throwable-preservation-20261205-r3/RESULT.json`,
  SHA-256 `68cbc54d56db2770c022328481bae355f2c7276862c1eb5403a5ed853770e8bb`.
  Guards match and all children are reaped. Earlier r1/r2 launchers stopped at
  recipe/documentation provenance guards before executing tests. Current reuse
  permits only specifically reviewed script/documentation deltas and still
  checks every compiled dependency against the authenticated producer.
- The authenticated pre-batch native-values producer reproduces the same eight
  constant-read E0308 failures on the exact unchanged fixture and frozen assembly
  recipe. This classifies the failure as pre-existing, not a new preservation
  regression. Receipt:
  `/big/temp/java2rust-codec-string-prebatch-replay-20261205-r1/RESULT.json`,
  SHA-256 `ed52ab87473dbe5e501a0e7c3bd6ca1bc778d681cd1df03d70eef68906516bf7`.
  CLI SHA-256 `543f81ab195f0234a48d70a83fb182934b5612ebf56914535ce8019c56ef7679`;
  frozen source/artifact guards match and the child is reaped.
  `lower_native_string_owned_reference_read` must select the existing exact
  `lower_source_string_constant_value` producer after local-binding precedence
  and before nullable static storage handling. The selector and owning-read
  functions are unchanged by this batch. This existing defect is not waived or
  disguised as a successful preservation result.
- Fresh 65-declaration scratch ledger:
  `/tmp/codec-hex-65-declaration-ledger-throwable-r4.json`, SHA-256
  `1c068727d182b0dea92085b61750afc882e48bcf55dffa40a45d16bb62a1e0e5`.
  Both cause constructors now map checked completion before tagging. This ledger
  remains `NOT_BODY_ADMITTED`; a static call map is not execution coverage.

Preserve earlier failures: R1 stopped at a private syntax-index field in a new
test; R2 passed eleven compiler contracts and built normal producers but failed
the native probe's generated crate with ten errors across four integration
families. R3 passed 21/30 contracts; nine failures came from the old fixture
deleting original inputs and using an empty analysis context. R4 repeats the
expanded thirty contracts and unchanged native probe successfully.

## Remaining work

1. Repair the newly measured pre-existing Codec String preservation failure;
   retain all failure evidence. Full Hex compilation and V5 parity are current,
   while original pinned BinaryCodec/RNG/Ranking algorithms were not rerun here.
2. Execute generated SOURCE getMessage/getLocalizedMessage overrides and explicit
   super text calls. Runtime slot tests alone do not prove these Java call paths;
   the older inherited display/super/accessor bridges still need integration.
3. Finish the 65-declaration ledger and finite reachable runtime/data audit.
   Historical R4 shared-support stub totals are not demonstrated production
   failures, but their non-reachability needs evidence. Keep JDK19 builtin charset
   deployment assumptions and future untranslated-provider exclusions explicit.

Longer flattened this-constructor chains still need controlled staged replay;
unproved chains fail explicitly. Effect scanning currently relies on actual
materialized static initializer methods, not a raw-program static-block claim.
These are implementation boundaries, not inherent Java untranslatability.

The remaining work is a cross-function completion/owning-dispatch repair, not a
new object representation or a JVM requirement. See the
[getter/super plan](commons-codec-hex-getter-super-next-batch.md) and
[finite runtime-closure audit](commons-codec-hex-runtime-closure-audit.md).
