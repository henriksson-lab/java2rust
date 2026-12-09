# Commons Text Levenshtein Native translation

## Pinned scope

Apache Commons Text 1.12.0, commit `2c2d0818b0540c59f055f5174db51d0574af46da`, supplies six unchanged inputs under `org/apache/commons/text/similarity`. The inputs are `LevenshteinDistance`, `LevenshteinDetailedDistance`, `LevenshteinResults`, `EditDistance`, `SimilarityScore` and `package-info.java`. The corpus registry uses the original ISO-8859-1 source recipe. JDK 19.0.2 with `--release 8` compiled the standalone original closure using zero resources and zero additional production dependencies.

The original declaration census retains 5 class or interface declarations, 8 fields, 5 constructors and 20 methods. The exact 38-ID set has SHA-256 `eec703b856cd4396c1698b6d13dc8f109aefee96b9145fdfb03444ff052ea2c7`. The package unit contributes metadata. Concrete adapters supply the callable paths for both abstract `apply` declarations.

## Native execution contracts

- The detailed algorithm allocates independent retained matrix rows and uses the same matrix during fill and traceback. A row selected before right-hand-side evaluation retains its original identity through the write. Rolling scalar rows swap retained references.
- The bounded and unbounded comparison helpers own reassigned `CharSequence` reference headers. The detailed traceback borrows the same providers again and observes their current lengths and indexed UTF-16 reads. Calls through the source provider preserve Java evaluation order and propagate the original checked exception reference.
- Both interfaces carry the independently authenticated result binder across the original child-to-parent edge. The native adapters carry the original owning result through erasure. Typed consumers check and recover the same reference.
- Nullable `Integer` fields and thresholds use owning boxed headers. The `Objects.hash` adapter stages the argument sequence before virtual hashing and computes the Java 31-fold with wrapping integer arithmetic. An exact class guard compares retained runtime class identities and preserves the lazy null check in `LevenshteinResults.equals`.

## Oracle coverage

The independently compiled Java observer emitted 2,293 rows in two identical runs with empty stderr before translator repair. Stdout SHA-256 is `d69b7d587b9bfc1495aeaa4b92730f82bce8995ad06e7b1152b2aeb56b9d47c0`. The finite matrix includes 18×18 ordered input pairs across seven thresholds and yields 2,268 pair rows with scalar and detailed results. Seven threshold getter rows and 18 named rows cover invalid and null inputs, result methods and singleton identity, interface dispatch, callback traces, and exception identity. Ordered pairs distinguish insertion and deletion after input reversal. Input data includes composed and decomposed text, supplementary pairs, and individual surrogate units. The bounded detailed outcome for `"aa" → "aab"` at threshold 1 is the upstream behavior preserved by the exact oracle.

## Deployment

The analyzed Native packet supports `String` and linked `CharSequence` providers. Concrete `LevenshteinDistance.apply` and `LevenshteinDetailedDistance.apply` and their `EditDistance` and `SimilarityScore` views invoke a provider's checked `length` and `charAt` operations. The exact observer supplies a translated implementation with live state and a throwable sentinel.

An implementation supplied later solely as Java bytecode cannot supply those native executable callbacks or a registered runtime identity. Those entry points require either including the Java implementation in the AOT translation or linking and installing a Native Rust `JavaSequenceProvider<JavaLocalCharSequence>` with matching UTF-16, reference, mutation and exception behavior. A data snapshot is suitable for callers that intentionally choose immutable String semantics.

Production execution uses Native Rust. Java build-time analysis and the independent oracle are separate guarded processes.

## Verified compilation and Native parity

The pre-repair Native baseline emitted the complete corpus and found ten Rust errors in sequence loans, boxed-array borrowing, and interface result and adapter shapes. The next complete build cleared those errors and exposed ten explicit placeholders in boxed hash arguments and scalar result bridges. The final producer emitted seven inputs including the observer and Cargo checked the complete generated crate with zero Rust errors. Original inputs and the compiler-owned declaration authority remained intact throughout.

The selected Native executable matched the Java oracle in both guarded Native launches. Stdout was byte-identical across all 2,293 rows and stderr was empty. Native launches used an empty `PATH`, an invalid Java home, and `RUST_MIN_STACK=8388608`. The replay checked 157 compiled dependency references and excluded original Java classes, source files, and oracle test inputs. ELF dependencies are `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, and `ld-linux-x86-64.so.2`.

The [declaration and dispatch ledger](evidence/commons-text-levenshtein-native-declarations.json) records the exact final producer paths and hashes, 38 original declaration mappings, 16 dispatch and provider mappings, and the original and Native run receipts. The inherited child-to-parent adapter and both concrete implementations of each interface are included. Nine focused compiler tests and the native Charset preservation fixture passed on the verified batch.

The strict runner retains its `FAIL_PRESERVED` receipt for the raw `unmodelled_types` aggregate. The exact selected parity run records its own diagnostic status. The production review checked the source owners and linked dispatch paths independently. The final observer binary contains none of the 85 diagnostic literals or 20 default facade method symbols from the shared-support inventory. All ten clone matches perform real reference or value operations. The 21 instances in source modules and the child-to-parent adapter carry original reference headers through checked runtime operations. The remaining 137 erasure matches are in the shared runtime inventory; the review covers the six-file scope and its linked providers.

The verified executable installs the JDK 19 ordinary-classpath identity profile. Calls to `LevenshteinResults.equals(Object)` require the erased peer to carry a recognized runtime class identity. Use the original corpus constructor or result factory for a `LevenshteinResults` reference. An unregistered erased object produces the explicit unsupported metadata diagnostic. Hand-built Rust carriers with a different ownership representation lie outside this provider interface.

## Reproduction

Use a fresh normal Native producer checkpoint from the `native-charset-coders-runtime` cohort in `scripts/verify-native-translator-contracts.py`. Use the real Rust toolchain binaries and the checkpoint's offline Cargo cache. Keep JDK 19.0.2 available for source analysis and the reference launch.

Run `scripts/run-apache-commons-corpus.py` for `commons-text-levenshtein-1.12.0`, supplying that producer checkpoint, a new output directory, the JDK home, and `--extra-source scripts/corpus-observers/CommonsTextLevenshteinOracle.java`. This produces the complete emitted crate and compile receipt. Run `scripts/verify-commons-statistics-ranking.py --probe text-levenshtein` against that baseline and the same component, providing both recorded producer hashes, the JDK home, the real Rust toolchain directory and a fresh output directory. This independently compiles the Java observer under the fixed release and source encoding and runs the linked Native executable. The verifier checks the fixed caller bytes, declaration census, exact output digest, empty stderr, source guards and runtime linkage.

## Preservation

Both complete preservation slices generated and compiled on the same Native producer. The four observers matched their previously verified stdout digests and emitted empty stderr.

| Existing corpus | Exact rows | Preservation receipt SHA-256 |
| --- | ---: | --- |
| Hex | 15,935 | `2f4e85cd9f33239d1baa47967c4d01e59f9e876ff8a1cda74da05d92e0b63a55` |
| Hex with compiled Charset | 3 | `b2134a228f7cdd2cf1e6827aeeb07a0d04dff8293553bd943aa87a7e2fcc4c49` |
| Hex with throwing Charset | 7 | `73c46599e9f464eda5a29d9e6803a0efb06765001730d75a5cb5131ac32fa3e6` |
| BinaryCodec | 6,633 | `b01d860ede08eaa0b46a01a3aa8e7f56a9fe030e1eb7bfff597fd09e82015739` |
