# Java text case backend (work in progress)

This backend targets the JDK 19.0.2 used by the corpus oracles and the existing
`GenerateJavaCaseFold.java` table. It is not yet connected to the translator.
The backend implements lower/upper conversion over exact UTF-16, including
conditional casing, ROOT and Thai dictionary word boundaries, and the JVM's
original-versus-fresh String reference behavior. `convert` takes the normalized
language from `Locale.getLanguage()` and returns borrowed units for an unchanged
reference or owned units for a fresh reference. It does not supply global startup
configuration, Java exception adapters, or the translator's String construction.

`scripts/GenerateJavaCaseData.java` records functional data from the installed
JDK: complete single-code-point lower/upper mappings, allocation behavior,
combining/cased/soft-dotted properties, all 17 conditional entries, and the two
word profiles selected by all 165 available word-iterator locale tags. The Thai
profile includes the dictionary data. Word queries reproduce the stateful
backward/resynchronization path as well as forward iteration; a forward boundary
list alone is insufficient for the pinned JVM's arbitrary UTF-16 behavior.
Locale property/startup integration and String lowering are still required.

`locale::Locale` provides immutable retained object headers and legacy
one/two/three-field constructor metadata. It keeps raw UTF-16, performs only
ASCII normalization, supports both startup ISO-alias policies and Japanese/Thai
compatibility extensions, and exposes exact Java hash/text values. Rust cloning
retains a reference; `java_clone` creates a fresh header. All 22 standard constants
retain their Java alias relationships. Script and extension metadata have explicit
storage for later factories/inventories. This model is not yet connected to
emitted Locale objects or String getters; global/property state, checked
constructors, BCP47 factories, provider inventory, and the remaining Java Locale
APIs still need integration.

`Locale::factory_legacy_parts` implements the cached factory identity used by
`Locale.of` and default initialization. It returns canonical constant headers or
reuses live dynamic headers; constructors still allocate fresh headers. Its weak
cache removes expired keys. Cache collection timing is not a Java GC guarantee.

`locale_defaults::LocaleDefaults` stores retained generic/DISPLAY/FORMAT headers.
Category slots initialize lazily from a candidate supplied by the embedding
runtime's property/factory path. Generic setters update all three headers;
category setters update only that category. Null validation precedes mutation,
and snapshots retain their header after subsequent setters or dropping the store.
Locks never escape into property reads, case conversion, or callbacks. The
embedding runtime still supplies actual global initialization, property reads,
exception conversion and any platform permission checks; this kernel alone is
not the full Java `Locale.getDefault/setDefault` facade.

Reproduce from the repository root with JDK 19.0.2:

```sh
javac -d /tmp/java2rust-case-generator scripts/GenerateJavaCaseData.java
java -Xmx256m --add-opens java.base/java.lang=ALL-UNNAMED \
  --add-opens java.base/sun.text=ALL-UNNAMED \
  -cp /tmp/java2rust-case-generator GenerateJavaCaseData runtime/java-text-case/data
cargo test --manifest-path runtime/java-text-case/Cargo.toml --offline
```

The independent Java oracle checks every BMP single-code-point input (including
surrogates), selected supplementary mappings, contextual and mixed Unicode
strings across 11 locales, and forward/stateful word queries across ROOT and
Thai locales. It checks exact units and reference identity separately. Explicit
cases cover Turkish/Azeri dot handling, Lithuanian combining marks and unchanged
prefixes, Greek final sigma, Thai segmentation, and fresh identical results.
The Locale oracle checks legacy constructor fields, hash/text, equality/clone
identity and resulting casing under both ISO-alias policies. It also compares
every standard constant and their complete reference-equality matrix with Java.

The binary uses little-endian lengths/integers and exact UTF-16 units. Property
bits 0–7 contain the canonical combining class; bits 8 and 9 are the JDK's cased
and soft-dotted predicates. Bits 10 and 11 record fresh-reference behavior for
one-code-point ROOT lower/upper conversion. Whole-string conversion must also
respect the first-conversion position, original-input context, and locale.
Unchanged units alone do not prove unchanged identity.

The provenance file pins the generator, binary, and relevant JDK class bytes.
No JDK implementation source is copied. `data/SOURCE-NOTICE` retains the installed
OpenJDK distribution's notices for the data source. The implementation and
generator are repository code; publication remains disabled.
