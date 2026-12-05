# Hex cast-origin checkpoint, 2026-12-05

The complete unchanged ten-file Hex production closure and V3 observer compile.
All **12,150 original-Java/native observer rows match exactly**. This repairs the
previous twelve implicit-cast/wrapper/cause-text differences. This is diagnostic
parity, **not whole-class acceptance**: ByteBuffer original-reference identity,
additional direct-read-only coverage, declaration/body admission and selected
shared runtime/data audit remain open. No source declaration or rejected path is
removed. Full Codec remains unfinished.

## General repairs

`source_origin_membership.rs` authenticates exact emitted named SOURCE owners
against the immutable original declaration census, before synthetic local-capture
augmentation. It carries that receipt through owning single/batch lowering.
Names grant diagnostic membership only, never executable loading, initialization,
construction, access or proof of absence. Final facts can revoke owner membership.

`runtime_class_origin.rs` supplies enhanced implicit ClassCastException formatting
under an explicitly selected `JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath`.
The thin native entry installs that profile. No profile is selected automatically.
Finite native rows require current backend authority; authenticated SOURCE names
use ordinary unnamed/app origin. Source `java.*` names cannot borrow bootstrap
origin. Unknown metadata, an unselected deployment or contradictory Rust payloads
produce explicit native invariant/deployment failures, never invented Java cast
failures. Only a proved failed class check produces the original Java exception.
Null and successful casts do not require formatting metadata.

The shared canonical primitive-array cast selector now feeds both emission and
exception analysis. Cast-only source methods and their callers retain proper
Result boundaries, so Java catches receive cast exceptions rather than a Rust
panic. All eight primitive descriptors retain their prior storage selection.
ByteBuffer actual-class recognition requires the selected executable native ABI
and actual platform runtime. It reads the four real buffer kinds; it does not
claim complete ancestry or an original-reference provider.

Pinned production Java and generated algorithm bodies were not patched. No
handwritten Hex replacement or Java execution fallback was introduced.

## Verification and provenance

Normal producer was built from frozen R5 sources:

- Checkpoint `/tmp/java2rust-codec-hex-cast-origin-component-20261205-r5`.
- CLI `/big/temp/java2rust-codec-hex-cast-origin-build-20261205-r5/target/debug/new-java2rust`,
  SHA256 `5a2233b2622360d490bd2e0f88e17fa1d72867e3b195d3817366c331ce0ff1cd`.
- Regular rlib alongside it, SHA256
  `25004317b2e17f4fb6c4fc01dac8cd37b16effcf4be4de5af240e596b77402e7`.

R5 passes all eighteen compiler contracts and the five implemented native cases.
The broader exploratory cohort then fails on pre-existing reference-array gaps;
its receipt remains FAIL_PRESERVED. R6 supplemental checks also remain failed.
R7 `/tmp/java2rust-codec-hex-cast-origin-core-20261205-r7` reuses the authenticated
normal pair and passes all five implemented native cases (implicit casts,
assignment, aliases, erased arguments and typed-array clone runtime). R7 RESULT
SHA256 `bf490432fbafac2eed6e1b3014d0263f013538662ec26b2e0873fc381cc42ab7`.
Actual standalone environment is `RUST_MIN_STACK=8388608`.

`checkpoint_support.producer_source_view` distinguishes actual compiled sources
from the later verification snapshot. Both full trees, the successful owning
normal build, roles, proof, tools, reviewed recipe-only delta and every compiled
input remain authenticated. Reuse cannot waive an include_str! dependency, even
under scripts/. The corpus runner replays the original Cargo/dep-info proof;
parity guards both source manifests. The owner's broader failures remain failures.
Seven new cheap provenance tests and all 57 existing checkpoint-verifier tests
pass. The diagnostic-output guard test passes. The actual shared-support merger
assembly test `scripts/test_native_class_origin_assembly.py` passed separately;
it is an assembly contract, not original membership or whole-corpus acceptance.

Full baseline `/big/temp/java2rust-codec-hex-cast-origin-baseline-20261205-r1`:
RESULT SHA256 `921bea4aa9b6cede09faf579d834db2e8bff689ecf393fdc36e71fa66e43a032`.
Generation and whole generated-closure cargo check succeed with zero Rust errors.
Independent original census accounts for 65 production declarations (8 types,
13 fields, 12 constructors, 32 methods) and 40 observer declarations. Its status
is COMPLETE_NATIVE_FULL_CLOSURE_COMPILE_DIAGNOSTIC_NOT_EXECUTION_ACCEPTANCE.

Fixed comparison `/big/temp/java2rust-codec-hex-cast-origin-parity-20261205-r1`:
RESULT SHA256 `e7e852dfe46622b3e97c3072c14e6b905b7843cd18c2f937755be79fd36b7b00`.
Status PASS_CODEC_HEX12150_DIAGNOSTIC_NOT_BODY_ADMISSION. Both original and native
exit zero with empty stderr. Both 620,922-byte outputs have SHA256
`3e566ea1c637d9828fca0e1dca8c819e4b31d38efb1ffba39457227a4c9b0913`.
All rows match byte for byte; the Java observer is unchanged. Native ELF needed
libraries are libgcc_s, libm, libc and the ELF loader. All terminal guards pass
and all started children are reaped. `native_translation_accepted` remains false.

Original-only fixed JDK19 metadata preparations are not native parity or protocol
widening. Receipts:

- `/tmp/codec-hex-origin-evidence-20261205-v8ucnbvt/RESULT.json`, SHA256
  `1122cda0f451cacaa6c8c55959bae395b05f0d99703c0dd3ae3f1e74c56c961f`.
- `/tmp/codec-boxed-origin-evidence-20261205-ejazv674/RESULT.json`, SHA256
  `8c6aa813d7c0e05ab1212e050b43568d0e7f39aa8dde9cb0c4f474aeb9de2d75`.
- `/tmp/codec-buffer-origin-evidence-20261205-17iz44ms/RESULT.json`, SHA256
  `8180a0d9b11bbffb548e76097674dceb9a0b2299b6b1bfe7c9c28affb361b053`.

## Remaining work and next coherent batch

Repeated independent Object erasure of the same JavaNioByteBuffer currently loses
original reference identity. Its state-Arc identity implementation already exists;
the complete original-reference provider is missing. Add the provider across
recipe selection, factory/header creation, runtime inventory, lowering and checked
recovery. Extend singleton runtime-class policy to a finite four-class policy.
Use real state identity, content equality over remaining bytes, reverse signed-byte
wrapping hash and live class/position/limit/capacity text. Distinct views retain
distinct identities while sharing backing storage. Snapshot/release cursor state
before reading bytes; do not hold both operands' locks. Suppress the metadata-only
class downcast when the complete provider is selected, so it cannot bypass ancestry
registration. Verify finite ancestry against the original JDK19 receipt. This is
a cross-function provider repair expressible by the current framework, not an
inherent Java limitation.

Add original/native relational identity and buffer content/hash tests and direct
read-only typed/Object/interface Hex cases. Existing nested-slice/backing checks
must be preserved. Then complete every production declaration/body and selected
runtime/data admission audit; a green observer alone cannot discharge these.
Raw full-baseline diagnostics remain: 160 unmodelled-type markers, 26 call-site
markers, 21 no-op patterns and 59 upcast markers. Do not waive broad acceptance
gates or interpret diagnostic marker counts as a declaration audit.

Independent read-only review of this exact baseline found 136 of the opaque
markers in shared support and 24 in actual source-interface clone transports;
the 26 unmodelled-call matches are shared-only, with no identified production-body
use. Hex digit conversion uses java_numeric_digit_char; charset operations use
the native String helpers. This is bounded source inspection, not a complete
transitive reachability proof or authority to suppress markers. A dependency-closed
support-emission redesign, if needed by the broad gate, requires its own audit.
Also reconcile runtime/java-charset/README.md: its statement that byte-array
String decoding constructors remain open is stale relative to the selected native
decoding helper. Audit all installed charset data and the exact
Hex(String) → Charset.forName dynamic-provider boundary before acceptance.

Broader reference-array gaps are independently reproduced with unchanged source
owner implementations on ac95f90 and R5: Object-to-Integer[] allocation recovery,
fresh reference-array erased elements, and array Object/view operations. Evidence
`/tmp/codec-hex-cast-origin-preparation-20261205/REFERENCE-ARRAY-BASELINE-COMPARISON.json`,
SHA256 `9bdbff54fa81ccd0da8105e8b0e04d61d43011e19f2f1f69e334bb78b41affd6`.
They remain repairs, not accepted behavior or inherent untranslatability.
Preserve the unrelated unverified array-erasure candidate and its verifier
registration unstaged. No fresh full BinaryCodec/RNG/Ranking acceptance run is
claimed by this focused batch.

The user selected XXHash32 as the next delivery; its objective remains in
`commons-codec-xxhash32-delivery-goal.md`. The goal service still refuses replacing
unfinished Hex. Never mark Hex complete to switch goals. The current service
continuation explicitly resumed Hex; record this distinction accurately.
