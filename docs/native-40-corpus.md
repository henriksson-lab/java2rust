# Forty Native corpus packets

The ordered queue starts at `jts-number-util` and ends at
`htsjdk-custom-gzip-output` in the corpus registry. Each of the 40 recipes
pins its upstream Git commit, names each production source explicitly, and
records the source SHA-256 and UTF-8 encoding. The queue contains 14 JTS,
13 HTSJDK, 5 exp4j, 5 Jahmm, 2 GATK, and 1 Picard packet. Its 25 one-file,
12 two-file, and 3 three-file packets passed standalone Java 17 compilation
with empty class and source paths.

The packet builds run one at a time. The baseline translates only the
registered production sources and checks the exact emitted crate with
Cargo. Each observer calls the compiled Rust and compares its output with
two independent Java 17 builds of the original sources. Native observer
runs use `RUST_MIN_STACK=8388608`, an empty executable search path, and
an invalid Java home. Verification records the actual producer and source
digests before and after the run.

## JTS NumberUtil

The normal Native CLI from `fa3d4255e81a7b3db3b005f6ed8c0c2a9a248e2f`
emitted and compiled the one-file packet. Its CLI SHA-256 is
`f1924d83c8bb3fdc4890bd048b9c94377b8816469af1b78d2f1d7a090f9edc65`
and its regular library SHA-256 is
`686130a2fa59d36fdd520493b2ffe365a1ee9b282d40a0bc7e8462d9a8e9dc30`.

| Original declaration | Native disposition |
| --- | --- |
| `NumberUtil` | Compiled source owner `NumberUtil` with its original binary name |
| `equalsWithTolerance(double, double, double)` | Compiled `equals_with_tolerance` retains subtraction, absolute value, and the inclusive comparison |
| Javac-derived `NumberUtil()` | Executable default constructor `NumberUtil::new` |

Both original Java executions and the Native observer matched all 12
rows with empty stderr at
`5dce25f9787eaf452d95a5dfe2540b4a78848228e63898e34118c439e59425e7`.
The oracle covers the tolerance boundary, negative and signed-zero
tolerances, NaN, infinity, and the least positive double. The production
crate and its dependency linkage contain no JVM backend.

## GATK Trilean

The same authenticated Native build emitted and compiled the one-file
enum packet. The declaration census contains five explicit rows and
three javac-derived rows.

| Original declaration | Native disposition |
| --- | --- |
| `Trilean` | Compiled source enum with the original binary name |
| `TRUE`, `FALSE`, `UNKNOWN` | Distinct variants with original names and ordinal order |
| `of(boolean)` | Compiled branch returns the original true or false variant |
| Javac-derived `values()` | Executable helper returns a fresh vector in declaration order |
| Javac-derived `valueOf(String)` | Executable case-sensitive name lookup with checked nullable input |
| Javac-derived private constructor | Enum constant initialization is represented by the variants |

Both independent Java 17 runs and the Native observer matched all eight
rows with empty stderr at
`22cf47fb121e7ecb7a6a9cc5588fd2bdd04f4d9fd13f5a4eaee34fec1d8efb99`.
The oracle covers boolean conversion, declaration order, lookup identity,
independent values arrays, and the original exceptions for unknown and
null names.
