# Canonical primitive arrays: BinaryCodec repair batch

This is an implementation audit, not BinaryCodec acceptance. The initial
nine-file baseline is recorded in `commons-codec-binary-entry-audit.md`.

## Representation decision

The first proposed destination-directed cast repair was insufficient. A mixed
read/mutate probe exposed a whole-path mismatch: erased Object storage retained
an `Arc<Mutex<Vec<T>>>`, while a read-only source formal expected `Arc<Vec<T>>`.
A successful Java array-class check cannot justify downcasting that allocation
to a different Rust header. The direct repair was withdrawn.

For each exact rank-one primitive-array descriptor participating in casts or
erasure, the packet now selects one canonical `Arc<Mutex<Vec<T>>>` allocation.
Source fields, locals, parameters, returns and stored collection children share
that contract before signature solving. Object retains the existing array
header; casts recover that header rather than cloning its payload. Source
mutating parameters may own an Arc under the existing ABI, while read-only
parameters borrow it. Both refer to the same Java allocation.

This is a cross-function representation change. It does not select reference
arrays or multidimensional array headers. An escaping dense matrix row still
needs a retained-row representation and receives an explicit implementation
repair diagnostic rather than a fabricated independent array.

## Producer and consumer boundaries

Raw native factory ABIs remain unchanged. Actual Vec-producing operations wrap
one fresh allocation at the source boundary. String.getBytes already returns
the canonical header and must not be wrapped again. Arrays copy operations and
array clone allocate fresh headers; casts and identity comparisons retain the
original header. Identity lowering uses retained headers with Java evaluation
order, never Rust payload equality. Checked views remain separate.

The owned javac analyzer also encountered a synthetic Array.clone declaration
whose owner has no module. A narrowly authenticated array operator boundary
retains all type/callable/return observations and declines only the ordinary
executable-class edge, with a diagnostic. It does not invent an Object.clone
declaration or a java.base owner. Source-defined clone methods retain their
ordinary executable edge. This changes neither protocol schema nor observation
profile eligibility.

## Preparation and verification

Protocol-only preparation is recorded at
`/tmp/java2rust-array-clone-owned-protocol-r1/RESULT.json`, SHA-256
`de36421a028d3a324b42c4dc82a6f03f2a1914989a9c485832752cd933efab0e`.
All 222 pre-existing type/return/executable rows are byte-identical; five
array-clone diagnostics are added. The complete actual return census contains
57 rows (one Object, two byte arrays and 54 int), with matching logical
destinations and no lexical or captured type variables. A source-clone control
preserves its executable edge. This evidence is preparation, not translation.

Focused contracts cover source ABI propagation, exact descriptor selection,
factory births, checked casts, aliasing, identity, nulls, argument order and
negative layout/world boundaries. Native hosts include all eight primitive
array kinds and mixed read/mutate consumers. Standalone hosts run with
`RUST_MIN_STACK=8388608`, empty PATH and invalid JAVA_HOME.

Earlier failed verification receipts remain failures. Full BinaryCodec
generation, compilation, parity, declaration/body audit and preservation checks
are still required before acceptance.

The R4 component passed all 38 compiler contracts, its normal build and the mixed
read/mutate native host. The all-eight alias host then failed at runtime. Actual
generated `inlineEmpty()` returned a dimension-based byte-array allocation
through Object with no Rust element annotation. The generic erasure consumer
allowed `vec![0; n]` to infer `Vec<i32>` despite its `[B` registry entry. The
repair must establish `Vec<T>` before header allocation and erasure; weakening
the checked cast would conceal a producer defect. The existing native empty
array checks are a runtime regression for this path.

A fresh complete BinaryCodec emission on that exact R4 producer is recorded in
`/big/temp/java2rust-codec-binary-entry-20261203-r3/RESULT.json`. Its ten inputs
(nine production plus observer) generate and compile with zero Rust errors,
unsupported constructs, invalid-pattern files and stub constants. The producer
SHA-256 is `615fc3056122cb6180e50e2c3fbdcdfcdd6e93190695fb693f9a65fd48f3b22e`.
Final guards and child reaping passed. Its status remains
`COMPLETE_DIAGNOSTIC_WITH_FAILED_COMPONENT_NOT_ACCEPTANCE`: successful compilation
does not repair the runtime carrier mismatch or establish parity. Raw support
counts are still unaudited (types 160, calls 20, no-op methods 11, no-op calls 0,
upcasts 59).

Actual generated-body review also found that the qualified `java.lang.String`
branch of BinaryCodec.decode(Object) tested the placeholder `JavaLangString`,
although producers and its checked cast use `JavaString`. This makes a valid
String input take the wrong exception path. The bounded repair belongs in the
shared erased runtime-target planner: qualified default-backend String must
select the same owning type as casts and producers, with existing source,
nominal, view and replacement-backend guards. A global placeholder rename would
not establish those contracts.

R5 passed the all-eight alias native host after the typed-payload repair. The
factory host then generated successfully but found two Rust ownership errors:
casting an owned erased Object local consumed it, although Java later reuses
that reference. Cast-source capture must borrow the completed operand, including
temporary call results, for the duration of the checked recovery. The result
retains an owning array header before that short borrow ends. The factory host's
existing repeated copy/clone Object casts cover this failure directly.

Read-only review identified separate, unexecuted native factory gaps outside this
slice: ByteArrayOutputStream.toByteArray fresh-result completion and registration
of ByteBuffer.allocate().array backing storage. Neither is used by BinaryCodec
or the approved fixtures; this batch does not claim whole-library factory
coverage.

## Verified implementation checkpoint

R6 passed on 2026-12-03:
`/big/temp/java2rust-codec-canonical-arrays-component-20261203-r6/RESULT.json`.
All 42 compiler contracts, the normal build and eight native hosts (ten cases)
passed. Final source/tool/producer guards are equal and all started children
were reaped. The CLI SHA-256 is
`4b0b3ff0442a396b24fd6ebf20e8f462f9d562ae340e9855441b5c35dbedd7f2`;
the regular rlib SHA-256 is
`3de3c54f0bf8860931ec48b6a44d127d2641731351ea1c806589118193df4940`.

The native-first order caught execution/ownership failures before repeating the
long compiler suite; it preserves every native and compiler acceptance gate.
This verifies the coherent implementation batch. Complete BinaryCodec parity,
final declaration/runtime review and RNG/Ranking preservation remain pending.
