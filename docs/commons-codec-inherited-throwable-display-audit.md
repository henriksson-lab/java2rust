# Inherited Throwable display: BinaryCodec parity repair

The R6 producer (`32d1602` source batch) passes 42 compiler contracts and ten
native cases. Its complete BinaryCodec packet compiles, but the first exact
6,633-row comparison differs in two rows. Receipt:
`/big/temp/java2rust-codec-binary-entry-20261203-r4-parity/RESULT.json`.
Final guards and child reaping passed. The receipt remains a failure.

Direct Source EncoderException/DecoderException.toString calls produce
`class@identity` instead of `class: message`. The observer correctly calls the
owning Source display protocol. That adapter selects explicit Source toString
first, then incorrectly selects Object's hash-based fallback for an inherited
native Throwable method. The existing inherent fallback does render the native
base, but this is a different executable path. A declaration/body map alone did
not establish whole-path correctness; parity exposed the mismatch.

The bounded repair selects authenticated inherited Throwable text before Object
fallback, preserving explicit Source toString precedence. It must prove current
Source ancestry and the actual emitted native base/header. The owning protocol
retains the original Source owner and snapshots its native envelope without
holding a payload loan across rendering.

Known Source getLocalizedMessage/getMessage overrides need an owning virtual
callback bridge. The borrowed inherent fallback cannot supply that owner for
arbitrary callbacks. This is a native implementation repair, not an inherently
untranslatable Java feature. Such paths must receive an explicit repair
diagnostic in this bounded batch rather than silently using stored-message or
Object text. Neither Codec exception declares or inherits these Source getters.
The same classification governs the inherent and owning protocol paths.

Native terminal eligibility is finite and requires an established default-text
contract. Local JDK19 javap confirms Throwable declares getMessage,
getLocalizedMessage and toString; Exception, RuntimeException, Error and
IOException add no overrides. A native terminal without that evidence is not
automatically treated as the default implementation.

The initial implementation admits only Throwable, Exception, RuntimeException
and Error. IOException remains outside its finite admission table pending an
implementation-contract extension. Replacements of text or getter backends
anywhere in the admitted native ancestor chain revoke the default-text path.

The first display component built but its new fixture exposed another producer
contract mismatch: `expected.equals(child.toString())` inferred an erased result
although emission returned a required logical String. The pure Source display
eligibility/result plan is now shared by emission, physical result queries and
equality operands, before compatibility summaries. Nullable Source overrides
retain their normal ABI. Exact Java method names distinguish Object.toString
from an ordinary Java `to_string` method; native backend and world guards remain
part of the shared contract. The original failed component is preserved at
`/big/temp/java2rust-codec-throwable-display-component-20261203-r1/RESULT.json`.

R2 exposed a legacy collision fallback which generated `class@0` text and the
wrong Rust String type. It is not repaired by merely converting that fake text.
Shared values now use the same exact canonical-header downcast and checked
display protocol as other Source values. A raw collision without a retained
original header reports an implementation repair. The borrowed Rust formatter
also uses the certified Throwable projection directly; an unrelated Java
`to_string` method cannot intercept it. For ordinary non-Throwable raw payloads
with this collision, the Rust formatting bridge reports a missing-header repair
if invoked; owning Java protocol calls remain available. No original Java
algorithm is replaced by these bridges.

R3 compiled the complete fixture, but the semantic alias checker rejected two
transfers which retain original headers: boxing an immutable Arc and erasing a
finite parent carrier whose variants hold shared headers. The checker recognized
mutable-cell cases but lacked a matching immutable/header-carrier receipt.
Object.toString remains conservatively mutating. The repair acknowledges only
binding-derived physical slots and the selected current Source→legacy-Any
conversion, with exact concrete headers or complete current header-backed
variants. Raw payloads, stale or partial source plans, missing signatures and
other Object transports remain rejected. This is not a readonly-name exemption
or a disabled alias gate.

## Verified implementation checkpoint

R5 passed on 2026-12-03:
`/big/temp/java2rust-codec-throwable-display-component-20261203-r5/RESULT.json`.
All ten compiler contracts, the normal build and four native hosts (five cases)
passed. Final guards are equal and all started children were reaped. The CLI
SHA-256 is `17ac56d2ff4acc05a5cf39f05ccbe7f534a30acd6896c03a72ca33d38a149ebd`;
the regular rlib SHA-256 is
`976c6b31522139f54c1a57984ed4f9ee24ad830b8d94652e19ee21cdc0702c01`.
The earlier R4 contract failure concerned the actual hierarchy `EnumView`, now
admitted only behind the exact carrier/variant checks; concrete headers still
require their Native view. Compiler contracts now run first for this cohort to
validate the model before another normal build. No correctness gate was removed.

This verifies the implementation batch. Complete BinaryCodec parity, final
runtime/declaration audit and RNG/Ranking preservation remain required.

Focused coverage must verify null versus empty messages, UTF-16 message units,
original class names, direct and erased display, Source override precedence,
ordinary Object/hash fallback, exact getter signatures and repair diagnostics.
Complete BinaryCodec parity and final preservation remain required.
