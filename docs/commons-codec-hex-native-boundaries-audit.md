# Hex native boundary batch

Latest verified checkpoint (2026-12-05): native value metadata/Charset Object
operations pass 21 compiler contracts, six native cases, whole Hex closure
compilation and exact **15,935 V5 Java/native rows**. This remains
NOT_BODY_ADMISSION. Source-Throwable cause-only virtual text has a reproduced
native failure and is the next repair batch. See
[the current checkpoint](commons-codec-hex-native-value-checkpoint.md) and
[its native protocol plan](commons-codec-hex-throwable-virtual-text-plan.md).
All earlier checkpoint counts below are historical.

Latest checkpoint (2026-12-05): native ByteBuffer original references preserve
identity, content equality/hash and live state. The whole unchanged Hex closure
compiles and all **12,249 V4 Java/native rows match exactly**. This remains
NOT_BODY_ADMISSION; invalid-native-input/exception virtual-domain checks and
selected runtime/data admission remain open. See
[the ByteBuffer checkpoint](commons-codec-hex-buffer-original-checkpoint.md) for
current receipts, deployment assumptions and next steps. All older checkpoint
counts below are historical.

## Latest checkpoint: native cast origins (2026-12-05)

The full unchanged production closure compiles, and all 12,150 original/native
V3 observer rows now match exactly. The former twelve cast-message differences
are repaired. This remains diagnostic parity, not whole-class acceptance. See
[the cast-origin checkpoint](commons-codec-hex-cast-origin-checkpoint.md) for
exact producer/receipt hashes, focused and broader failed tests, deployment
assumptions, the provenance-tooling repair and remaining ByteBuffer/admission work.
The factory checkpoint below is historical.

## Latest verified checkpoint: native array factory diagnostics (2026-12-05)

The canonical primitive-array factory hook could be entered directly from a
nullable retained-array argument, bypassing the expression entry point that
attaches the child invocation's source origin. Ordinary String.toCharArray
returns already worked. The general factory hook now recomputes both lexical
and receiver failure provenance for its own expression, clearing unrelated
parent provenance even when the child origin is unavailable. It retains the
direct call-lowering route to avoid recursive factory selection. The common
optional receiver projection also carries the explicit invocation failure.
Pinned Java and generated algorithm bodies are untouched.

Component `/tmp/java2rust-codec-hex-factory-component-20261205-r2` passes four
compiler contracts and four native cases across three hosts, including the
existing null-diagnostic and array-load probes. Actual standalone environment:
`RUST_MIN_STACK=8388608`. Tests cover parameter/local/own-field messages,
disabled/unknown origins, parent-provenance leakage, earlier operand failures,
later argument effects, fresh array identity and exact surrogate code units.
Result SHA256 `a6c1a7c546e419e8ad8d08a4aae7a4e3732ce105610d2952d04a2b4eec3dfd3a`.
R1 is preserved as failed test preparation: its fixture did not select canonical
array classes, so neither new factory assertion reached the hook. R2 adds actual
Object-to-array casts and exercises their identity; no production gate was relaxed.

Normal CLI `/big/temp/java2rust-codec-hex-factory-build-20261205-r2/target/debug/new-java2rust`,
SHA256 `27b4040a8f979d1256644b30e1b232b83fbf7249dc40d7a35a8ab21535dbf16b`;
regular rlib SHA256 `ef3c0b5b00e00cae35b5ee61f761558c78371234941318575be0fa5db23f3725`.

Whole unchanged ten-file production closure plus V3 observer compiles with zero
Rust errors at `/big/temp/java2rust-codec-hex-factory-baseline-20261205-r1`.
Independent original javac census: all 65 production declarations and 40 observer
declarations. Result SHA256
`802c41fd43935a715bb8bdb9f99cb05a3fb64fa3e1ff6364a28d94fbe0ab872a`.

Fixed diagnostic `/big/temp/java2rust-codec-hex-factory-parity-20261205-r1`:
Java and native both exit zero, emit 12,150 rows and have empty stderr.
Exactly **12,138 rows match; twelve cast/wrapper/cause-text differences remain**.
Both former null/static-string-decode rows now match. Result SHA256
`bbb608182cb2960049376a5037954d8f04bb33fc074f9244eef67eb358e652a8`.
Its status remains FAIL_RANKING_DIAGNOSTIC_PRESERVED, not behavioral acceptance.
All three terminal receipts have equal final guards and all children reaped.
No observation filtering, tolerance or body-admission waiver was introduced.
These are focused preservation checks, not fresh full BinaryCodec/RNG/Ranking runs.

Independent read-only review also identified two ByteBuffer coverage gaps:
repeated independent erasure of the same buffer uses fresh erased storage
identity instead of the shared buffer state's identity (fresh factory baseline
observer line 302 and current runtime inspection; execution regression still needed),
and direct.asReadOnlyBuffer is absent from the V3 kind set. Preserve the existing
slice/duplicate backing-array checks; add targeted repeated-erasure and direct
read-only typed/Object/interface cases before any unqualified acceptance claim.
A complete original-reference provider must retain truthful runtime classes and
content equality/hash; identity placeholders are not acceptable substitutes.

The cast-message repair needs exact emitted-source origin membership, full
prepared-census/name replay, and a separately selected JDK19 ordinary-classpath
startup profile. Process-property installation does not prove loader/module
origin. Construct CCE only from a proved failed assignability check; unknown class
metadata or failed Rust carrier recovery after a positive subtype check must
not be disguised as CCE. Keep origin separate from loading/init/constructors.
Full parity, original whole-scope body/runtime/data admission and these uncovered
identity/state cases remain unfinished. The following checkpoints are historical.

## Historical checkpoint: exception contracts (2026-12-05)

Component `/tmp/java2rust-codec-hex-exception-component-20261205-r6` passes
12 compiler contracts and six native cases across four hosts, with actual
`RUST_MIN_STACK=8388608`, equal final source guards and all children reaped.
Result SHA256 `c4797b18532c983075f82ffb312a09ca394d5f99990c0f0a8cabf0a92ec216b0`.
Normal CLI `/big/temp/java2rust-codec-hex-exception-build-20261205-r6/target/debug/new-java2rust`,
SHA256 `f69f6988af7e374401d67e5235d104179a4f401608d6490ae369cc7246cbc7de`;
regular rlib SHA256 `1501cf7eacb549780f8260b0644e00315a99ba3ecdf111e4a547036c32e18da1`.

Native charset factories now retain exact qualified exception identities and
catalog ancestry. Qualified-only names remain distinct from default-package SOURCE
lookalikes; imported catch types use positive lexical TYPE selections instead of
runtime package guesses. Source subclasses of the audited JDK19 IllegalStateException
use its empty-initializer and inherited-text contracts behind current backend guards.
Fresh authenticated SOURCE Throwable construction allocates the canonical SOURCE
header before native-envelope conversion; escaping-this constructors retain their
existing birth contract. Array-load helpful null provenance is captured before
staging and applied only after index evaluation, including nested load precedence,
all primitive/object opcode families and reference snapshots across rebinding.

Native probes cover source/native same-name exception separation, messages/cause,
parent catches, fresh upcasts, array diagnostics/order/snapshots and existing
null-message/charset behavior. The compiler tests also cover scoped imported
catches and SOURCE/backend refusals. Fixed JDK metadata preparation is retained at
`/tmp/codec-hex-illegalstate-metadata/RESULT.json`; IllegalStateException class SHA256
`5c2bc0dcb4883f5dee07cd07c3bde33d16ef59de1b8d81fffac7c17721822a48`.
It declares only a ConstantValue UID and forwarding constructors, with no class
initializer or virtual message/text overrides. This is a finite initialization
operation contract, not blanket startup readiness.

Full unchanged eleven-input Hex+V3 observer compilation passes at
`/big/temp/java2rust-codec-hex-observer-v3-baseline-20261205-r2`: original javac,
independent census of all 65 production declarations plus 40 observer declarations,
complete generation and zero Rust errors. Guards/reaping pass. Result SHA256
`a918883e96885dcf257b07f2d4c745826e153e83d624f750945d0da364203dfc`.

The fixed diagnostic at
`/big/temp/java2rust-codec-hex-observer-v3-parity-20261205-r2` now completes BOTH
Java and native runs successfully with 12,150 rows and empty stderr. Exactly
12,136 rows match. Four wrong-type cast paths account for twelve wrapper/message/
cause-text differences; they require authenticated class-origin cast formatting.
Two static String decode rows differ because native still emits generic null text
instead of the source-bound String.toCharArray invocation diagnostic. Result status
remains FAIL_RANKING_DIAGNOSTIC_PRESERVED; no tolerance, filtering or generated
algorithm changes are applied. Guards/reaping pass. Result SHA256
`2db0c8fb7ab2230dc02f0c0b180108caf36e539b2351eac940246797fbf55d08`.

Next repair these two concrete message contracts, then repeat full comparison.
Whole-class parity and body admission remain unfinished. Preserve the existing
native assurance gates, the original ten-file scope, shared-runtime/data audit
requirements and the unrelated unverified array-erasure candidate. The earlier
checkpoint below is historical; its native abort is repaired by this batch.

## Latest verified checkpoint: carrier borrowing (2026-12-05)

Component `/tmp/java2rust-codec-hex-carrier-borrow-component-20261205-r5`
passes 28 compiler contracts and three native hosts, with actual
`RUST_MIN_STACK=8388608`, equal final source guards and all children reaped.
Result SHA256 `609db91ea048174951bbf44ed13f0b0564331818e85db359568d99b8d96e4c7d`.
Normal CLI `/big/temp/java2rust-codec-hex-carrier-borrow-build-20261205-r5/target/debug/new-java2rust`,
SHA256 `5e4e8305b0b5062d75bcb4dfd5ea26c3b015d7b332cd3cf7f5e33f1473611984`;
regular rlib SHA256 `1f87ca0c0c756af72748d22eae8e7ae3088768d9b90b4c10de2613c18ad0b8af`.
Native tests cover temporary/named/nullable ByteBuffer arguments, evaluation order,
factory failures, Map getter state/identity/replacement, backing/view cursor and
facade receiver preservation. Staged headers and validated redundant nominal
metadata are preserved; Native/Mapped identity reuse follows existing null recovery.

`/big/temp/java2rust-codec-hex-observer-v3-baseline-20261205-r1` passes original
javac, independent census of all 65 production declarations plus 40 observer
declarations, all eleven-file generation and whole generated Rust compilation
with zero errors. Guards/reaping pass. Result SHA256
`568b40f063c74eaa5f47c37f8e832ff447d4f8d950379a4e82f33ba609827f55`.

First fixed diagnostic execution
`/big/temp/java2rust-codec-hex-observer-v3-parity-20261205-r1` builds the native
executable but fails runtime execution: 11,773 native rows, 11,771 matching Java's
corresponding prefix. Two null-alphabet NPE text rows differ (`Java null receiver`
versus `Cannot load from char array because "<parameter4>" is null`). It then lets
UnsupportedCharsetException escape the correct RuntimeException catch because
native charset factories/catalog lack its qualified class identity and ancestry.
Java completes 12,150 rows; the remaining 377 rows are unverified natively.
Result SHA256 `a801359daee138b188b2ae0c178b2f95d86330a1aa4efd2e77fa6b02d72c3874`;
final guards/reaping pass. Native source/dep-info and ELF linkage checks run;
recorded libraries are libgcc_s, libm, libc and the Linux loader. This diagnostic
is not whole-class parity or body admission, and existing acceptance gates remain.

Next repair exact JDK charset exception metadata/factories (qualified-only catalog
entries, preserving SOURCE lookalikes) and source array-load null diagnostics
without changing the already-correct array/index evaluation order. Then compare
the entire observer. Cast-origin metadata, ByteBuffer Object transport and remaining
runtime/data/body admission stay explicit; Hex remains incomplete. Preserve the
unrelated unverified array-erasure candidate. The earlier failed gates below are
historical preparation, not current success claims.

## Expanded observer baseline and next repair (2026-12-05)

`/big/temp/java2rust-codec-hex-observer-v2-baseline-20261205-r1` is terminal
FAIL_DIAGNOSTIC_NOT_ACCEPTANCE, with final guards equal and all started children
reaped. Result SHA256:
`663008aefbd51ca6712db1685565dc229b3e7f1545fe0cb2d469946b40269452`.
The authenticated R11 producer generated all eleven inputs: the untouched ten-file
production packet plus observer v2. Original javac and independent census pass:
65 production declarations, plus two observer types, one field and 37 methods.
Rust compilation reports exactly two E0423 errors, both in the observer's
`buffer_backing_relations` method: read-only/direct temporary ByteBuffers are
converted to `Some({ let _java_value = bound; &ByteBuffer })`, incorrectly
replacing the retained stateful value with a synthetic facade marker.

The required rewrite is to retain the staged owning header and pass `Some(&bound)`
for the duration of the invocation. This is a conversion contract repair: storage
and borrowed signatures already express the correct ownership and lifetime.
Prove exact selected native value ABI before ordinary borrowing, preserving
independent null/ownership adapters, SOURCE/binder/backend exclusions and genuine
synthetic-unit facade behavior. No ByteBuffer spelling-only exception or generated
algorithm patch is acceptable. A focused original-Java probe passes; native
verification of the repair is pending. The first carrier-borrow component run
(`/tmp/java2rust-codec-hex-carrier-borrow-component-20261205-r1`) ended
FAIL_PRESERVED with equal guards and all children reaped: twelve preservation
contracts pass, while two new positive alias tests reject the valid native pair.
The concrete rejected premise was `Staticness::Instance`; current builtin family
lookup keys use `Unknown` alongside an explicit executable `BorrowedSelf` ABI.
The corrected proof accepts that legacy key only with the positive borrowed Rust
receiver; new negatives exclude explicit static, associated and free functions.
No normal producer or native execution was built after the failed compiler gate.
The second component run (R2) is also terminal FAIL_PRESERVED, with twelve
preservation tests passing and three positive witness tests failing; guards and
reaping pass. No normal producer/native build followed that failed gate. Cheap
public metadata diagnostics against the authenticated R11 library then identify
two further concrete mismatches: qualified lookup selects the short-owner ABI
row, and qualified/imported owning slots render JavaNioByteBuffer/ByteBuffer even
though the runtime defines that exact type alias. Evidence:
`/tmp/codec-hex-alias-proof-diagnostic/RESULT.json` and
`/tmp/hex-alias-r2-facts-render-diagnostic.txt` (historical compiler metadata only).
The candidate now normalizes only the authenticated selected row owner while
comparing every other ABI/key field, and canonically renders the default native
qualified ByteBuffer after SOURCE/mapping/backend guards. Physical equality
remains mandatory.

The metadata census at `/tmp/native-alias-metadata-census/RESULT-r4.json` finds
exactly one eligible qualified/imported family: ByteBuffer, with 19 witness
spellings. A real historical source-producer probe shows a bounded type variable
named ByteBuffer can retain its raw name and reach the old facade conversion
family. The candidate therefore adds ByteBuffer to existing original-BinderId
alpha preparation. Real class/method/constructor and cast regressions check scoped
identity, replay, preserved qualified JDK references and rejection of prepared
binders by the native alias proof. A dynamic family census test requires explicit
scope review when that eligible family changes. The existing original declaration
census covers all 105 declarations across the eleven inputs and has zero lexical
type parameters; this scope repair does not widen the owned observation protocol.
The historical bounded-native-class Rust trait-bound failure is separate and is
not claimed repaired by alpha hygiene. R3 passes all twenty compiler contracts and the normal build, but its new native
fixture still fails generated compilation with three E0423 markers. It is terminal
FAIL_PRESERVED with equal guards and all children reaped. Result SHA256:
`f3b3d88bb49fb06dff17249642936b88c89249ef5240dae3bead7c9c5698e04e`.
R3 CLI SHA256 `26664e9d79774a6178de32f999f6d404340cf7b85a9503c3d724befad1fa367b`,
regular rlib SHA256 `ba09aebbdc02eb25f586ed249787a6041be8eccd685d7a923aced02fdab8d3d5`.
This failed cohort is not acceptance evidence.

Cheap source-derived R3-library diagnostics identify the remaining real caller
mismatch: factory slot nominal=None, while the solved nullable formal retains
nominal=Some(ByteBuffer). Both name the same independently validated native owner.
The candidate now reconciles only this redundant nominal metadata in comparison
clones; foreign/binder/generic nominal descriptors and physical differences still
reject. Original physical-render equality remains mandatory. New source-solved
signature and authentic owned-source lowering regressions cover the actual fixture,
including statement/local/liveness context, rather than only manual slot shapes.

A separate public source-derived Map getter counterexample shows an already checked
native ByteBuffer reference being discarded in the borrowed-element consumer,
because its identity flag admitted Rust-crate mappings only. The candidate carries
a private typed Native-or-Mapped identity receipt into that final view conversion.
It preserves existing carrier null projection, recovery and unwrap first, and does
not adopt the historical Source-name identity fallback. New tests cover required
and nullable references, both alias directions, actual getter/formal slots and
source/binder/backend/physical exclusions. The native fixture also checks getter
cursor state, retained identity and replacement; original Java reports zero.

Current-profile owned protocol-only preparation for the small getter probe passes:
`/tmp/codec-hex-getter-original-r3/RESULT.json`, SHA256
`74f3ad5f1feab3fe39d68f3d900a0d3cecd45e69bbc90192686df51539232005`.
The JDK Map declaration return V erases to Object; its instantiated/logical result
is ByteBuffer, not a new source binder. No observation channel/profile was widened.
This is preparation, not native execution or parity. The integrated R4 candidate
runs 28 compiler contracts and three native hosts before broad observer checks.
R4 is terminal FAIL_PRESERVED with equal guards/reaping: 27 compiler tests pass,
including both authentic owned-source lowering regressions, and one negative test
panics because it assumes an erased destination must use BorrowedElement. The
actual valid planner route is OptionalRustBorrowedFacadeReturn; no native identity
receipt was granted. Result SHA256:
`1b878cfe26bfccb8975dcdf3cb4f0c541e4e95a48c002c8ac69c00b459b24e60`.
The candidate corrects only that negative test to assert absence of the selected
identity receipt across valid route choices. Production code is unchanged by this
recipe correction; normal/native stages did not start after R4's compiler failure.
Fresh R5 verification remains pending.

A read-only audit of a real nullable getter finds no additional double-borrow
failure. Its existing OptionalProjected loan survives normalization and selects no
extra target-view adapter; required-target recovery remains separate. Evidence:
`/tmp/codec-hex-nullable-getter-r3/RESULT.json`, SHA256
`5e8eac1fffcbb0706ba3a714c5b9b1131babbb3babf4ff4b3045614d7621a537`.
No extra production change is inferred from an untagged synthetic counterexample.

The current v3 observer is preserved under
`scripts/corpus-observers/CodecHexOracle.java`, with a thin native bootstrap at
`scripts/corpus-observers/codec_hex.rs`; that native bootstrap has not executed.
V3 changes only ten known-null constructor message reports to use the existing
UTF-16/null-aware text reporter, distinguishing Java null from a String containing
"null". It retains all 12 constructor paths, six CharEncoding public fields,
interface entry paths and 12,150 rows. The exact v2 bytes remain in the guarded
baseline's staged observer. V3 SHA256:
`329b3db520e8e737f34394283c08597a369963be888b2f8300996f180b4e54c1`.
Fresh original-only preparation:
`/tmp/codec-hex-observer-v3-original-20261205-hbz1we81/RESULT.json`, SHA256
`6ba56097eb64a5b44cbeb8b1da1e75df453b7ebaa4f8d76d33b4bb08fb50e8b6`.
Two original runs are byte-identical to each other and to v2's recorded stdout,
with empty stderr and unchanged source/staged/JDK guards. The fixed diagnostic
lane pins this new hash; twelve Python guard tests pass. This is preparation,
not native execution or body admission.

The observer-inclusive packet correctly gives `Hex.new_charset` an optional
Charset argument and retains legal null construction. This closes the earlier
production-only signature concern at the generation boundary; execution remains
unverified. Independent emitted-body review found no escaping observer lambdas
or additional proven reporting-helper defects.

Selected-body admission review of the production-only R5 output traces all 26
unmodelled-call and 59 unsupported-upcast markers to shared support, with no
identified production-body use. The 160 type markers are literal `Box<dyn Any>`
occurrences (136 shared, 24 synthetic interface clone glue). Nine of eleven no-op
markers are legitimate clone bodies; two are unused synthetic String constructors.
Actual Hex uses native digit conversion, charset factories, buffer operations and
real interface dispatch. This bounded review does not waive counters or constitute
whole-corpus admission. The confirmed runtime mismatch remains wrong-type array
CCE formatting forwarded by Hex's original exception wrappers. ByteBuffer's
complete Object class/operation provider is absent, but no current dispatch failure
has been inferred solely from that absence.

Finite JDK origin preparation:
`/tmp/codec-hex-origin-evidence-20261205-v8ucnbvt/RESULT.json`, SHA256
`1122cda0f451cacaa6c8c55959bae395b05f0d99703c0dd3ae3f1e74c56c961f`.
Two identical 19-row runs with unchanged java/javac/modules/release hashes observe
all eight primitive types, eight primitive-array types, String and Object in
java.base with null classloader, plus an explicitly declared nested source control
in the unnamed module with loader name app under the recorded ordinary classpath
launch. This is original metadata preparation only, not a widened owned protocol
or native parity. A future origin formatter must require an explicit deployment
profile and exact emitted source membership, never infer origin by spelling or
mistake missing metadata/payload for a proven Java cast failure.

## Current verified checkpoint: nullable facade receivers and callbacks (2026-12-05)

`/tmp/java2rust-codec-hex-nullable-plain-component-20261204-r11` passes
19 compiler contracts and seven native cases across five standalone hosts.
The actual environment includes `RUST_MIN_STACK=8388608`; final source guards
are equal and every started child is reaped. Result SHA256:
`67f46916c23cf6e29eea796cb8b7c09ad7240d8c2acc10b3b938f5302e71fc09`.
Normal CLI:
`/big/temp/java2rust-codec-hex-nullable-plain-build-20261204-r11/target/debug/new-java2rust`,
SHA256 `7dc9ddb33e70ae436da2a10f0a16641f82752a8e3cad9316603bc7a320383882`.
Regular rlib SHA256:
`8a3e308856d6702ff3b8b420a6b2f106210e82626e025e59ed67aae2ddb98fbe`.

Nullable native facade receivers now retain their physical header before
argument evaluation, release temporary source-owner locks before reentry, and
check null after arguments even when the facade callee returns a plain Rust
value. Exact source-field diagnostics stay scoped to the receiver failure.
The native probe covers instance/static receiver rebinding, effectful casts,
old-null receivers, throwing arguments, all six standard Charset names,
concatenation and null library arguments. Callback exception completion is
independent of the creator's completion context.

The shared capture walker now traverses structured statements with the real
capture accumulator and lexical scopes, including resources, catches, finally,
loops and constructor arguments. Escaping Charset callbacks retain owned
parameters. Native functional-object conversion records its completed physical
slot and plain completion with a dedicated marker: no duplicate optional wrapper
or extra caller `?`, while source constructor failure still propagates before
assignment. The new native constructor probe verifies identity, failed-assignment
preservation and deferred callback invocation. Exact selected static-field keys
and authenticated no-default Appendable/IntSupplier interface descriptors are
also covered, without broadening class-initialization readiness tables.
Independent read-only reviews found no concrete defect in the capture/marker
contracts; that review does not replace execution evidence.

Fresh `/big/temp/java2rust-codec-hex-current-20261204-r5` verifies all ten pinned
production files, original javac, independent census of 65 declarations
(8 types, 13 fields, 12 constructors, 32 methods), complete generation and whole
Rust compilation with zero errors. Final guards/reaping pass. Result SHA256:
`7d1f34aac93e7401ef485095954f747046eff18bf0a02a1d0cec2634469de121`.
This is compilation evidence, not whole-class execution or admission acceptance.
Raw shared-scaffold counters remain nonzero: 160 unmodelled types, 26 call sites,
11 no-op facade methods, 59 upcast conversions. All unsupported statement/member/
expression and stubbed-constant counters are zero. Do not waive these counters
or infer that they are harmless without a declaration/body/runtime audit.

Expanded observer v2 original-only preparation is retained at
`/big/temp/codec-hex-observer-v2-original-20261204-r1`:
12,150 identical rows in two original-Java runs, guarded production sources,
observer SHA256 `c236e5948134815982e99f96378f95c8b0eff2fa28e4c71145b8006015d4fd29`,
stdout SHA256 `3e566ea1c637d9828fca0e1dca8c819e4b31d38efb1ffba39457227a4c9b0913`.
No native observer parity is claimed. New coverage includes backing-array identity,
view offsets/mutation, buffer state after alphabet failures and malformed decoders.

Next run the full observer generation/compilation baseline with the authenticated
R11 producer before repairs. Audit actual failures and admission counters rather
than relaxing the paired runner's zero-gap gate. Outstanding whole-Hex requirements
include cast diagnostics with authenticated origin metadata, complete ByteBuffer
Object transport, charset deployment/data review and all-callable runtime parity.
Legacy nonemitted summary constant guesses remain unresolved. No new complete
BinaryCodec/RNG/Ranking parity run is claimed. Preserve the unrelated unverified
array-erasure candidate outside this batch. Hex remains incomplete.

## Historical checkpoint: constant consumers and whole-closure compilation (2026-12-04)

`/tmp/java2rust-codec-hex-constant-consumers-component-20261204-r6` passes
44 compiler contracts and ten native cases across nine standalone hosts, with
`RUST_MIN_STACK=8388608`. Final guards are equal and all started children are
reaped. Result SHA256:
`956eba9c76deb353c0e236f435143a296bee281b5af1e1b018527e4687418a8f`.
Normal CLI:
`/tmp/java2rust-codec-hex-constant-consumers-build-20261204-r6/target/debug/new-java2rust`,
SHA256 `26d6130eaf196636d0bd122c8a4c6025012bf7453e152d1595e8e9882a3922a7`.
Regular rlib SHA256:
`5aabdc1cca3cb8d48c297890098fa1e5025777501c76b3e0f45a12667340b07e`.

The independently retained declaration product now drives controlled symbol
preparation, class initialization, initializer copy layouts, signature/shape
planning, usage and lowering. A fresh immutable phase frame validates the
current program against its independent preparation receipt; pending metadata
remains a refusal, never a fallback to syntax guesses. Java constant variables
remain distinct from Rust associated constants and interned String materialization.
Nonconstant static String aliases use storage/getters and initialization ordering.
Boxed numeric field initializers use ordinary slot conversion, preserving boxing
and cached identity. The new native probe checks alias ordering and identity,
boxed initialization, recursive prepared-null reads, unpaired UTF-16 constants
and a nonconstant conditional initializer. Previous nine native cases also pass.

Fresh whole-Hex measurement `/tmp/java2rust-codec-hex-current-20261204-r4`
passes original javac, independent census of all 65 original declarations
(8 types, 13 fields, 12 constructors, 32 methods), generation of all ten files,
and complete generated Rust compilation with **zero errors**. Guards and child
reaping pass. Result SHA256:
`c48ff54739d3a249a96c8081f83f9b0e626969b9d308750fe5fb9be0440fcc24`.
This is whole-closure compilation evidence, **not execution/parity acceptance**.

A separate source audit found that legacy declaration-fact producers still fold
nonemitted Source summary fields syntactically; downstream summary facades can
therefore mistake a runtime initializer for a constant. This batch does not
claim that global summary path repaired. The complete Hex packet emits all its
production owners, and independent review found no corresponding bypass in its
owned constant-consumer paths. Keep the summary frontier explicit and repair it
as a coherent producer/consumer contract, retaining NotConstant decisions and
requiring actual native storage/initialization for runtime owners.

Next: repair nullable facade receiver invocation independently of the callee's
Rust return ABI, with exact field diagnostics, argument evaluation order and
callback completion scope. Then finish cast-origin diagnostics, ByteBuffer
Object transport, full Hex observer/native parity and runtime/data/admission
review. All six mandatory charset semantics and the recorded deployment profile
remain acceptance requirements. No new complete BinaryCodec/RNG/Ranking parity
run is claimed; the unrelated array-erasure candidate remains unadopted.
Hex remains incomplete.

## Previous array assignment and constant bridge checkpoint (2026-12-04)

`/tmp/java2rust-codec-hex-constant-assignment-component-20261204-r2` passes
34 compiler contracts and nine native cases across eight hosts. Final source
guards and process reaping pass; standalone hosts use `RUST_MIN_STACK=8388608`.
Result SHA256: `1915809780c9c02192ff3e6f38a13d5011361dbe6142a0dd34a431551c8fe9d3`.
Normal producer:
`/tmp/java2rust-codec-hex-constant-assignment-build-20261204-r2/target/debug/new-java2rust`,
SHA256 `f3281ea6847a833180091719c310f72a2c38ac96649021a0298005ed5e04201b`.
Regular rlib SHA256:
`8072a230418d48e3896aaacf8dc9aac6fea5f90b8cedbf6a72eec9b4daa1a8df`.

The new array assignment probe verifies that checked Object-to-array recovery
retains its physical header through local reassignment, return and reuse. It
checks alias mutation, identity, null, wrong-class failure and single operand
evaluation. The existing eight native cases also pass. The fix consumes the
completed producer's physical slot and preserves it when rebuilding result
wrappers; it adds no replacement array allocation or payload copy.

The separate declaration product is now captured before raw TYPE binding and
retained independently in the preparation receipt. A borrowed current-field
view validates the exact program continuation, independent expected execution,
complete source/path/role universe and original field bijection. Queries use
actual owner/field membership. Tests cover preparation, merge, empty Summary
units, preserved-ID mutations, copied fields, foreign metadata and context
replacement. Missing metadata and derived-field queries remain explicit
frontiers, never implicit Runtime classifications. TYPE success alone grants no
constant authority. Initialization/emission consumers are **not yet wired**.

Fresh whole-Hex measurement `/tmp/java2rust-codec-hex-current-20261204-r3`
passes original javac, the 65-declaration census and generation of all ten files.
Whole generated compilation now has **one error**: the legacy classifier emits
`CharEncoding::UTF_8` as an associated constant. Both previous array adapter
errors are gone. Final guards and process reaping pass. This remains diagnostic
evidence, not whole-class compilation, native parity or completion acceptance.

Next: thread the independently retained constant product through specific
symbol-preparation/class-initialization producers and their settled copy layout,
then signatures, usage and lowering. Keep Java ConstantValue distinct from Rust
materialization: enum constants are not Java constant variables. The known null
Charset, cast-message, ByteBuffer Object-provider and whole-Hex oracle/runtime
audits remain pending. No new full BinaryCodec/RNG/Ranking acceptance run is
claimed. The unrelated array-erasure candidate remains unadopted.

## Previous owning-text checkpoint (2026-12-04)

`/tmp/java2rust-codec-hex-owning-component-20261204-r10` passes all 30 compiler
contracts and eight native cases across seven hosts. Final source guards and
process reaping pass. Actual standalone environment: `RUST_MIN_STACK=8388608`.
Result SHA256: `989453b33e3c8737b10c2c0ea2fdd8de8d52f0c30a8844473cda53357b7b0659`.
Normal producer:
`/tmp/java2rust-codec-hex-owning-build-20261204-r10/target/debug/new-java2rust`,
SHA256 `e5437b9833c6e755ea18a048ed82710219a2070241d7a2bf29bf412497ae61df`.
Regular rlib SHA256:
`930305df9626b1ac2d22c4c37c255b0cec40aaf592ad8333dc7ea2a55c8589a3`.

Verified native cases cover typed String byte factories, reentrant field-array
snapshots, lexical Object super text with owning identity and virtual hash,
guarded String casts, ByteBuffer views/state/backing aliases, Character digit
and checked unboxing, and both existing buffer-wrap cases. The original Java
oracle remains separate; native callers disable Java discovery at execution.
Production repairs preserve source/interface/hierarchy text dispatch and field
initializer exception propagation. Java methods literally named `hash_code`
remain distinct from Object's `hashCode`, including Rust spelling collisions.

The fresh whole ten-file Hex measurement is
`/tmp/java2rust-codec-hex-current-20261204-r2`: original javac and independent
65-declaration census pass; all ten files generate; whole generated compilation
still fails with three errors across two families. Two errors occur in the
ordinary and owning-companion copies of `encode(Object)`'s byte-array cast,
whose logical/physical allocation bridge is not preserved. The other is
`DEFAULT_CHARSET_NAME` incorrectly referring to `CharEncoding::UTF_8` as an
associated constant. Final guards and process reaping pass. This is diagnostic
evidence, **not whole-Hex translation or parity acceptance**.

Declaration ConstantValue protocol preparation R6 also passes with all prior
observations unchanged and ten Ranking enum constants retained as explicit
NotConstant. Result SHA256:
`f27058c0b2113e809fabf743d4febf866bb6708d25e2e38656fec244ce9f38da`.
The verified declaration product is implemented; its exact-current-program
handoff and phase consumers remain unwired. Hex's two serial IDs are constants;
its charset-name fields require runtime initialization. Do not reuse the old
syntax-only static-final classifier as declaration authority.

Remaining work includes the two compilation families, null Charset behavior,
cast exception messages, complete ByteBuffer Object behavior, full native
oracle adoption/runtime audit and preservation checks. Previous BinaryCodec,
RNG and Ranking deliveries remain historical receipts; no fresh full acceptance
rerun of those corpora is claimed here. The unrelated unverified array-erasure
candidate remains separate. Hex remains incomplete.

## Historical initial verification

Status: repairs in progress; the complete batch has **not passed** and Hex has no
native parity or completion claim. See the [entry audit](commons-codec-hex-entry-audit.md).

Normal producer built successfully in 8m23s from the frozen source at
`/tmp/java2rust-codec-hex-boundaries-component-20261204-r1/source`.
CLI: `/tmp/java2rust-codec-hex-boundaries-build-20261204-r1/target/debug/new-java2rust`,
SHA256 `6fedc210796e289ee312a446b7408be7f77c450c80f96e928bc6f9674fb095d7`.
Regular rlib SHA256:
`cc6f1b30d39b68a3755f124cb0833d6690f5ed94ebf09c3cfaf1de538b25cf0d`.

The full `native-codec-hex-native-boundaries` component stopped at the String
host with `FAIL_PRESERVED`. Final guards are equal and all started children are
reaped. Result SHA256:
`0c8f955c3be6cb9d653edd675b649f20732aa5a25bd9940c4a0a22b980fc7f6f`.

| Check on this producer | Observed outcome |
| --- | --- |
| New buffer view/cursor/backing/alias/exception probe | One native case passes, 35.58s |
| Guarded String cast probe | Fails whole-crate Rust compilation at native getBytes result assignment |
| Digit/unboxing/order probe, diagnostic continuation | One native case passes, 92.27s |
| Existing buffer wrapping/backing/range regressions, diagnostic continuation | Both native cases pass, 27.02s |
| Compiler selector contracts | Not run: the complete batch stopped before its compiler lane |

The continuation used the same authenticated normal CLI/rlib with a reviewed
uncompiled verifier-cohort delta, not a rebuilt or guessed target. Its checkpoint
is `/tmp/java2rust-codec-hex-boundaries-tail-component-20261204-r1`, result
`PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE`, SHA256
`e528d55b81609b586e5816a673606ec2250e9090652234367a41c723f16dd508`.
Its final guards and process reaping pass. This subset does not relabel or replace
the failed complete batch. Actual standalone test environment includes
`RUST_MIN_STACK=8388608`.

Independent digit-leaf preparation additionally compares all 65,536 UTF-16 units
at radices -2 through 38: 2,686,976 exact JDK19/Rust values match. Byte-stream
SHA256 `aac1173dd52b3f0b2f08b7fb242b0fc65533f1685841ab9c60cf0446e9ad66e0`;
scratch `/tmp/character-digit-leaf-c7igaas9`. This complements the actual translated
probe; it does not prove selector/backend authority, which still needs its units.

## Newly exposed factory contract

The guarded cast now uses the canonical JavaString header and retains the erased
source. Compilation next fails because a typed-only local is declared `Vec<i8>`
while `java_string_get_bytes_result` returns `Arc<Mutex<Vec<i8>>>`.
Preserved fixture output:
`/tmp/java2rust-codec-hex-boundaries-build-20261204-r1/tmp/new_java2rust_batch_native_string_guarded_cast_1796396037801360542/out`.
No generated code or fixture was changed to obtain this diagnosis.

The audit traces three contracts to repair together:

1. Publish the selected native getBytes operation's actual owning-array result
   shape, independently of whether byte-array casts/erasure occur in this packet.
2. Register exact qualified `java.lang.String` ABI/allocation facts as well as
   `String`, preserving source/backend vetoes and actual Rust-path matching.
3. Distinguish an already-owning factory result from a raw Vec factory. Register
   `[B]` on the existing header without double wrapping or payload copying.
   Preserve selective primitive-array descriptor policy for raw producers.

Cover typed-only local, field, return and argument consumers, both getBytes
overloads, nullable inputs, aliases and source/foreign decoys before rerunning
the complete batch. Forcing an Object array cast into the reproducer would hide
this missing producer/signature contract and is not an acceptable repair.

## Subsequent architecture work

Static-final classification must distinguish Java constant authority from Rust
materialization. The existing value fold does not prove both ternary branches
constant and cannot make boxed variables Java ConstantValue fields. Original
javac FIELD-use observations already contain exact target constant metadata, but
unreferenced declarations need a separate verified declaration product. A proposed
declaration-only channel, current-phase plan and all consumer sites are recorded
in `.tmp/codec-hex-entry/static-constant-plan.txt`. No protocol/product implementation
or protocol-only PASS is claimed yet. Independent declaration preparation retains
all 13 fields and all 44 callable descriptors, with nine eligible static-final
primitive/String declarations; only the two exception serialVersionUID fields
have ConstantValue. Receipt:
`.tmp/codec-hex-entry/static-constant-declaration-preparation.json`.

Lexical Object.super.toString still needs exact selection, owning companion demand
and virtual hash effects. Reuse existing canonical owning companions. Native
ByteBuffer Object transport also needs admission of its four real runtime kinds
if the complete provider protocol is used; content equality/hash must not be
replaced with identity. Detailed preparation is saved under `.tmp/codec-hex-entry`.
These are implementation tasks, not inherently untranslatable Java constructs.

No BinaryCodec/RNG/Ranking preservation rerun has been performed for this batch.
No new batch commit or whole-Hex admission has been made.
