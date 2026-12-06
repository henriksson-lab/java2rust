# Number reference-view prerequisite for Charset carriers

This work addresses a demonstrated ownership-planning prerequisite for retaining
SOURCE Charset providers. It does not implement Charset carriers, constructors,
factory dispatch or coders, and does not complete Hex.

## Accepted batch

R4 passes eight focused compiler contracts and six native/preservation cases.
Receipt `/tmp/codec-hex-number-domain-component-20261206-r4/RESULT.json`, SHA256
`d394b0f683fe11acb09b145ab889ece2d9e15f6ebf1ab117f58d18f7c54efd2b`,
has status `PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE`, equal final
source/producer guards and complete child reaping. The actual standalone stack
recipe remains `RUST_MIN_STACK=8388608`; heavy builds and tests ran serially.

Normal producer root: `/big/temp/codec-hex-number-domain-build-20261206-r4`.

| Role | Relative path | SHA256 |
|---|---|---|
| CLI | `target/debug/new-java2rust` | `630111d09013588b1416ac2c6b6e1adc097d7eaf9ec2caf52eabbbb4f3d82e83` |
| Regular library | `target/debug/libnew_java2rust.rlib` | `56a27e410588da0ce8bb29ffebf23111f63f291adc5ecaa549a21572f2b50e27` |

The focused compiler census passes in 60.52s after building its host. The five
storage scenarios include direct and delegated defaults, actual static publication,
getter calls, returned-call forwarding and local aliases. Additional tests cover
SOURCE/binder shadows, foreign and same-name backend replacements, stale catalog
reinstallation, required/nullable conversions and rejected boxed-source backends.

The new thin Java/native probe matches `90`, covering builtin/source identity,
mutation through escaped views and null. Existing Number overrides, inherited
defaults and reentrant callbacks pass. Codec String production preservation, both
selected Ranking callback/array boundaries and RNG inherited defaults also pass.
These are six cases across five standalone native hosts; no ignored tests count
toward that result. This batch does not rerun or claim whole-Hex compilation/parity.

The storage repair uses positively selected native Number roots and explicit
forward value directions. A synchronized producer may supply a local view;
reverse publication demands remain unchanged. Other carrier families, nested
storage, arrays, retained-provider coupling and generic/override ABI equality
retain their existing rules. The conversion repair preserves the destination's
internal domain and certifies the NumberView allocation contract only with exact
native boxed-source and Number-target schemas. Existing nullable diagnostics and
recursive followup checks remain active. No native observation profile is widened.

Next Hex work still needs actual Charset base state, local/synchronized carriers,
SOURCE upcasts and factory/coder dispatch. This verified Number rule supplies a
tested pattern; it does not license Charset support automatically. The last full
Hex compilation and 15,935-row parity remain historical R9 evidence in the
getter/super checkpoint. XXHash32 remains the requested next corpus; the service
still requires the user to clear unfinished Hex before installing that saved goal.

## Reproduced baseline

Frozen units-only receipt
`/tmp/codec-hex-number-domain-component-20261206-r1/RESULT.json`, SHA256
`53c92c4472ea9877ee1bf6887ee2d532271e71079a508077c1141ddf34801fdf`,
has status `FAIL_PRESERVED`, equal final guards and complete child reaping.
The actual standalone stack setting is `RUST_MIN_STACK=8388608`.
Libtest artifact SHA256 is
`d354b30de14d356b9613e2c949c2e38d9398278a6ffa121db465a9e1beb3ca61`.
The compiler test host builds successfully. Three existing provider contracts
pass; the new Number default/local-owner regression fails.

The new fixture first passes an unused-static control and an actual static
publication control. Its unpublished holder then reads a synchronized builtin
Number default and also accepts a mutable SOURCE Number. Actual field,
constructor parameter, getter return and SOURCE-retention edges are checked
before storage assertions. The holder field incorrectly acquires `sync: true`.
This is a verified failure, rather than a prediction based on graph inspection.

The baseline publication control expected a synchronized getter return as well
as synchronized stored fields. Review subsequently established that an otherwise
unconstrained getter may return a local view retaining the synchronized original.
Follow-up tests separate those return-view and stored-owner requirements. The
reproduced unpublished-field failure is independent of that assertion correction.

## Required repair boundary

`JavaLocalNumber::from(JavaSyncNumber)` already retains the original owner.
Forward Number value transport therefore need not force a local consumer into
synchronized storage. Reverse consumer demand must still reach the original
provider before allocation; actual static storage remains synchronized.

Any directional rule must use positively selected native Number slots, including
backend, binder and SOURCE-shadow checks. Short type names alone are insufficient.
Reference identity, nullability and retention remain independent obligations.
Nested container payloads, arrays, callback environments, retained-provider
coupling and shared generic/override ABI storage cannot inherit this permission
merely because some root Number views support domain conversion.

A thin original-Java probe additionally exercises builtin and SOURCE identity,
getter calls, forwarded returns, local aliases, mutation and null. Its JDK19
result is `90`. Native compilation/execution and the repaired compiler contracts
remain to be verified; original execution is not native evidence.

## First repair verification

Receipt `/tmp/codec-hex-number-domain-component-20261206-r2/RESULT.json`, SHA256
`089d419cc4808dd0bfac1b8b3ea658f85a50148a338f959ce4d8a3389d34c468`,
is `FAIL_PRESERVED` with equal final guards and complete child reaping.
All five focused compiler contracts pass (60.49s after the host build), including
the expanded direct/delegated defaults, published storage, getter/forwarding/local
aliases and native catalog refusal cases. The normal producer builds successfully:

| Role | SHA256 |
|---|---|
| CLI | `26a38dc48d45aa89c893a628a41b1faedcc7a6aaa2ed86363d74a9462e2332bd` |
| Regular library | `ab9094cb14f372b6e2439c704412d9cb8fb73284c213c5b6e0722c6071fafdec` |

The first native probe generates but fails Rust compilation: its synchronized
static DEFAULT setter receives `JavaLocalNumber::from(...)` instead of a
synchronized view. Native execution and the remaining preservation hosts were
not reached. This is retained failure evidence, not a passing native batch.
Investigation traces the mismatch to coercion canonicalization discarding the
Number target's internal allocation domain; that path requires its own repair
before the solved storage plan can be claimed to work end to end.

Historical replay on the prepatch R4 CLI (`6bd42a194ef9eeeff27d6acadeadae4367257e6064be8cdadd47d2ca3b6b763e`)
reproduces the identical static-setter mismatch at generated line 805, with one
Rust compilation error. This establishes that the initializer coercion failure
predates the directional patch. Manual diagnostic receipt
`/tmp/codec-hex-number-domain-prepatch-diagnostic-20261206-r4b.json`, SHA256
`5122402ebce2fc66de58df82a1dca6257979cb1a93395ffe8a69c6ee6dc8fd81`,
records unchanged producer, Java source and frozen recipe hashes before/after.
It is a historical compile diagnostic, not native execution or a normal component
acceptance receipt. The earlier emission-only attempt was rejected for duplicate
canonical input roles before producing a compilation result; it is not counted.

R3 `/tmp/codec-hex-number-domain-component-20261206-r3/RESULT.json`, SHA256
`7e509a64ec025a2ac5b265426003f0c4326c6cac221f16d65ec3fb3215c92964`,
also ends `FAIL_PRESERVED` with equal guards and complete reaping. Six of seven
compiler cases pass. The nullable boxed-to-Number test finds that, although the
element now selects the correct synchronized NumberView, a stale generic
`UnsupportedPlacementChange` remains on that element and prevents the outer
nullable shell from delegating the conversion. No normal producer was built in
R3. The repair must publish the certified NumberView's physical allocation
contract as Preserve, while retaining the existing optional diagnostics and
checked conversion followup; bypassing the nullable check is not acceptable.
