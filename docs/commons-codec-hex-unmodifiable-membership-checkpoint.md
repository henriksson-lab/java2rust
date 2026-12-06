# Native unmodifiable collection prerequisite for Charset, 2026-12-06

This batch repairs retained collection mutation policy used by a future Charset
alias cache. Hex and SOURCE Charset construction/factory dispatch remain incomplete.
It does not establish whole-Hex body admission or general JDK collection parity.

The runtime now constructs no-argument UOEs with a null detail message and open
cause initialization. Unmodifiable membership mutations reject before source null
checks or callbacks, after Java operand evaluation and receiver null checking.
Nullable retained operands publish owned canonical headers before generic kernel
calls; no allocation loan spans callbacks. Intrinsic and qualified JDK String
children use existing native-owner/header proofs for copying and nullable lifting,
without changing stored schemas or accepting SOURCE/binder/replaced backends.
Retained List.remove(Object) uses runtime policy: absent elements return false on
fixed-size lists, matched removals reject, unmodifiable wrappers reject immediately.

The new thin Java caller checks Collection/Set/List wrappers, populated and empty
views, null arguments, operation order, UOE state/cause identity, iterators and list
iterators, live aliases and mutable/fixed-size controls. It includes a read-only
containsAll control. The Rust caller clears PATH and sets a fake JAVA_HOME during
native execution. Probe-local kernel checks exercise poisoned sources, reentrant
reads and local/synchronized/mixed storage. These synchronized runtime checks are
preparation, not broader synchronized Java mutation admission.

## Verification

Component `/tmp/codec-hex-unmodifiable-membership-component-20261206-r8/RESULT.json`,
SHA256 `a9a4f9f82565efd4cdbce07ac359db188139321fa7e83c2b99da1ea40e1dda1e`,
passes `PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE`. All 17 exact compiler
contracts and eight native/preservation cases pass: the new mutation probe, two
getter/super cases, cause text, Codec String, two Ranking boundaries and RNG inherited
defaults. Actual standalone stack is `RUST_MIN_STACK=8388608`; heavy builds are serial.
Final source/producer guards match and every started child is reaped. The compiled
library and tests match the current source bytes. No live process is handed over.

Normal producer root: `/big/temp/codec-hex-unmodifiable-membership-build-20261206-r8`.

| Role | Relative path | SHA256 |
|---|---|---|
| CLI | `target/debug/new-java2rust` | `7312f5f562dc48e7acbdc6e40a5a72ca3e6a46dff665e7abd7a908f01d89f055` |
| Library | `target/debug/libnew_java2rust.rlib` | `3434235b0f8fb00f7db2ad4e1b729ae786dfd5bb492e827f808407a423ceb80c` |

Compiler build/contracts take 174.56s, normal build 208.81s and the new native case
81.87s. Reusable cohorts are `native-unmodifiable-membership` (compiler plus native)
and `native-unmodifiable-membership-runtime` (unchanged-producer native replay).
The latter never substitutes for the former's compiler gate after source changes.

No pinned production Java or generated algorithm body was edited. No observation
profile widened. No full Hex corpus run was repeated for this prerequisite batch;
its earlier c31d8ea... full compilation and 15,935-row V5 parity remain historical.

## Retained failures and scope limits

R1 passed 13/15 compiler contracts; two old assertions expected only an Arrays.asList
argument, while actual lowering evaluates its complete receiver. Corrected assertions
keep receiver evaluation once. A preserved-host diagnostic reproduced the mismatch,
but no archived hash authenticates that historical compiler host; it is not acceptance.

R2 passed 15 compiler tests and the normal build, then found nine generated Rust
errors: three AddAll String/nullability mismatches and six generic-kernel header loan
mismatches. General producer repairs removed them. R3 passed 17 compiler tests and
whole generated-module compilation, but four generic factory arguments remained
UnknownFallback resolver errors. The test-only caller names those four outputs in
typed locals, preserving operation/allocation order and all mutation assertions;
the inline factory inference gap remains open in the retained R3 source.

R4 refused producer reuse on a compiler-unit cohort; R5 refused an unreviewed
fixture delta. The native-only replay now permits the independently reviewed
fixture path while keeping compiled dependency equality mandatory. R6 caught a
Rust harness reference to a pruned helper; the Java containsAll control selects it.
R7 reached native execution and exposed unconditional UOE on fixed.remove(absent),
which is now delegated to the real runtime policy.

Original-only audits found existing mutable algorithm-policy gaps: AbstractSet's
size-dependent removeAll changes equality callback direction; ArrayDeque's bulk
failure behavior differs from incremental list removal. The proposed new Sync
production admission was withdrawn. Existing local limitations remain open; the
unmodifiable rejection path does not execute those algorithms. No general mutable
Set/Deque correctness claim is made. removeIf needs a typed callback/boolean-return
repair; indexed addAll also remains outside this batch.

Next Hex delivery work remains genuine Charset base state/construction, finite
initialization behavior, inherited name/text operations, then owning references and
factory/coder dispatch. A blanket embedded-carrier admission would publish invalid
payload-only upcasts. XXHash32 remains the requested next corpus after clearing the
unfinished service goal. Preserve the unrelated unverified array-erasure candidate.

Original-only policy counterexamples remain authenticated scratch preparation:

- Set removeAll orientation: `/tmp/codec-set-removeall-order-original-20261206-r1/RESULT.json`,
  SHA256 `93134a9a97aa8ba40ca35e95a3c744b2f4273155a75a6b08a92048931cf73bd6`.
- Deque failure state: `/tmp/codec-deque-bulk-failure-original-20261206-r1/RESULT.json`,
  SHA256 `2c521059d54ccb6f4f8364a3e1fc3e97347ba168df7f931754b306293725ac4f`.

Retained component receipts (all paths `/tmp/codec-hex-unmodifiable-membership-component-20261206-rN/RESULT.json`):

| Run | SHA256 | Meaning |
|---|---|---|
| R1 | `d1ea5701a34d37b946059cb6817dcaed059f3e88170e37fd0fbd871e8c5fec1d` | 13/15 compiler contracts; receiver assertion failures |
| R2 | `ab3a7706fed0ee339b52fbf94df2ad1b9121c2decc7bf979754afe18bbbdba26` | 15 compiler pass; nine generated Rust errors |
| R3 | `064f4fff2cbba915ee96da147f55d8757bf48412349ffb8e68ea1113281ef949` | 17 compiler pass; zero Rust errors; inline factory resolver errors |
| R6 | `dfbd0e0027cb72309e2b1081cb9741e19fc41268fdabe6df7ff60e748b625096` | Unselected Rust harness helper |
| R7 | `0269c2baf3842204c8a8337bca9ea1d5994b34b59fbab37f3eb3bdae91bc94f9` | Native execution; fixed-list absent-removal policy failure |

Those actual compiler/native runs retain equal final guards and complete child
reaping. R5's recipe refusal has null final guards and is not a valid source template.
The R7 failure is preserved in its generated `run` body at the fixed-list control;
no generated correction was used for acceptance.
