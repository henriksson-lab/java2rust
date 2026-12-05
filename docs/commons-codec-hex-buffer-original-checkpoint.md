# Hex ByteBuffer original-reference checkpoint, 2026-12-05

The complete unchanged ten-file production closure compiles, and all **12,249
original-Java/native V4 observer rows match exactly**. This repairs repeated
ByteBuffer Object-erasure identity and adds direct-read-only and concrete Object
overload coverage. Hex remains incomplete: selected-body/runtime/data admission
and additional invalid-input/exception-domain checks remain open. No whole-class
acceptance or whole-Codec completion is claimed.

## General implementation

The native ByteBuffer now has a complete original-reference provider. Its original
and synchronized copies retain the same state Arc; duplicate/slice/read-only views
retain distinct reference identities while sharing bytes. Equality compares the
remaining bytes across all four kinds, hash uses reverse signed bytes with wrapping
arithmetic, and text reads the live class/position/limit/capacity. Cursor snapshots
release their lock before acquiring backing bytes; equality operands finish
sequentially. The existing intrinsic identity implementation is not duplicated.

Provider recipes now distinguish singleton runtime classes from a finite verified
class policy. ByteBuffer admits exactly HeapByteBuffer, HeapByteBufferR,
DirectByteBuffer and DirectByteBufferR, with complete recorded JDK19 ancestry;
its logical cast/equality target remains java.nio.ByteBuffer. Selection requires
the actual executable native ABI and respects source/lexical/backend substitutions.
Factories, registries, lowering and checked result recovery share that selection.
When emitted, the complete provider supersedes the earlier metadata-only class
arm, so class observation cannot bypass ancestry registration. This metadata grants
no class loading, initialization or reflective construction.

The new fixture's original-producer baseline failed compilation on missing
ByteBuffer.flip; generated code also showed independent boxed erasures. The
batch implements native flip and its fluent effect/result ABI. It changes limit
to the old position, resets position and returns the same reference, including
read-only buffers. No pinned Java or generated algorithm body is modified and no
handwritten Hex replacement or Java execution fallback is used.

## Verification

Current component `/tmp/java2rust-codec-hex-buffer-original-component-20261205-r1`
passes eleven compiler contracts and four native host cases: the new source
fixture, a complete-runtime helper suite (four internal tests), existing buffer
views and the prior implicit-cast fixture. Actual standalone environment is
`RUST_MIN_STACK=8388608`. RESULT SHA256:
`352dc4e79fcbea272ba499c94fbadafdef300f3785dee778444f15a813ec2ddc`.
The earlier isolated boundary-stub tests are preparation only, superseded by the
complete-runtime helper execution. Original baseline failure and equal producer
hash bookends remain at `/big/temp/java2rust-codec-buffer-original-baseline-20261205-r1`.

Normal CLI:
`/big/temp/java2rust-codec-hex-buffer-original-build-20261205-r1/target/debug/new-java2rust`,
SHA256 `e1c7b75677f074a2f555253c9c3b8497390048ce9a4b2f482b238f3fddec5c37`.
Regular rlib alongside it:
`85339ce43c5fd6792a9d07cf91d900502f46cd50af588f2aa6095ba8d93c2430`.
Frozen source is the component's source directory.

Full baseline `/big/temp/java2rust-codec-hex-buffer-original-baseline-20261205-r1`
generates and compiles the entire production closure plus V4 observer with zero
Rust errors. Independent javac census: all 65 production declarations (8 types,
13 fields, 12 constructors, 32 methods), 40 observer declarations, both package-info
inputs retained. RESULT SHA256:
`11813e8d6ec5cb0afe10ab84f01d45447d3d476cbe529668c6af021caa75cfed`.

Comparison `/big/temp/java2rust-codec-hex-buffer-original-parity-20261205-r1`:
PASS_CODEC_HEX12249_DIAGNOSTIC_NOT_BODY_ADMISSION. RESULT SHA256:
`13f93e243605dd783d52adba353a51cd973ac880df9b66bfc09025c4ba4759d9`.
Both original/native exit zero with empty stderr. Exact stdout SHA256:
`0ba0d455c8e83a2f1a85e7f3a3f967047ec9c23b9c226f1253090050ff575deb`.
Native ELF needed libraries are libgcc_s, libm, libc and the ELF loader. All three
terminal receipts have equal final guards and all children reaped.
`native_translation_accepted` remains false.

V4 adds 99 rows: twelve new concrete-Object/failure-state observations across six
buffer kinds, plus the old 27-row buffer suite applied to direct read-only buffers.
Original-only preparation confirms all 12,150 V3 rows remain unchanged as an ordered
subsequence. V4 observer SHA256:
`f78168788365452ec9c4134dc1d0a5e15991b841129f51e96671d82a7e91cca8`.
The fixed verification tool requires these exact bytes and exactly 12,249 rows;
all twelve probe-guard tests pass. Explicit recipe-only reuse covers the observer,
its fixed verifier and guard tests; no compiled dependency is waived. Historical
V3 evidence remains in `commons-codec-hex-cast-origin-checkpoint.md`.

## Admission progress and limits

All 65 declarations have current assembled generated locations, original IDs and
descriptors; both metadata files remain in the census. Source owner bodies and
all eight interface forwarding implementations match the prior authenticated
baseline byte for byte. This is presence/body mapping, not transitive semantic
admission. Scratch receipts under
`/tmp/codec-hex-buffer-original-intrinsics-20261205/`:

- V4-HEX-DECLARATION-BODY-MAP.json SHA256
  `692de6d6e3ed4f9f1d3c410c125f3f089cb95ea892cb833e3544cc830bb58ae9`.
- V4-ASSEMBLED-SELECTED-BODY-COMPARISON.json SHA256
  `80fc9ed448e27cd95da5467371345bc1f700d7e08b272aa8de62bd6da5b2e971`.

The selected digit leaf is runtime/java-math/src/numeric_text.rs, SHA256
`da6b5de8195b40c83bbc0ddfe61979765b6f6b715942a94ac587599c08428381`, authenticated
in both current producer proofs. Static inspection/replay agrees with retained
historical exhaustive char/radix streams and JDK19 property data, including all
surrogates. Three existing selector contracts also pass on the current compiled
libtest artifact, with 8MiB stack and unchanged source/tool/artifact bookends:
`/tmp/hex-digit-admission-20261205/SELECTOR-RESULT.json`, SHA256
`7111cc6399d22d11bd07e9decc46ea96d89eb19a06568b525020e034c8d4b58c`.
This is not a fresh exhaustive native execution. Detailed current/historical
qualifications are in that directory's AUDIT.json, SHA256
`1eae239e53f1316a26270a2e8e0a95baf19ee7a3dd31d3cbe7a5fea84db642dd`.

Charset deployment is a finite pinned OpenJDK19.0.2 built-in registry (173 names,
790 aliases), fixed UTF-8 default and native Rust codecs with bundled data. All
six mandatory charsets, alias identity, replacement, BOM and name-error paths
are native. Hex(String) calls Charset.forName; Hex(Charset) retains the descriptor;
String byte construction and getBytes execute native decoding/encoding. The
profile excludes later Java SPI/custom Charset executable providers: their
newDecoder/newEncoder class files and algorithms are absent from this native
packet. Supporting a known compiled provider is repair work; future untranslated
provider execution is explicitly unsupported. Do not silently report an installed
but unexecutable custom provider as an ordinary Java UnsupportedCharsetException.
Rebuild with known codec data/native algorithms or translate a known provider.
This is an explicit deployment restriction, never inferred from an incomplete
catalogue. No JVM/iconv/ICU fallback is used. Known native encodings remain subject
to correctness repair, not exclusion by convenience.

Current selected charset inputs match frozen sources and compiled dependencies;
all 69 retained historical data files remain unchanged, but changed runtime
drivers prevent a fresh whole-runtime verification claim. Review receipt:
`/tmp/codec-hex-buffer-v4-preparation-20261205/CHARSET-ADMISSION-REVIEW.json`, SHA256
`fb1fa0cb54c64339bbf0dc8907d5af4aade728ac6e09f16f972fd79e1ffd1fba`.
Reconcile the stale runtime README's byte-String-constructor statement during a
future coherent producer batch; that README is an actual compiled input.

Two concrete static candidates need execution baselines before repair: cause-only
exception construction may bypass known SOURCE cause toString/getLocalizedMessage
virtual effects, and selected native Throwable/Charset/Date values used as invalid
Hex Object arguments may expose missing actual-class/origin metadata. V4 does not
exercise those domains. They are unexecuted findings, not established failures or
inherent untranslatability. Exact paths/counterexamples are in
`SELECTED-BODY-FOLLOWUP-CANDIDATES.md` beside the declaration map. Next audit these
actual paths and plan coherent native repairs if reproduced. Keep raw diagnostic
and behavioral gates unchanged; do not turn marker classifications into acceptance.

No new full BinaryCodec/RNG/Ranking acceptance run is claimed; focused provider,
buffer-view and cast regressions preserve the affected contracts. The unrelated
unverified array-erasure experiment and its cohort registration remain unstaged.
The service goal remains unfinished Hex; XXHash32 remains the user's saved next
selection. Never mark Hex complete merely to switch goals.
