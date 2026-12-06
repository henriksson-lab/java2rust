# Owned superclass initialization planning, 2026-12-06

This prerequisite batch passes 97 compiler contracts and seven native/preservation
cases. It repairs authenticated superclass selection and controlled SOURCE header
qualification. It does not implement a Charset SOURCE carrier, base constructor,
factory dispatch or custom coders; Hex remains incomplete.

## Current tested producer

Component `/tmp/codec-hex-owned-init-component-20261206-r4/RESULT.json`, SHA256
`32af3b087ea5cd5fc0bd53a6319cb2d6f65bc5541269d93385917c53a3635b1e`:
PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE; final guards equal and all
started children reaped. The full 97-test census passes (934.34s); the thirteen
priority cases repeat members of that same census. Actual standalone recipe is
`RUST_MIN_STACK=8388608`, serial heavy builds and serial tests.

Normal build root `/big/temp/codec-hex-owned-init-build-20261206-r4`:

| Role | Relative path | SHA256 |
|---|---|---|
| CLI | `target/debug/new-java2rust` | `6bd42a194ef9eeeff27d6acadeadae4367257e6064be8cdadd47d2ca3b6b763e` |
| Regular library | `target/debug/libnew_java2rust.rlib` | `645b7479f4104315bc0e24e92317a05ea6320290876df6413e688ef8044366ea` |

Both original-Java/native getter/super probes pass, including the Child/Fault
qualification case that exposed the first implementation's regression. The earlier
cause-text probe, Codec String production check, two Ranking boundaries and RNG
inherited-default check also pass. No JVM-backed production algorithm is used.
These checks do not substitute for whole-Hex body/runtime admission. The last full
Hex compilation and 15,935-row V5 parity remain the earlier R9 producer evidence
in `commons-codec-hex-getter-super-checkpoint.md`; this R4 producer has not yet been
used for a fresh full Hex measurement.

Two updated owned-constant helper tests also pass on this exact R4 libtest
artifact, with before/after binary hash equality and actual 8MiB stack recipe.
Receipt `/tmp/codec-hex-owned-init-constant-callers-20261206-r4/RESULT.json`, SHA256
`9b9d78a5e1cba2305f2f92e8cd90d9bfe24a15644252654c9dd4768e0b0e9280`.
This separate two-case check is not added to the 97-case census count.

## Authority and operation boundaries

Initialization planning now receives the prepared original TYPE replay from the
actual SourceSymbols context. Explicit owned superclass selection uses the archived
javac SOURCE declaration or CLASS owner. It no longer guesses the parent of an
unchanged wildcard-imported Charset header from an incomplete package catalog.

Owned receipt presence remains separate from usability. Owned freshness failure,
missing selection, wrong owner, changed headers, missing/duplicate declarations or
moved named enclosing ownership cannot retry raw name inference. The caller selects
an explicit compatibility lane only when no owned hierarchy authority exists.
Raw public planning wrappers retain their previous compatibility behavior.

Every named current header and actual enclosing original-ID chain is checked in
the complete declaration census. A CLASS edge yields only an external dependency
name; the usage consumer still requires actual finite native initialization
readiness or a proved empty initializer. The new Charset test specifically expects
`unproved native initialization prerequisite java.nio.charset.Charset`, not a
successful initializer or a false ChangedHierarchy source-drift claim.

SOURCE name qualification happens in the real resolver after sealing. A changed
superclass, ordered interface, bound or nested type argument therefore requires an
exact actual resolver-published program frame. Each changed SOURCE atom is joined
to its original declaration ID and unique current target. Its full published wire,
canonical or binary alias must match without cross-origin collisions. Generic
arity/order, binder positions, arrays, intersections and wildcard variance remain
structurally preserved. Native CLASS QName changes and T-to-String substitutions
remain rejected. Interface planning consumes that same transport proof and binds
only the original header; normalized spellings are not rebound in an ambient scope.

The publication alone is insufficient: an actual but incorrectly qualified
Root.Child.Parent cannot replace original Root.Parent. The exact original selected
SOURCE identity is checked independently. The current proof uses the existing
constructor replay's private resolver publication permit; it is conservative when
no exact whole-program frame/catalogue exists. A future header-only receipt could
expand coverage, but failed current proof must not become guessed permission.

## Preserved failures and related regression tests

R1 `/tmp/codec-hex-owned-init-component-20261206-r1`: compile failure because three
constant-test helpers had not received the new prepared argument; corrected by
sealing and passing their actual owned replay. RESULT SHA256
`71aae3b650291c8ceefd461fa2b4f9eb82207d51b8a83fb5de02c3fd8b6979b2`.

R2 passed all 89 then-selected compiler contracts, but both native probes failed
compilation when literal header comparison rejected resolver-produced nested SOURCE
qualification. RESULT SHA256
`cbfff4959275cacfa3208a5e0dfd15c878680123bdf7be66e7d207e3c5faac68`.
Its actual CLI was `4fcb09850cdb260e4958c56ded84b4a42d759fb3f45ce7cc912962c3f7fb66ce`.
The failure is retained, not reclassified as native execution success.

R3's nine priority tests passed. The broad unit run was deliberately interrupted
after independent review verified the same missing qualification transport in
implemented interfaces and type-parameter bounds. Its full command exited -15;
RESULT SHA256
`45a393328512369b4a2d83ed4e13c6a1167798d79b4b6c4d8d2e5cd7ba59e9b6`.
This was an intentional stop for a confirmed static control-flow regression, not
a reported test assertion failure or an observation timeout. All three failed/stopped
receipts retain equal final guards and complete process reaping.

R4 adds actual bind/prepare/qualify/normalize/seal/resolve fixtures and recursive
transport checks. Cases cover positive wildcard Charset metadata, published SOURCE
qualification, default-interface order, non-initializing SOURCE bounds, generic
children, same-leaf shadows, wire collisions, changed variance/rank/arity, foreign
or copied owners, stale source files, duplicate declarations, moved nested types,
and supplied unowned replay refusal. The direct freshness API reuses the existing
source/tool/JDK validation; no owned observation profile was widened.

## Next architectural batch

The known SOURCE Charset baseline remains a real native implementation gap, as
recorded in `commons-codec-hex-known-charset-boundary.md`. It needs separate local
and synchronized Charset carriers, genuine base name/alias state, retained SOURCE
owners and checked factory/coder consumers. Existing local erased bridges cannot
turn Rc into Send, and moving Java static state into TLS is not a valid repair.

Before adding Charset retention to the provider fixed point, establish a directional
reference-view rule: synchronized consumer demand propagates back before allocation;
a synchronized builtin default may be viewed locally without forcing that local
field and unrelated SOURCE provider to synchronize. Java reference identity and
nullability still alias independently. Existing Alias/Value and native-to-native
RetainedInput edges propagate domain requirements both ways; blindly reusing them
would contaminate Hex.charset from static DEFAULT_CHARSET. A Number-family test
using an existing real sync-to-local conversion is the next cheap baseline before
extending unsupported Charset carriers. No such graph/runtime patch is included here.

A read-only speed audit found no selected process-global environment/current-directory
mutation, but analyses read full JDK inputs and some helpers retain leaked contexts.
Parallel test sharding is not yet verified. A controlled same-binary experiment can
use disjoint exact-name partitions with source/binary guards, 8MiB stacks and complete
lifecycle/verdict checks. This accepted run retains the established serial recipe.

Preserve unrelated unverified array-erasure files/registration and .tmp. No whole
Hex completion, custom-coder execution or complete Commons Codec claim is made.

## Fresh known-Charset packet replay

After commit `daaccc3`, the same authenticated R4 producer was applied to the
unchanged ten-file Hex production packet plus `CodecHexKnownCharsetOracle.java`.
Receipt `/big/temp/codec-hex-known-charset-baseline-20261206-r4/RESULT.json`, SHA256
`99eb4ae7855c5c8249ec58b959a90d9b58c9883005edd2ea1d687cba2de7960f`, is
`FAIL_DIAGNOSTIC_NOT_ACCEPTANCE`, with equal final guards and every started child
reaped. Only the exact three documentation-file deltas were approved for producer
reuse; compiled dependencies were independently checked unchanged by the runner.

Original javac and the independent census pass: 65 production declarations and
11 observer declarations, plus one derived analyzed member. Census SHA256 is
`d9b60207f2fe0962c5966b09f4331dc7abe78af55bbfc07432280943a5d0be81`.
All eleven inputs generate, with seven Rust compilation errors. The former
`ChangedHierarchy` error is replaced by the intended explicit refusal:
`unproved native initialization prerequisite java.nio.charset.Charset`.
The other errors remain protected-super constructor lowering, Known-to-Charset
upcasting, duplicate/ambiguous `to_string`, and two Result-contract mismatches.
This verifies the initialization repair against the actual packet, while proving
that the native SOURCE Charset implementation remains unfinished. No native
execution, successful custom coder or whole-Hex acceptance is inferred.

Independent review confirms the next carrier batch must preserve SOURCE owner
identity, retained base name/alias state and local/synchronized reference views.
Factory dispatch must subsequently use the SOURCE object even when its name is
`UTF-8`; mapping that object to a builtin descriptor would change behavior.
At the time of this packet replay, the proposed Number static-default/local-owner
regression was unexecuted and its predicted contamination was not a verified failure.

Subsequent ownership prerequisite: the Number regression was reproduced and
repaired, with eight compiler contracts and six native/preservation cases passing.
See [the Number reference-domain checkpoint](commons-codec-hex-number-domain-checkpoint.md)
for the current producer, retained failures and limits. Charset support remains open.
