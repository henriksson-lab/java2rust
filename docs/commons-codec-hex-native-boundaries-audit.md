# Hex native boundary batch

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
