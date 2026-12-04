# Hex native entry audit

Status: entry diagnostics and architectural preparation, **not delivery**.
The active scope is the [ten-file goal](commons-codec-hex-delivery-goal.md).

## Authenticated baseline

Fresh baseline: `/tmp/java2rust-codec-hex-entry-20261204-r1`.
Producer checkpoint:
`/big/temp/java2rust-codec-throwable-display-component-20261203-r5`.
The CLI at
`/big/temp/java2rust-codec-throwable-display-build-20261203-r5/target/debug/new-java2rust`
has SHA256 `17ac56d2ff4acc05a5cf39f05ccbe7f534a30acd6896c03a72ca33d38a149ebd`;
regular rlib `976c6b31522139f54c1a57984ed4f9ee24ad830b8d94652e19ee21cdc0702c01`.
All 617 compiled inputs matched independently. Exact reviewed recipe-only delta:
`.tmp/codec-hex-entry/reviewed-recipe-delta.json`; do not reuse after further edits.

Terminal result: `FAIL_DIAGNOSTIC_NOT_ACCEPTANCE`, final guards equal and all
started children reaped. Original javac and independent declaration census pass.
The untouched pin is `965109705c5236b05011e1c45f47d991abfa521e`.
All ten production files generated; whole-crate Rust compilation has seven
errors, zero generation failures and zero parse failures. One invalid-pattern
file remains. Raw shared scaffold counters remain visible and are not approved:
156 unmodelled types, 26 call sites, 11 no-op facade methods, zero no-op calls,
59 upcast conversions. Zero reported unsupported counters do not override the
actual failing production code or constitute body admission.

Independent census: 65 explicit declarations = 8 types, 13 fields, 12
constructors and 32 methods; 44 callable declarations; zero derived members,
zero selected resources. Original declaration report SHA256:
`8c15f3b8c7cbd430430eba9562eb1ceac7876d90b1580fbcea7a933a3ef9aca3`.

Generation took 79,036 ms, crate assembly 260,806 ms and cargo check 12,480 ms.
No throughput optimization or correctness gate was substituted for this run.
Large output uses `/tmp` because `/big` lacked comfortable growth capacity.
Historical scratch executables were relocated reversibly with verified hashes
and original-path symlinks; receipt:
`/tmp/java2rust-historical-inspect-relocation-20261204/RELOCATION.json`.

## Actual failures and whole-path repair plan

Generated references below identify methods within `impl Hex`; raw output had
shared helpers preceding this owner, while assembled module line numbers differ.
Neither output was patched.

| Family | Actual failure | Semantically correct rewrite and scope |
| --- | --- | --- |
| Native buffers | `to_byte_array` emits absent `has_array`, `position_1`, and `get` receiving a locked Vec payload | Extend existing shared buffer state with view offset/direct/read-only distinctions; exact checked facade ABI and mutation effects; bulk get receives and mutates the canonical destination header. Preserve return/backing identity, alias-safe locking, cursor consumption and failure order. Cross-function runtime contracts and a bounded representation extension. |
| Character digit | `to_digit` selects an unimplemented facade instance stub for static `Character.digit(ch,16)` | Authenticate exactly original `java.lang.Character.digit:(CI)I`; UTF-16-unit/radix kernel with BMP decimal digits and ASCII/fullwidth letters. The `(II)I` overload needs separate admission. Existing owned protocol supports C/I and requires no profile widening for this operation. Local native-operation planning plus runtime implementation. |
| Refined String casts | `encode_object` tests canonical `JavaString`, then emits consuming `object.downcast::<JavaLangString>()` | Both inline and slot exact-refinement shortcuts, and initializer shape planning, must defer native-header targets to the existing canonical borrowed checked-cast bridge. Preserve Object reuse, String identity, nullability and original owner/backend authority. Cross-consumer consistency fix. |
| Static final initialization | `DEFAULT_CHARSET_NAME` becomes `const ... = CharEncoding::UTF_8`, but that field is runtime-initialized through `StandardCharsets.UTF_8.name()` | Prove referenced fields constant through the actual source dependency graph; preserve genuine Java constant initialization semantics while routing this nonconstant reference through checked class initialization and String-header storage. The existing arbitrary Owner.FIELD constant shortcut is insufficient. Shared classification must agree across materialization, prepared-null storage, signatures and emission; implementation design still needs reconciliation. |
| Lexical Object text | `to_string` contains `compile_error!("unsupported standalone Java super expression")` | Select authentic lexical Object.toString; preserve dynamic class and virtual hashCode on the original owning header. Reuse existing `*_with_outer` companions, not raw payload addresses or fabricated identity. Owner demand, storage, companion-only detection, effects, direct/inherited/interface/erased text consumers and raw Display eligibility must agree. Cross-function contract extension. |

The identity issue was surfaced to the user before repairs. Deeper review found
an existing owning-receiver framework: `push_method_with_outer_handle_companion`,
`outer_this_handle_method_companion`, `source_protocol_method_call`,
`lower_current_self_handle_companion_call` and inherited companion emission.
A new ReceiverPlan variant or embedded identity token is not currently justified.
Add exact semantic owner-demand detection and lower lexical Object text through
the retained owner. Do not retain a payload guard across virtual hash callbacks.
Tests must cover negative/throwing/mutating hash overrides, inherited dynamic
class identity and source ancestor super dispatch as well as plain Hex.

Nullability remains a follow-up whole-path audit: the production-only baseline
emits a required Charset constructor argument, an optional borrowed getter, and
an `expect` in `get_charset_name`. Java permits a null Charset argument; the
final observer and native exception channel must prove coherent behavior.
Additional failure families require a renewed rewrite audit, not a series of
unplanned local changes.

## Oracle preparation and remaining admission

Scratch observer `/tmp/CodecHexOracle-draft.java`, SHA256
`0a055d3f554eb4066a822c614b9a1fdabf534401edff9b7f97969ac6ff998503`,
passes original javac and runs 6,572 rows with empty stderr. Evidence:
`/tmp/codec-hex-oracle-draft-v303ue5p`; stdout SHA256
`c318bababecd2559a7ec8a806ffced4d825f0896af320823f63051e3c0297c28`.
This is preparation only: no observer translation or native parity yet.

Same-package placement reaches protected methods without subclass/reflection;
private helpers require production-call coverage and body mapping. The draft
covers byte values, offsets and partial writes, Unicode digits, six standard
charsets and an alias, five buffer forms, Object dispatch and relational identity
text. Broader charset/provider census, shared exception constructors, randomized
and alias cases remain. Review and expand before accepting it as a fixed probe.

Preserve actual Java dispatch: `decode(Object)` with String invokes itself again
after `toCharArray()`, then calls `decodeHex(char[])`; no typed `decode(char[])`
exists. Charset conversion/registry support already exists and should first be
tested rather than replaced. Arbitrary future Java providers require an explicit
deployment boundary; known native implementation gaps remain repair tasks.

No completion, parity, preservation or full runtime/data admission has been
claimed. The unrelated array-erasure candidate remains unadopted. Whole Codec
remains unfinished.
