# Known compiled Charset boundary, 2026-12-05

Current entry audit (2026-12-06): the authenticated producer whose compiled inputs
match `ce265cf` generates
the complete known-subclass packet, but native compilation still fails at one
SOURCE-header-to-builtin-Charset argument. A separate original-Java replay passes
all seven expected rows. Owning roots and factory/coder transport remain open;
see [the coordinated rewrite audit](commons-codec-hex-charset-root-entry-audit.txt).
The measurements below are historical.

Latest verified measurement (2026-12-06): the
[constructor effects checkpoint](commons-codec-hex-charset-effects-checkpoint.md)
records complete ordinary Hex compilation and 15,935 exact Java/native rows.
The known SOURCE Charset diagnostic still fails with five errors; constructor
Result disagreement is repaired, but base execution and owning dispatch remain open.

Native support for directly constructed SOURCE Charset subclasses is not yet
proved. This is a reachable Hex input boundary, not arbitrary future provider
loading: Hex(Charset) retains the object and its encode/decode methods consume it.

Current implementation entry plan and repeatable original constructor/state probe:
[Charset base entry after the Number reference repair](commons-codec-hex-charset-base-entry-plan.md).
Its eight-row original-JDK preparation passes with guarded inputs and complete
child reaping. It is not native translation or parity. The preceding Number batch
passes eight compiler and six native/preservation cases, as recorded in its
[checkpoint](commons-codec-hex-number-domain-checkpoint.md).

The current native value is a Copy pooled builtin descriptor; String conversion
selects a native profile by name. No retained SOURCE owner/factory callbacks or
Charset external-super carrier exists. These are implementation gaps requiring a
representation change, not reasons to call the feature inherently untranslatable.

## Authenticated original-Java preparation

Reusable thin caller: `scripts/corpus-observers/CodecHexKnownCharsetOracle.java`,
SHA256 `d5293a9d0177ac61c9f15b697066706e244003a03f50e1a312f14417d4870a07`.
It constructs a known compiled Charset subclass with `super("UTF-8", null)`;
both factories increment counters and throw the same Error sentinel. No encoder,
decoder or Hex production algorithm is substituted by this caller.

Original JDK19 run:
`/tmp/codec-hex-known-charset-preparation-20261205-r3/RESULT.json`, SHA256
`1b15b866b35ac02fa607125d4b19c32fb510675d59f3c84991d058d51aabc8f6`.
Original classes come from the authenticated R9 baseline; actual classpath bytes
were checked before and after. Source and census hashes, commands and output
hashes are retained. The renamed reusable caller exactly reproduces the initial
scratch caller's output. **This is original Java only, not native translation or
parity, and the caller is not registered as a passing native test.**

```text
identity=true
empty-decode=0,0
empty-encode=signal,1
byte-and-string-encode=signal,4
byte-decode=signal,1
buffer-decode=signal,2,2
buffer-encode=signal,5,1
```

Hex retains the exact custom object even though its canonical name is UTF-8.
Builtin JDK String fast paths test object identity; canonical-name substitution
would incorrectly skip custom factories. Empty decoding skips the decoder
factory, while empty encoding still invokes the encoder. On failure, ByteBuffer
input has already been consumed. The caller asserts exact Error identity.

Reproduce using the existing baseline's original classes:

```sh
JDK=/usr/lib/jvm/java-19-openjdk-amd64
BASE=/big/temp/java2rust-codec-hex-getter-super-baseline-20261205-r9
PROBE=/tmp/codec-hex-known-charset-replay
mkdir -p "$PROBE/classes"
"$JDK/bin/javac" -encoding UTF-8 -cp "$BASE/java-classes" -d "$PROBE/classes" scripts/corpus-observers/CodecHexKnownCharsetOracle.java
"$JDK/bin/java" -cp "$PROBE/classes:$BASE/java-classes" CodecHexKnownCharsetOracle
```

## Next native entry gate and whole-path plan

The first authenticated native packet has now generated and failed compilation;
see the entry evidence below. There is no native execution or parity result for
this subclass. Keep every SOURCE declaration, including contains and factories.

Concrete protected base constructor is `(String,String[])V`; abstract operations
are contains(Charset), newEncoder() and newDecoder(). Newly introduced concrete
factory return erasures are java.nio.charset.CharsetEncoder and CharsetDecoder.
There are no lexical method/class type variables and no successful factory-return
value operands in this caller: both factories unconditionally throw. Their declared
return types still require census and admission. Before any owned observation
profile widening, census the complete actual packet and return operands, then run
authenticated protocol-only preparation. No widening has been performed here.

A correct native rewrite needs a builtin/SOURCE Charset reference carrier, genuine
base-constructor state, retained canonical SOURCE owner and checked factory
endpoints. String consumers must select builtin identity fast paths or invoke the
actual SOURCE factory before encoding/decoding, preserving null and empty ordering,
Error identity and buffer state. SOURCE casts/fields/arguments/returns and runtime
metadata must carry the same header; changing only the consumer or inserting a
name table does not supply executable dispatch. Successful custom coders additionally
need encoder/decoder state and loop protocols. Do not silently use the builtin
UTF-8 algorithm just because a custom object has that name.

Known compiled callbacks are native implementation work. Executing a new provider
whose Java implementation is supplied only after translation is a separate open
world capability with absent executable input. Neither boundary authorizes a JVM,
JNI, Java subprocess, fake original exception, successful no-op or placeholder.
Finite builtin profile evidence cannot certify this directly constructed subclass.

The completed getter/super batch and finite V5 parity are preserved in
`commons-codec-hex-getter-super-checkpoint.md`; whole-Hex completion remains open.


## First native entry evidence

`/big/temp/java2rust-codec-hex-known-charset-baseline-20261205-r1/RESULT.json`, SHA256
`1f5f8a512a878e03ae5ef4c99c1f2e0c4cd66a30c1fd4586e5e61aa439bb0905`:
FAIL_DIAGNOSTIC_NOT_ACCEPTANCE, final guards equal, all children reaped. The actual
normal R9 CLI is SHA d4143d72bf9878b1633f8d819176135f7cb36022b8386466b8ba1f44702aa498.
Compiled inputs are unchanged; exact reviewed documentation/observer/tool deltas
are recorded separately. Original javac and census pass: 65 production declarations
plus 11 probe declarations, all eleven inputs. Census SHA256
`be3e295c7b8e33e9eb8728667f8e10c76e004e44f1a32445772fa28e25b38ae1`.

Actual generated owner `CodecHexKnownCharsetOracle_Known` has only two counter
fields, no Charset base state. Its constructor emits an unsupported-super error;
its upcast into Hex(Charset) emits a class-hierarchy-lowering error. SOURCE class
initialization also rejects ChangedHierarchy. These are native implementation
boundaries, not evidence that executing Java was necessary.

The ChangedHierarchy label does not prove source drift: initialization planning
rebuilds legacy name scopes without the owned observations, and java.nio.charset.*
is absent from the finite namespace catalog. Both raw/current header binding can
fail there despite exact unchanged sources. Preserve authenticated superclass
selection into initialization planning, independently certifying native base
initialization; do not bypass the guard or infer class absence from the catalog.

The 21 compile errors include fourteen unrelated probe-only AssertionError(Object)
constructor repairs, plus duplicate Charset.to_string facade declarations and
constructor/initialization Result mismatches. The first generated Charset facade
has unimplemented name/text methods; it is not an executable SOURCE carrier.
Named CharsetEncoder/CharsetDecoder result facades were emitted, which proves
neither successful coder transport nor native factory execution.

To isolate the Charset boundary, the authored thin caller now uses a distinct
Error(String) for assertion failures. Its same(Error) identity check still rejects
these failures; no wrong path becomes a passing sentinel result. Original Java's
same seven rows are reverified in preparation R3 above. The original R1 caller
with AssertionError is retained in that baseline's staged input and in commit
e3d4b0c. No production Java changed, and the wildcard imports remain unchanged so
the namespace-proof loss stays visible. The clean native remeasurement is recorded below.

Actual generation succeeded without observation-profile widening. TYPE transport
already accepts these declared return graphs. If widening becomes necessary,
use the default OwnedBindingAnalysis --per-source-v2 J2S2 request over the complete
packet and authenticated JDK/tool/source inputs; optional --jvm-result-use-v1
preparation is separate evidence. Contains returns boolean Z; constructor aliases
have formal String[] but the actual null remains NULL, not an invented String[]
actual erasure. Throw-only factories have no return operands. No widening is
justified by names alone or by the current failure.


## Clean remeasurement and ownership gate

`/big/temp/java2rust-codec-hex-known-charset-baseline-20261205-r2/RESULT.json`, SHA256
`512ee3c412b95ccd39ba2c7b99a3026007059eb18403509005b6e5a254cf9365`:
FAIL_DIAGNOSTIC_NOT_ACCEPTANCE, seven compile errors, final guards equal and all
children reaped. Same normal R9 producer and unchanged compiler inputs. Current
independent census SHA256
`29832a3cb76b0df467af1f1fe321528ce569c9bccc6ef0b59d6eb3a8171cf35c`:
76 explicit declarations (65 production plus 11 probe), eleven inputs and one
derived analyzed member. All eleven units generated; native execution is unavailable.

The fourteen AssertionError(Object) failures are gone. Remaining diagnostics are
unsupported Charset super construction, Known-to-Charset upcast, the namespace
ChangedHierarchy refusal, duplicate Charset.to_string definitions/ambiguous call,
and constructor/initialization Result mismatches. They require general repairs;
none proves a JVM is needed. The generated owner has no Charset base state and
cannot retain or dispatch its factories through a native Charset reference.

Ownership review rules out a naive global enum containing Rc callbacks. The actual
Known source allocation is Rc<RefCell<Known>>, while Hex DEFAULT_CHARSET uses a
process-wide Mutex<Option<Option<Charset>>>. Adding Rc to the common global type
would make that Rust type non-Send/Sync, even when a particular default is builtin.
Do not move Java static state into TLS, declare a blanket unsafe Send implementation,
or copy an Rc payload into a newly manufactured Arc owner.

Existing JavaErasedStorage::synchronized, JavaErasedValue::synchronized_reference
and JavaSourceInterfaceProjections::synchronized explicitly refuse local owners.
JavaLocalCallback is genuinely local. The TLS array registry retains weak metadata
owners, not a strong-owner execution/lifetime capsule; it cannot solve dispatch.
A token scheme would need missing owner-thread scheduling, clone/drop cleanup,
thread-exit and cross-thread invocation semantics; a thread-check panic is not
Java shared-reference behavior.

The coherent framework direction is separate local/synchronized Charset carriers
and storage/signature/slot-domain propagation, analogous to Number and functional
carriers. Builtin global defaults stay synchronized; local Hex values retain the
actual local owner; synchronized owners can expose local views without identity
change. A local owner cannot be promoted merely because a destination demands it.
Audit static publication and type-wide field constraints before selecting placement.

Use the existing source_protocol_method_call_from_emission authority for actual
owning companions and their Result ABI. A factory callback retains/clones the
original header, releases owner/base/registry loans, then invokes that companion;
calling through known.borrow_mut() would block reentrancy. Separate embedded base
state must not keep an owner backpointer that creates owner/base ownership cycles.
Protected construction retains the actual name String and aliases array; name/
alias validation, lazy alias-set caching and reference-identity fast paths also
need a whole-path design rather than rebuilding/interning values by content.

No representation implementation or profile widening has been made by this audit.
The verified e3d4b0c Hex builtin/profile delivery evidence remains intact; the newly
reproduced compiled-subclass boundary is explicitly unfinished.


Initialization-planning follow-up (2026-12-06): the owned superclass and recursive
SOURCE header transport batch passes 97 compiler contracts, seven native/preservation
cases and two updated constant-helper checks. It preserves native initialization
readiness as a separate gate. See `commons-codec-hex-owned-initialization-checkpoint.md`
for the exact producer/receipts and preserved qualification regressions. Custom
Charset carrier, base construction and factory/coder implementation remain open;
there is no new full Hex/parity or custom-provider execution claim from this batch.
