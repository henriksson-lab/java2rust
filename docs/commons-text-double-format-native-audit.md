# Commons Text 1.12.0 DoubleFormat Native audit

The selected closure contains the ISO-8859-1 `DoubleFormat.java`,
`ParsedDecimal.java` and `package-info.java` files at
`2c2d0818b0540c59f055f5174db51d0574af46da`. The inputs require no
runtime resources or third-party libraries.

The original declaration census has 145 explicit rows. It includes
nine types, eight constructors, 54 fields, 64 methods with bodies
and ten abstract methods. The two compiler-derived enum methods
`values` and `valueOf` and the package declaration retain their
metadata and API dispositions.

| Declaration group | Native disposition |
| --- | --- |
| `DoubleFormat` | Enum values, constructor references and the per-value factory payload initialize in the original order |
| `DoubleFormat.Builder` | Original fields, checked setters and supplier dispatch. Each build snapshots its options |
| `DoubleFormat.AbstractDoubleFormat` | Shared numerical preparation, nonfinite values, and format-option getters. The abstract finite-format method is a dispatch contract |
| Four concrete format classes | Independently emitted constructors and their finite-format operations |
| `ParsedDecimal` | Original fields, constants, parse, round and output methods |
| `ParsedDecimal.FormatOptions` | Nine method slots dispatched on the owning compiled format object |
| `org.apache.commons.text.numbers` | Package metadata on the pinned sources |

The finite-format methods use the most-derived format reference in the
`FormatOptions` adapter. Fluent calls retain the actual builder, and
`DecimalFormatSymbols` operations retain mutable symbol state through
all getter and setter calls. The provider reads Java UTF-16 code units.

The Native locale contract admits the original `Locale.ROOT`
constructor and explicit digit and separator values. Arbitrary locale
data or an untranslated Java locale provider has no executable Native
provider in this deployment. Callers of `Builder.formatSymbols` can
supply a compiled provider or configure the builder's symbol setters
with explicit values. The supported production algorithm uses the
original `ParsedDecimal` methods and operates entirely in Native Rust.

The declaration-by-declaration mapping is recorded in
[commons-text-double-format-declarations.tsv](commons-text-double-format-declarations.tsv).

The production-only Rust crate compiled with the final normal
Native producer. Its standalone two-row ingress probe matched
the original exception messages and the builder state at SHA-256
`72cc203c9c0e0b60b543c14f6c92def7ee56f83401db534a5394d65dd1283f9d`.
The probe used `RUST_MIN_STACK=8388608` and had empty stderr.
The JDK 19.0.2 oracle ran twice with Java 8 source compatibility
and UTF-8 output.

The separate translated observer matched all 16 Java rows at SHA-256
`ee18958c19772c84abdbf997cb25538c568e6ba991bd57f061382936aba2a4a2`
with empty stderr. The exact normal CLI and regular library were
`ec5f71f368704517af3b9e337f7febe1740d23bc5be9e3092715accb6ff8b327`
and `e1b3b6f40888aae1550a60412cf6312124ce0f69a31cadb31987de573919ffb7`.
The oracle covers the four modes, builder snapshots, supplier
dispatch, localized symbols, signed zero, nonfinite values, rounding,
exponent transitions and validation. It is available as
`text-double-format` in the parity runner.
