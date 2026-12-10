# GATK, HTSJDK, and Picard Native baselines

The corpus registry lists 21 ordered source packets with exact Git commits and
SHA-256 digests. Each packet has one to three Java files, no resource files and
no third-party Java dependencies. The GATK, HTSJDK and Picard worktrees can
remain untouched because the runner reads the selected regular files from
pinned Git objects. Original Java compilation uses JDK 19.0.2 with
`--release 17`, disabled annotation processing and empty class and source paths.

The first three production-only baselines used the authenticated regular
Native build whose CLI SHA-256 is
`ec5f71f368704517af3b9e337f7febe1740d23bc5be9e3092715accb6ff8b327`
and whose regular library SHA-256 is
`e1b3b6f40888aae1550a60412cf6312124ce0f69a31cadb31987de573919ffb7`.
The original declaration census and baseline outputs are archived separately
from the Java and Native caller runs.

## GATK UnsignedTypeUtil

The production-only packet generated and passed Cargo check. The original
census contains one class declaration, four static method bodies and a
javac-derived public no-argument constructor.

| Declaration | Generated disposition |
| --- | --- |
| `UnsignedTypeUtil` | Native source owner and Java binary class name |
| `uByteToInt(byte)` | Signed byte promotion followed by the 8-bit mask |
| `uByteToShort(byte)` | Short cast, Java integer promotion and the 8-bit mask. The declared result is `int` |
| `uShortToInt(short)` | Signed short promotion followed by the 16-bit mask |
| `uIntToLong(int)` | Signed integer promotion followed by the 32-bit mask |
| Derived `UnsignedTypeUtil()` | Native payload constructor. Erased reference ingress remains under verification |

Two independent original Java runs and the standalone Native caller returned
65,804 identical rows and empty stderr. The rows cover every byte and short
bit pattern and representative 32-bit input patterns. The common output
SHA-256 is
`e027f5a024cb3a99a535d1b0f9952da4f291d17fc756918c04b47bcee2a6ccdf`.
The Native run used `RUST_MIN_STACK=8388608`. Review of the normal dependencies
and executable linkage found that the Java process references flagged by the
source scan are in a dependency module compiled only under `cfg(test)`.

The separate original Java constructor probe compares two births and an alias
through `Object`. It checks the binary class name and the relationship between
`hashCode`, `System.identityHashCode` and inherited `toString`, which keeps the
expected output deterministic. The frozen translator allocated both births
as distinct `Rc` values but placed them in legacy erased boxes.
`System.identityHashCode` then rejected the operand for lack of a proved
canonical header. The cross-function repair should preserve the existing
shared allocation across erasure, local storage and identity operations.
The probe also needs to verify inherited equality and text on that same
allocation after compilation succeeds.

## GATK KV

The production-only packet emitted Rust. Compilation failed at six sites.
Wildcard-cast lowering creates a source class view, then the local declaration
and its consumers try to handle it as an invented concrete generic pair.
The capture emitter expects a mutable `RefCell` even though the generated
owner is immutable and shared. The two generated hash paths supply legacy
erased boxes to a runtime entry expecting canonical erased arguments.

The smallest whole-path repair retains the original immutable allocation in
the wildcard view and carries the view shape through binding and field access.
The public factory and private constructor need nullable generic inputs,
including the checked factory-to-constructor transfer and the constructor
assignments. The getters must return the existing nullable slot. The Object
boundary must publish virtual equality, hash and text on the same retained
header, including when a pair itself is a payload. This is a carrier and
cross-function change. The hash call also needs to stage both retained
argument values before running either callback.

Two Java oracle outputs match at
`721ca42c6cfc5ca55b0138626dce023f457e746752a09ef8e4e106bd0f7d3c9e`.
The probe checks nullable arguments, aliases, erased generic equality,
key-before-value callbacks and key inequality short-circuiting.

## HTSJDK BlockCompressedFilePointerUtil

The production-only Rust crate compiled. Inspection against the original
showed that packing, signed comparisons ordered as unsigned, offset masking,
and wrapping shifts preserved the original paths. Formatting drops integral
width before rendering the radix. Java prints sixteen hexadecimal digits for
`-1L`; the frozen provider parses the text as `i128` and prints thirty-two.
The explicit `Locale.US` overload also loses its locale. The Java default
FORMAT locale can affect decimal digits while leaving hexadecimal digits
unchanged.

The formatter kernel needs typed integral arguments at each selected
directive. It must preserve deferred printing and reference-array rereads.
Explicit locale and FORMAT defaults need routing across the call and provider
boundary. These are cross-function changes with separate observable effects.
Two Java oracle outputs match at
`d7e4d6f0976a577ed53ce03b4ed8b41a370bbd8a790744c0b85df2a0575a11a6`.
