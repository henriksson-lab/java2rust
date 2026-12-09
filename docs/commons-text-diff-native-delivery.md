# Commons Text diff Native translation

## Pinned scope

Apache Commons Text 1.12.0 supplies the ten unchanged files under
`org/apache/commons/text/diff` at commit
`2c2d0818b0540c59f055f5174db51d0574af46da`. The source recipe is ISO-8859-1.
JDK 19.0.2 with `--release 8` compiled the standalone original closure using
zero resources and zero additional production dependencies.

The independent declaration census records ten classes or interfaces
including the private `StringsComparator.Snake`, fifteen fields, eight
constructors, and twenty-five methods. Twenty methods have original bodies.
The other five declare virtual contracts. The independent census gives the
58-member declaration ID set SHA-256
`81a62065140c0845cba5af5f5810d80412b59bc9489c3ab7d96326f0f5638a25`.
`package-info.java` contributes package metadata.

## Original behavior reference

The unchanged Java observer emitted 337 rows on two launches with empty
stderr before translator repair. Stdout SHA-256 is
`3dfbcb817390e4258f08cfb33c5b3ab9d1bfb0cd36e504cef42fb46a8095d458`.
The matrix covers 324 ordered pairs, both visits of separately created scripts,
exact edit order and ties, LCS length, edit count, supplementary code points,
and individual surrogate units. The other 13 rows exercise null and empty
paths, typed command construction and payload identity, virtual dispatch,
exceptions, collection mutation during visits, and callback lists before and
after flush, failure, retry, and trailing edits.

## Native execution

The comparator keeps two independent mutable integer-array allocations and
preserves the recursive Myers traversal and its tie order. The script stores
nullable command references in a typed enum over the three concrete command
classes. Character commands retain UTF-16 code units, including isolated
surrogates. Repeated comparison calls construct distinct script allocations.

The checked ArrayList traversal captures its initial length and structural
modification count. It releases the collection borrow before calling the
visitor, propagates a callback exception by reference, and checks for
reentrant structural changes. The replacement finder passes the original
pending-list handles to its callback and clears the lists after a successful
return. Its constructor retains a null handler until a callback is actually
needed.

Original javac evidence supplies the selected overload and source declaration
identity for the nested diamond call. Substitutions retain the namespace of
the original generic edge. The original observation profile is unchanged.

## Linked providers and deployment

The Native command carrier dispatches through the translated
`DeleteCommand`, `InsertCommand`, and `KeepCommand` variants.
`EditCommand.accept` and `getObject`, the three command `accept` methods,
and `EditScript.visit` invoke operations of the selected variant. The three
`EditScript.append` overloads accept their corresponding concrete command
classes. A subclass supplied only as Java bytecode cannot contribute a
native variant or the body of an overridden method. This affects callers
using a later override of `StringsComparator.getScript`, the `EditScript`
append overloads, getters or `visit`, and the `ReplacementsFinder.visit*`
methods. It also affects direct calls on later command subclasses and any
such subclass passed to a concrete `append` overload. Include those Java
implementations in the AOT packet and verify the resulting deployment.

A visitor supplied to `EditScript.visit` or any command `accept` needs
a linked implementation of the checked `CommandVisitor<T>` contract.
Compile its Java source in the same packet or supply a Native provider
through `__JavaReferenceCommandVisitor<T>` and the matching payload carrier.
A provider wrapper uses local `Rc` handles on the invoking thread. Its `Clone` implementation copies the shared header and preserves Java reference identity. Each
visit passes the original nullable payload and can propagate the original
exception object.

The `ReplacementsFinder` constructor accepts a linked
`ReplacementsHandler<T>`, including a null handler. Its `visitKeepCommand`
path invokes the handler only when pending edits exist. A Native handler
can own a shared state header behind a checked trait adapter. It receives
the same nullable-element list allocations the Finder uses. Callback code
can retain the lists and access the Finder through the native shared-receiver
entry point. Preserve the same list allocations after acquiring and releasing
borrows, and defer clearing to the Finder's successful completion path.
Include a Java handler in the AOT packet or link a Native Rust
`ReplacementsHandler<T>` implementation. A later Java classfile supplies
neither executable native callbacks nor a linked reference identity.

Production execution uses Native Rust. Java build-time analysis and the
independent reference observer run in guarded processes.


## Final verification

The guarded pre-repair packet compiled the original Java closure and emitted
Rust for all 11 inputs, including the observer. Its initial Rust check found
14 errors. The affected paths included duplicate nullable command conversion,
visitor ownership, and a nested constructor whose diamond argument lost its
receiver-provided type. The final producer emitted the complete pinned closure
and observer. Cargo checked all generated modules with zero Rust errors and
the emission reported no failed inputs.

The linked Native executable matched the Java reference byte for byte across
all 337 rows with empty stderr. A linked Rust provider independently matched
the supplemental nine-row Java reference for boxed character identity,
visitor mutation detection, callback reentry and exception identity, and
nullable handler timing. Both Native processes ran with an empty PATH,
an invalid Java home, and `RUST_MIN_STACK=8388608`.

The [declaration and dispatch ledger](evidence/commons-text-diff-native-declarations.json)
records every source declaration, the selected callback adapters, and the
verification receipts. The generated shared-support inventory includes
unused fallback facades. Their diagnostic strings and the unselected generic
visitor adapter are absent from the linked observer. Source `Any` matches
belong to typed reference identity adapters and the unselected generic adapter.
The build check, byte comparison and declaration review cover the pinned
production packet and linked observer.

## Reproduction

Build a normal checkpoint with `scripts/verify-native-translator-contracts.py`
and the `native-charset-coders-runtime` cohort. Supply fresh paths for
`--out` and `--build-root`. Run `scripts/run-apache-commons-corpus.py` for
`commons-text-diff-1.12.0` with `--producer-checkpoint`, `--jdk-home`
pointing to JDK 19.0.2, a fresh `--out`, and
`--extra-source scripts/corpus-observers/CommonsTextDiffOracle.java`.
Then run `scripts/verify-commons-statistics-ranking.py --probe text-diff`
with `--baseline`, `--component`, `--jdk-home`, `--rust-tools`, a fresh
`--out`, and the checkpoint's `--expected-cli-sha256` and
`--expected-regular-sha256`. The selected verifier checks the exact source
census, normal producer identities, Native dependencies and linkage, fixed
Java output, and empty stderr.

## Preservation

Levenshtein, Hex and BinaryCodec compiled and matched their earlier exact
output digests with empty stderr on the same Native producer.

| Existing corpus | Rows | Receipt SHA-256 |
| --- | ---: | --- |
| codec-hex | 15,935 | 234f57a4ad2ea78a83a715debfff99981d70db3274642995e649fa4a0bfcb7fd |
| codec-hex-successful-charset | 3 | 4af0a98aace438c02189e09d26a4e46d3a0c1213df49bad71270b578d6d74813 |
| codec-hex-throwing-charset | 7 | 9e2fe6c85276792a6e1e2133f924011785d7751569d6fade86a67001a77746c9 |
| codec-binary | 6,633 | ba160782abb246d713607b3501e7a310e691bbaa0aba0f93699c280413b3176b |
| text-levenshtein | 2,293 | 56c8db99ae758f00b2c658972b2faa052c3f387652bcb73bdfbce0b190ccbd76 |
