# GATK, HTSJDK, and Picard Native baselines

The corpus registry lists 21 ordered source packets with exact Git commits and
SHA-256 digests. Each packet has one to three Java files, no resource files and
no third-party Java dependencies. The GATK, HTSJDK and Picard worktrees can
remain untouched because the runner reads the selected regular files from
pinned Git objects. The initial Java compilation used JDK 19.0.2 with
`--release 17`, disabled annotation processing and empty class and source
paths. All 21 current oracles were subsequently built and run twice from the
pinned sources with OpenJDK 17.0.21.1. Both runs had empty stderr and
matched the corresponding current oracle bytes. The OpenJDK 17 runtime
module image SHA-256 is
`0251877336b38e6f670eef4980f77e1d66f10d0c23a4eb7ede77fc6727190263`.

All 21 production-only baselines used the same authenticated regular
Native build. Eight passed Cargo check and 13 recorded a failure.
The source and producer guards matched in every run. The CLI SHA-256 is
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
| Derived `UnsignedTypeUtil()` | Native payload constructor with a retained reference through erased Object locals in the diagnostic candidate |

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
The diagnostic candidate now compiles and the standalone observer matches
both Java runs for all five rows with empty stderr. The digest is
`6debce52199106936316dcc59fd1edccd6942855838987c597dfa2f4a097381d`.
The original producer and source hashes stayed equal through replay.
The final authenticated producer replay remains pending.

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

A diagnostic producer now compiles the exact production packet with the
owning wildcard local and checked expanded hash arguments. The authenticated
compiler at `40edd48` also compiles that production packet. A standalone
probe of the immutable String paths matched both Java runs for all four
rows, covering getter identity, equal and unequal pairs, hash and display.
The output digest is
`64d0b24ccc0e9b0d69ea7d37afca8998a272622d44566c831539e06ef282cfa3`.
Co-translating the full Java caller produces six compile errors in that
candidate. Its translated calls with null reach both factory formals and
the private constructor. A later diagnostic build also preserves nullable
formals in the production-only packet. Its standalone nullable String
probe matched both Java runs for absent and mixed payloads, getter
identity, hash, equality and display at
`f65d2b650ae0b28d2eb022d92b158254c5fd8d080c63810b495700538ef2ca4e`.
The wildcard caller needs dependent getters that return retained erased
values and a transport that can pass the view to the original Object
entry point. Explicit `Object` instantiations need cloneable canonical
reference storage that retains the original hash, equality and display
operations. The caller currently uses noncloneable legacy erased boxes.

The exact pinned KV source also generated and passed Cargo check with a
separately translated callback fixture on the normal Native CLI
`7da5a2a91c510197e3057918f0f5f8b16b29f36c478ac2f28519a16e53b78b15`
and regular library
`dc19bcbb916c2803b07c1bfedbc3070c1a804c70c8f9a7c0edc3b6bbbf6bfa6c`.
The Native observer matched all 13 rows from both original Java 17 runs
with empty stderr at
`721ca42c6cfc5ca55b0138626dce023f457e746752a09ef8e4e106bd0f7d3c9e`.
It uses the original typed getter results and checks the wildcard view's
identity against the typed owner. It then exercises `equals` with a
second generic instantiation and runs the translated payload's equality,
hash and text callbacks. Translating Java calls to wildcard getters and
inline `<Object, Object>` factory calls remains separate work.

| Original declarations | Native disposition |
| --- | --- |
| `KV<K,V>`, `key`, `value` | Class metadata and immutable owner with retained, independently nullable fields |
| `of` and the private constructor | Executable generic factory and allocation, preserving null and aliasing |
| `getKey`, `getValue` | Executable typed getters returning the original retained references |
| `equals`, `hashCode`, `toString` | Executable checked Object operations with the original callback order |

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

The JDK formatter snapshots the FORMAT default before parsing the template.
The explicit overload bypasses that lookup. A decimal renderer can reuse the
existing Native process property and FORMAT category state. The pinned date
bundle contains `DecimalFormatSymbols.getZeroDigit()` observations keyed by
exact Java locale names, including US and Egyptian Arabic. That lookup can
supply digits without initializing Date or timezone state. Locale keys outside
the observed provider profile still need explicit treatment. Typed decimal
and radix conversions preserve an ASCII sign and keep hexadecimal digits and
literal template text independent of locale.

The original census contains the class, five constants, nine methods and
one javac-derived public constructor.

| Declaration | Native disposition |
| --- | --- |
| `BlockCompressedFilePointerUtil` | Owner with a Native payload and original class metadata |
| `SHIFT_AMOUNT`, `OFFSET_MASK`, `ADDRESS_MASK`, `MAX_BLOCK_ADDRESS`, `MAX_OFFSET` | Associated constants with their original Java widths |
| `compare`, `areInSameOrAdjacentBlocks` | Executable ordering and adjacency checks |
| Both `makeFilePointer` overloads | Executable packing and bounds checks with typed exceptions |
| `getBlockAddress`, `getBlockOffset`, `shift` | Executable shifts, masks, and checked repacking |
| `asString`, `asAddressOffsetString` | Executable formatting with the FORMAT default and explicit US locale respectively |
| Derived `BlockCompressedFilePointerUtil()` | Native no-argument payload constructor |

The expanded primitive radix repair preserves byte, short, int and long
width through the formatter callback. The focused regression passed. The
exact HTSJDK production source translated with an opt0 diagnostic candidate
and its standalone width probe matched three Java rows with empty stderr.
Those rows include `-1L`, `Long.MIN_VALUE` and an ordinary positive pointer.
The SHA-256 of their common text is
`60251984db2c82ce45aea5d6fcfeb4c9746f43546877ed77901b007cd273cafd`.
The four formatter array preservation fixtures had identical outcomes
against the frozen producer and the candidate. One passed and three had
existing compile errors involving array display, erasure or retention.
The authenticated `40edd48` production build and standalone Native probe
matched the first 13 oracle rows, covering packing, signed comparisons,
full-width hexadecimal output, shifts, and validation exceptions. The
common output SHA-256 is
`ab159d244a37f0ae5ac6bbec9584dd8ce241f5c1676178d6a198e464608f2359`.

A diagnostic co-translation exposed the existing `Locale.setDefault`
and `Locale.forLanguageTag` gaps in the Java caller. For the production
comparison, the Rust caller installs the equivalent FORMAT defaults
through the Native process bootstrap. The generated owner selects the
two exact original formatter descriptors and captures decimal digits
after evaluating its arguments. The Native integral formatter uses
the bundled decimal digits and preserves literal text and hexadecimal
digits.

An independent JDK probe confirmed the sign, digits, and unchanged
literal and hexadecimal output for those profiles. It also confirmed
that a null explicit Locale uses ASCII with an Arabic FORMAT default,
and that `setDefault` checks the category before the locale. The bundled
data reproduces the four base profile digits. The probe's
`ar-EG-u-nu-latn` locale uses ASCII on Java and has no exact bundled key.
Numbering-system extensions therefore need their own profile resolution.

The authenticated default javac protocol already records both
`String.format` descriptors and expanded Object varargs at the two
production call sites. It also records the exact category setter and
language-tag factory descriptors in the caller. A separate Java ordering
probe confirms that argument evaluation can change the FORMAT snapshot
for the current call, while a display callback changes only later
calls. This is preparation for lowering and runtime verification.

A frozen Native candidate generated the exact one-file packet and
passed Cargo check. The emitted `asString` captures the FORMAT default
and `asAddressOffsetString` passes the retained `Locale.US` constant to
the locale-aware typed formatter. The Native caller matched all 15
rows of both Java runs at the full digest above with empty stderr,
empty `PATH`, and no JVM linkage. Source, producer, and generated
crate hashes matched. The frozen CLI SHA-256 is
`07fa1f6f4ba70c8c6db1c88d131b348e2f4c7a7e45e2c2d8a4a9d1d52a117c10`
and the regular library SHA-256 is
`12ae81660f09f2414261225656bb266ca8dc8d5164ad1e8776047cc97bd21baf`.
The checked caller is `scripts/corpus-observers/htsjdk_virtual_file_pointers.rs`.
Its Cargo manifest uses the generated crate as `translated` and the
same `java-text-case-runtime` path that the generated manifest uses.

The translated formatter entry points use the built-in locale provider
data. An exact profile from that bundle is required for decimal digits.
An externally supplied Java locale provider would need its Native
implementation and profile data included at translation or linked
through an explicit Native provider interface. The full queue and
prior-corpus replay on the final producer remain pending.

## GATK LRUCache

The checked Native baseline emitted the subclass but failed on the
`LinkedHashMap` initialization prerequisite, the selected `super` constructor,
and inherited `size()`. The generated struct stores the capacity without its
map state. The current superclass-to-`Map` conversion would create a second
map with its own entries.

The pinned JDK classes `Map`, `AbstractMap`, `HashMap`, and `LinkedHashMap`
have no class initializer. `Map` provides default methods, while
`Cloneable` and `Serializable` do not. The frozen candidate verifies
these dependencies for the default Native backend and removes the
LRUCache initialization diagnostic. The `super(...)` and `size()`
diagnostics remain.

The source subclass and its superclass and interface views need to retain
one map allocation with a live access-order chain. The existing ordered
entries provide a starting point for the backing state. Construction needs
the selected parent initializer with wrapping capacity arithmetic and the
parent's validation before the source field write. Inserting a new mapping
invokes the source eviction method with the live eldest entry after insertion.
The callback must run without holding an exclusive map loan. On success, the
parent removes the eldest through its key operation. Successful access and
replacement can reorder entries, including a present null value. Entry views
and fail-fast iterators need to observe the same changes.

Two independent Java runs match at
`16851f4eabac6e02b3a5a495b9ba098aecca7caff3a3f7f387d2b7d79dedd8cf`.
The 16 rows cover order, eviction, replacement, null access and constructor
validation including integer overflow.

The checked HashMap runtime now validates the stock capacity and load
factor and uses the resulting thresholds on allocation and growth.
A focused observer matched all fourteen Java 17 rows with empty stderr
at `916d5288e8a4220c9e88b10cc136c1cadbc92f54ea96926263378dd891443116`.
The rows include invalid constructor messages and iteration order across
growth with two load factors. The checked removal and cursor regression
also passed on that producer.

The checked LinkedHashMap runtime now keeps insertion and access order
alongside the HashMap bins. The Java 17 and Native observer outputs match
at `02b457feeb08ed63cb1cd7f937f77ae766ae1fd3fe9bb07dd6c746ad70f2710a`
with empty stderr. The rows cover null-valued hits, replacement, cursor
behavior on reorder, and order after growth. The same producer preserves
checked HashMap removals and the exact Graph and CompressedDataList rows.
The original LRUCache constructor, live eldest entry and virtual eviction
hook still need to use this backing state.

A later Native runtime keeps one live value cell for each linked entry.
Replacement and access reorder preserve the entry identity. Removal detaches
the retained entry. Treeification and untreeification publish replacement
entries as observed by Java. A new insertion commits before the hook. If
the hook returns true, removal hashes the original eldest key again.
The focused runtime observer matches both Java 17 runs across nine rows at
`3b838941fdbd1db7bbe9634ada2d78e506043657a9d352ccecbd9a727f729b5b`
with empty stderr. The cases include reentrant replacement, an exception
from the hook, an exception while rehashing the original eldest key, and
the entry identities after a tree-bin split. The original LRUCache still
needs to emit a checked superclass constructor and virtual eviction call.

The pinned LRUCache now generates and compiles with the original checked
LinkedHashMap initializer and a retained source eviction hook. Both Java
17 runs match the Native observer across 16 rows with empty stderr at
`16851f4eabac6e02b3a5a495b9ba098aecca7caff3a3f7f387d2b7d79dedd8cf`.
The Native observer also checks that repeated owning projections retain
the identity of the original source allocation. The adapter holds that
allocation while the table lives in its existing shared superclass
storage. The hook receives the live eldest entry after insertion.

A separate translated subclass mutates its own fields during the hook.
All three rows match Java 17 with empty stderr at
`d77b710462e54944da82ec96da4479e470905b9ac91a7acda5f723ee0c8b28be`.
The hook sees a non-null entry, replacement skips the hook, and an
overflowed parent constructor fails before the subclass initializer.

| Original declarations | Native disposition |
| --- | --- |
| `LRUCache`, `LRUCache(int)` | Executable source type and constructor with checked parent initialization |
| `serialVersionUID` | Original private constant metadata, value 1 |
| `maxCapacity` | Retained final instance field |
| `removeEldestEntry(Map.Entry<K,V>)` | Executable source method receiving the retained linked entry |

Java serialization of an arbitrary future class requires its untranslated
class implementation and serialization protocol. A Native caller can
serialize data explicitly using the application's own format and compiled
types. Passing an owning cache into Native code uses the verified
adapter. Ordinary co-translated Java upcasts and Map.Entry methods inside
other source eviction overrides still need their own replay.

## HTSJDK Murmur3

The authenticated production baseline generated and compiled. Both original
mix methods call `Integer.rotateLeft`, whose emitted facade panics. The
primitive rotation can share Native static owner selection, Java formal
argument coercion, and Rust's width-masked rotation. The emitted arithmetic
and individual UTF-16 reads otherwise preserve the source on inspection.

The original public hash entry can also receive null and throws on the
first `CharSequence.length()` call. Its emitted signature requires a reference.
The Native signature and call sites must retain the null state until the
existing checked sequence operation. The Java probe checks signed seeds,
raw surrogate units, exact interface read order, callback exception identity,
null ingress, and private numeric methods. Two runs agree across 92 rows at
`fe15247e0d3f9052986531dd9a75fada23ae00e29860daf4c81d1b97725e856d`.

The integer rotation regression passed for both widths, both directions,
out-of-range distances and a source method with the same name. The exact
Murmur3 packet generated and compiled using a separate opt0 diagnostic build.
Its Native observer matched all 91 non-null Java rows with empty stderr at
`8e268d95f1b5f99a048e5b8d71d2c5835d6092a58b6838c2eef18026d580029d`.

A second opt0 diagnostic producer emitted a nullable borrowed CharSequence
entry and passed the full 92-row replay with empty stderr. The JDK
NullPointerException is raised at the requested length call. Focused
contracts also passed for a deferred null dereference, a translated String
and a translated CharSequence implementation. The exact output is the
92-row Java digest above.

The authenticated opt1 Native build also generated and compiled the pinned
packet. Its standalone observer matched both Java runs across all 92 rows
with empty stderr. The CLI digest was
`d6fcfd1d8087c4fbd3be2509631a413b36bbfd7048834a28170bf027b0fff166`
and the regular library digest was
`46fd5e3821eae3fdbfcd2675b390d0728433af6595d2205ebbebe94f8a14ebf1`.
The component verification passed on those two artifacts. The standalone
observer ran with an empty PATH and no JVM libraries in its dynamic
dependencies. Replay on the final queue producer is still pending.

The original javac census has ten declarations and no derived member rows.

| Declaration | Native disposition |
| --- | --- |
| `Murmur3` | Emitted source type and final class metadata, with the original Serializable and Object ancestry |
| `serialVersionUID:J` | Emitted static constant with value 1 for the serialization marker metadata |
| `seed:I` | Retained signed 32-bit field |
| `Murmur3(I)V` | Native constructor stores the original seed |
| `hashUnencodedChars(Ljava/lang/CharSequence;)I` | Checked UTF-16 length and code-unit dispatch, nullable input, and native mix and finalize calls |
| `hashInt(I)I` | Executable original zero fast path and signed-width mix |
| `hashLong(J)I` | Executable original zero fast path and low/high word mixing |
| `mixK1(I)I` | Wrapping products and 32-bit rotate |
| `mixH1(II)I` | XOR, 32-bit rotate and wrapping affine mix |
| `fmix(II)I` | Executable unsigned shifts and wrapping avalanche |

Serializable is retained as class metadata. Murmur3 declares no read or
write hooks. An application that needs Java object-stream compatibility
must separately include and verify a Native serialization provider.

## Picard UnsignedTypeUtil

The production packet generated and compiled with the authenticated frozen
producer. The four widening methods retain the same casts and masks as the
GATK utility. Its fifth static method delegates to the Native
`Float.intBitsToFloat` provider, which uses `f32::from_bits`. Two independent
Java runs and the standalone Native caller matched 65,810 rows with empty
stderr at SHA-256
`bcf9cc4c72ca036737d1a379262fb36eeda3d779795c160e6581420bccd0c8df`.
The raw floating-point checks include signed zero, finite values, infinities
and quiet NaN bit patterns. A separate diagnostic Native build verifies the
original constructor through erased Object ingress. Its five rows agree
with both Java runs for alias equality, distinct births, binary class name,
hash identity and inherited display. The output SHA-256 is
`5157fdcc9b7abebe5fc9aa5a52a2a4ec53589a65eaa3939d07aaaba9d9e34832`,
with empty stderr. Authentication on the final queue producer is pending.

## Next original Java references

Each observer was compiled with its exact production packet and run twice
with identical stdout and empty stderr.

| Packet | Rows | Stdout SHA-256 |
| --- | ---: | --- |
| HTSJDK ComparableTuple | 12 | `0aa759ffe89ea63d688c876034e9ca322fd86fe28f4deead69ca28864982f71e` |
| GATK CloseAtEndIterator | 11 | `9dcc57f278cf4b8d293d0ec24751babc2bd0b1181ec7193ee243e464f5b1e044` |
| HTSJDK Lazy | 12 | `2f9327aba4de3ff8944c5f3d717a5f461667bc4844318ee53e3a0d6d657f78e2` |
| Picard GraphUtils | 7 | `a91500d7886cd826e4c12766741985685ad0c9d61564c118e24bf5220c6e2d48` |
| GATK CompressedDataList | 8 | `3b330be74153d47dbfd0c47b7619243e802455b254b05ee6104d5dca74274ec8` |
| HTSJDK PeekableIterator | 10 | `35c635fa5d96fa0440617fd8ce046d345591b8159387ccbdcd72080f3ddf0aeb` |
| HTSJDK CoordMath | 15 | `bd5bb51057403dccce840fe068e3f828f9ff85a198b1c9c6b739fe87d5264fe9` |
| Picard SeriesStats | 5 | `f35fa9a61703b8e9a29496bebecc0f1cf8b0bc87b2dc7bb157b7bdf59d590514` |
| GATK SetSizeUtils | 75 | `0bb480f42c78496fe0999f57d4aa1268035f09b97a420bb008ee5e6603d4dfd1` |
| HTSJDK PositionalOutputStream | 8 | `98e4d595fe84722f0ae3e43b06c9cba8e5604a2dcbaf933b9a132b8634ae5e97` |
| HTSJDK Histogram | 19 | `8fc136659c0d0bcde510da333a5227839541a400855de099d5a3d7acafbce0d1` |
| Picard CircularByteBuffer | 8 | `166484f7702a2b36b504cc6bc2b97dfc866bf54bea659e7a1c630106e2ccf40a` |
| HTSJDK DateParser | 20 | `c985b1622b64ed734d8780b3bca26e9697be5711a20f2d1f39b93c54e6139e40` |
| HTSJDK AbstractIterator | 8 | `797a7a8ca15c10aa8566eb2b6cedbdf389da0553e481046cf157e3b3d57e49d7` |
| HTSJDK ListMap | 5 | `5bacdeb78fcd6210fcd9bb1fa39ff8f19328d05ffc33a7db6c34ac713a426a60` |

### HTSJDK ComparableTuple

The authenticated baseline fails at the generic wildcard cast, at child
construction, and in the comparison bounds. The wildcard view loses its
carrier both in the parent and in the inherited child method body. The KV
repair must extend to public field reads and views retaining either actual
allocation. Tuple's direct payload equality calls the receiver virtually
even when the second payload is null. The child constructor moves the two
references into its parent storage and needs to retain their headers for
the subsequent Java null check.

The emitted `Ord` path reduces comparison outputs to their sign. The Java
oracle returns 17 and -19. Reuse checked Comparable dispatch with the
original integer result and keep its bound off inherited Object operations.
The erased bridge also needs the checked cast selected by javac.

A separate two-file generic constructor fixture verifies that the parent
storage and the child body receive the same Java reference while using
their own lexical parameters. Its Java 17 and Native outputs agree for
the null rejection and reference-identity rows at
`6d6361b68daae78e7c7d8f71adf742683c1f1455bb433f48888f9e9347a48d8b`.

A separate frozen build reduces the exact packet's compile errors from 23
to 12. The remaining errors involve `compareTo` and the Rust ordering
bounds. The wildcard class view now retains reads of the original public
final fields and the direct checked Object operations.

A two-file Native regression matches seven Java 17 rows with empty stderr
at `2d4344e83fb5910afcff32cca100f5dfcdf25e07f2d0b53c549caa44185bdfc2`.
It covers a child that hides its parent's generic field, dispatch when two
owners share one payload, `equals(null)` on a present payload, and virtual
`hashCode`. The same producer preserves all thirteen compiled-payload KV
rows.

A later frozen build compiles both exact ComparableTuple files. Its
authenticated inherited field calls dispatch through the retained
Comparable operation and return the original signed `int`. The shared
class ABI no longer requires Rust ordering for those binders.

A two-file Native regression matches the four Java 17 rows at
`824e47db08482c7672c20c255d9a15cedfc7c007f682dc836c92ab9972cab344`
with empty stderr. The comparisons return 17 and -19 in opposite
directions. The callback receives a null argument and returns the minimum
signed integer. A null receiver throws before any callback runs. The
standalone Native observer also checks a null containing operand.

The same frozen producer translated both pinned files with a Java
Comparable payload supplied at translation time. The Native observer
matched both Java 17 runs across all twelve rows with empty stderr at
`0aa759ffe89ea63d688c876034e9ca322fd86fe28f4deead69ca28864982f71e`.
The replay exercises the signed field callbacks, both original class
identities, nullable fields, virtual equality, hashing and text, and
the constructor's null rejection. It enters through the emitted typed
comparison and the erased Tuple class view. A raw Comparable call on
the parameterized Tuple allocation still needs its own executable
bridge and replay.

An independent one-file Native case now executes the original raw
`Comparable.compareTo(Object)` invocation on a compiled source payload.
Both Java 17 runs match the five Native rows with empty stderr at
`3920e3251b08342379c163cea2e9a7c2a24413c15ab5fbad728e3bf8a5153bc8`.
The original receiver cast happens before the argument call. A null
receiver survives that cast and reaches the invocation after the
argument call. A null argument reaches the source callback, while the
callback's bridge rejects an incompatible object. The last row returns
`Integer.MIN_VALUE` through the raw interface.

The pinned ComparableTuple and Tuple sources also pass all ten rows of
`RawComparableTupleBoundary` against Java 17 with empty Native stderr at
`bfd448bca065922f7bee3b207a11f37251ed5b2ecea37f0b3f44ad08938c8a5c`.
The erased bridge checks the original ComparableTuple class, then reads
only the fields the comparison reaches. Each read retains the original
field reference across generic instantiations and preserves the signed
comparison result. The fixture covers foreign classes, both null operands,
and comparisons that either skip or reach an incompatible second field.

### GATK CloseAtEndIterator

The authenticated baseline fails to compile. It uses optional fields with
required constructor arguments, a legacy boolean iterator call, and plain
Rust next and remove entries with Java exception propagation applied to
them. The bulk call targets a Rust closure operation and loses the
contravariant Java Consumer slot. The iterator carrier currently publishes
has, next and remove, so an upcast would also lose a source bulk override.

Keep the real iterator and closer headers. Use checked iterator dispatch
and add a bulk virtual slot that falls back to the original Iterator
default implementation. The default checks the Consumer for null before
iteration. A compiled override receives the actual nullable callback.
AutoCloseable needs a checked native SAM carrier. The existing
RuntimeException cause constructor can preserve the original exception
when the closer participates in checked dispatch. The outer handler must
continue to catch Exception, while Error propagates through it.

The retained AutoCloseable fixture matched both Java 17 runs with empty
Native stderr and stdout digest
`9eca150f4a24f87530ad4ee8b305b78bd4bb7b1ba7f0c2b1ad8de965d7b0a988`.
It verifies that the checked close call observes a stored alias and
propagates the original throwable. The same producer matched all ten
PeekableIterator rows. The pinned CloseAtEndIterator emits independent
nullable constructor slots and checked hasNext, next, remove and close
calls. This replay still fails Cargo check at the bulk Consumer calls.

A subsequent frozen build compiles the exact packet with checked bulk
dispatch. A Native host supplies the delegate and closer references and
matches all eleven Java 17 rows with empty stderr. The exact packet
retains the original nullable callback through an override and lets
the default Iterator implementation perform its own null check. The
stock ArrayList cursor runtime separately matches Java 17 during removal
from inside the callback, including the cleared null slot, at
`36a96cfe71880a80113b45a0b0c336da19b14643dd084837521e6122fce1d873`.
The same Native probe checks that a callback failure leaves the first item
available to the next call.

A later frozen build also translates the Java delegate and its caller.
The named and inline source conversions both match the five Java rows at
`8915654c2e043cecd8e1c7afc1e08d4d771e36740e8ecbd3aa290ef738ced079`
with empty stderr. These cover identity across repeated iterator upcasts,
null Consumer forwarding, checked `Consumer<Number>` dispatch, checked
exception identity and one close after the delegate reports exhaustion.
The same producer preserves all eleven exact CloseAtEndIterator rows,
all ten PeekableIterator rows and all eight CompressedDataList rows.

| Original declaration | Native disposition |
| --- | --- |
| `CloseAtEndIterator<T>` and `Iterator<T>` binding | Executable class with a checked erased iterator view and source generic metadata |
| `iterator` and `closeable` | Retained, independently nullable reference fields |
| `CloseAtEndIterator(Iterator<T>, AutoCloseable)` | Executable constructor retaining the two references |
| `hasNext()` | Checked delegate call, followed by checked close on exhaustion |
| `next()` and `remove()` | Checked delegate calls with original throwable propagation |
| `forEachRemaining(Consumer<? super T>)` | Checked delegate bulk dispatch with a nullable Consumer view |

Native callers supply compiled iterator, Consumer and AutoCloseable
implementations or compatible Native host carriers. Constructor arguments
and bulk callbacks cannot execute an implementation supplied after
translation as untranslated Java bytecode.

### HTSJDK Lazy

The authenticated production baseline compiles. Its constructor
requires a supplier, the getter wraps every successful result in Some,
and clone copies the cached state. Concurrent callers need one retained
allocation and the synchronized Supplier carrier. Lazy's initialized flag
has to distinguish a successful null result from an uninitialized value.

Reuse the reentrant monitor and source-handle entry. Keep the Java monitor
through the callback, release the payload loan before dispatch, and write
the nullable result and initialized flag only after success. A nested call
can already have committed a value when the outer callback throws, so the
outer error path must leave that state intact. The default LazyInitializer
bridge needs to carry the same checked nullable result into Supplier.

A standalone diagnostic built against the frozen emitted Supplier,
monitor, and `LazyInitializer` default method matched all twelve Java
rows with empty stderr at
`2f9327aba4de3ff8944c5f3d717a5f461667bc4844318ee53e3a0d6d657f78e2`.
It held the monitor across the callback and released the payload loan
before invocation. The initialized flag and cache form one commit after
success, which preserves a nested success on outer failure and permits
an outer success to replace the nested result. The translation still
needs to emit the retained receiver, the two nullable Supplier slots,
and the original interface upcast through that receiver.

Original javac attribution selects `java.base` `Supplier.get` for the
stored field call. `LazyInitializer.get` independently selects the
source `make` declaration. Both selections erase to `()Object`.
The declared generic binder and the physical nullable callback result
therefore need separate evidence during signature solving.

A later frozen compiler emits both nullable slots on the pinned class.
The constructor accepts `Option<Supplier<Option<T>>>` and the getter
stores the checked callback result directly as `Option<T>`. The
standalone Native caller matched both Java runs for all eight serial
rows covering missing Supplier ingress, cached null, result identity,
exception identity and retry. Both producer and original source
hashes matched before and after the replay. The Native process ran
with an empty PATH, an unusable JAVA_HOME and no JVM libraries in its
dynamic dependencies. Its stdout digest is
`66cb39a7e63020efcd94d1482df55364995079d8f25ad5dc7e4e8c67d02ef83a`.
The focused generated-package regression independently passed with
`RUST_MIN_STACK=8388608` and covers both nullable slots on a generic
source owner.

An authenticated emission of a materialized `Supplier<String>` passed
to the constructor widens the callback's physical result to the same
nullable slot at its producer. The original source parent receipt also
keeps the `LazyInitializer` binder through its JDK `Supplier` parent,
allowing diamond inference to select `Lazy<String>` and the checked
default-method adapter. The two-file diagnostic package compiled and
matched three Java rows with empty stderr for a stored callback, a
forwarded null result, and the legacy default method at
`f23eff5cf7c835cb609dd2f597e2528365a97b299bd4c6a01cf528c099baa2a9`.
An independent resolver probe verified both an imported Supplier parent
and a qualified Supplier parent with a sibling interface.

The exact one-file package now generates, compiles, and matches all
twelve original Java rows with empty stderr at
`2f9327aba4de3ff8944c5f3d717a5f461667bc4844318ee53e3a0d6d657f78e2`.
The Native caller runs with an empty PATH, an unusable JAVA_HOME and
no JVM libraries in its dynamic dependencies. The emitted owning getter
holds the original Java monitor, retains the Supplier header under a
short payload loan, and releases that loan before invoking the callback.
The Native replay covers both reentrant outcomes and two concurrent
readers. The same producer passed the three-row source-interface
interop probe and the package regression for concurrent calls and a
reentrant null result with `RUST_MIN_STACK=8388608`.

All ten explicit original declarations have Native dispositions.

| Source declaration | Native disposition |
| --- | --- |
| `Lazy<T>` | Source class metadata and a retained `Arc<Mutex<Lazy<T>>>` allocation for Java calls. |
| `initializer` | Optional synchronized Supplier with a separately nullable checked result. |
| `isInitialized` field | Shared state starts false and changes after callback success. |
| `instance` | Cache stores the original nullable result header. |
| `Lazy(Supplier)` | Constructor retains the supplied callback or null. |
| `Lazy.get()` | Executable synchronized getter with checked invocation, retry and reentry. |
| `Lazy.isInitialized()` | Executable read of the shared initialization flag. |
| `Lazy$LazyInitializer<T>` | Interface metadata and the instantiated JDK Supplier parent contract. |
| `LazyInitializer.make()` | Abstract callback declaration with an executable entry for admitted implementors. |
| `LazyInitializer.get()` | Executable default bridge to the implementor's `make`. |

`Lazy(Supplier)`, `get()` and the legacy default bridge require an
executable callback implementation. An arbitrary Java Supplier or
LazyInitializer added after translation has no Native body available
to those entry points. Deploy a pretranslated implementor or provide
a compatible checked Native Supplier with the same nullable result
and exception behavior.

### Picard GraphUtils

The authenticated crate fails to compile. A Rust Range reaches the checked
Java stream array terminal, which it does not implement. A separate range
loop leaves its block-valued bound undelimited. Nested reference-stream
traversal also loses the checked Consumer definition. The existing typed
Collectors.toMap path refuses fallible streams. The emitted fallback erases
the mapper arguments and produces an iterator with the wrong result item.

The selected nested `forEach` now records its `Consumer` dependency
from the emitted operation. A focused reproduction retains the checked
callback and emits its carrier. The frozen GraphUtils replay cleared
the missing `Consumer` diagnostic with matching source and producer
hashes. The remaining seven errors concern `Node` key operations and
the `Collectors.toMap` call and result.

The collect operation needs to run both typed mappers on the same retained
node and preserve their order and failure. Use the existing shared int-array
carrier across the callback and its two union-find helpers. Keep both
independent list searches with Java equality, and preserve the original
node identity in the result map and its live unmodifiable list view.
Checked map insertion needs Java hash and equality, including nullable keys
and duplicate-key failure. The Java Comparable bound supplies an interface
method, while the actual graph calls Object operations on these values.

A separate seven-row collector probe verifies traversal, key mapping, value
mapping, the null-value check, hashing, query-first equality, and duplicate
display in that order. Each earlier failure stops the remaining operations.
The standalone Rust diagnostic matched both Java runs with empty stderr at
`fa89fff8e9e3ec2091ca94a68a35a88eda05e1b73576e0fd2908db158f49fc20`.
The probe establishes the operation order for its selected inputs. Native
stream lowering and the produced map still need to retain these operations
and their original Object callbacks.

A separate authenticated reproduction reaches the fused collector with
an ordinary `List<String>` and an `Integer` value mapper. It emits the
key mapper's parameter as the only binding, leaves the independently
named value mapper parameter unbound, and borrows the key when the map
needs to retain it. A standalone diagnostic using the emitted String
and Integer runtime types matched three Java rows for this case,
including an exact duplicate-key exception and a supplementary character
in the input. This isolates mapper and result ownership from GraphUtils'
generic key and retained traversal requirements.

The original javac protocol confirms both packets select the same
`java.base` collector and stream declarations. `Collectors.toMap`
selects the static two-Function overload. `Stream.collect` instantiates
its erased Object return as Map. In GraphUtils the value mapper selects
`findRepNode(int[],int)` and returns a primitive int, while the probe
selects `Integer.valueOf(int)` and already returns a boxed value. This
protocol run used the existing Native profile and verified the pinned
GraphUtils digest before and after attribution.

The checked collector regression covers the authenticated sequential
String identity key and explicit Integer boxing path. The frozen
emission retains the original String header, gives the value mapper
its own binding, and keeps traversal and mapping errors inside the
checked iterator. The direct Native observer matched three Java rows
at `a6eadb978973ac675b60ca9d48ad3973d59ef2740cc8a75aaf33314ee68a7fa5`.
A second observer confirms that the first mapper or duplicate failure
stops later items and that the original Java catch sees the duplicate.
Its five rows matched at
`fcf70a140b390f9aaffcbbcb829c38cb7bfc28347919ee2ea5d58805020db2ca`.
The checked String-key collector now accepts primitive `int` mapper
calls when the exact original direct return supplies a bootstrap
`Map<…, Integer>` target. It boxes inside the checked value mapper,
after invoking either the original platform `String.length` or the
selected compiled source method. The latter is checked again against
the emitted `i32` return ABI after binding the lambda input. A Native
observer reproduced both Java runs for all four rows, including mapper
failure before discovery of a later duplicate and duplicate failure
before a later failing mapper. Output SHA-256 is
`557b844c69bf8615631d168677c56a8de669aabdb8b75904ae1307318ac135f9`.
The observer recorded empty stderr, no JVM linkage, an empty `PATH`,
and `RUST_MIN_STACK=8388608`. The generated Cargo regression passed
with the same stack setting for both implicit and explicit boxing.
Another observer distinguishes an unpaired UTF-16 unit from the
replacement character in stored keys and preserves the original unit
in the duplicate exception text. The UTF-16 observer matched both Java
runs with empty stderr at
`e8842ed7bdd93794710f21914525525abf02b91704e9460c4a7c1d7a9bb29d9a`.
The generated-package regression passed with `RUST_MIN_STACK=8388608`.
It also verifies that a fully caught duplicate leaves a plain Rust
return type and that the emitted value mapper can reuse the spelling
of the translator's key local.

The five Node key diagnostics occur at List.contains and List.indexOf.
Those operations need the query's checked Object.equals even for a
same-identity element or a null candidate. Copy only the reference
header under a short storage loan and invoke equals after releasing
both the graph and list loans. A generic operation contract must supply
that header and its original virtual dispatch. Rust ordering and a
structural clone cannot supply either. Keep the two original Node
searches independent so each can observe mutations and throw at its
original point.

A supplemental Java observer compiles against the pinned GraphUtils
and verifies null keys, reentrant reads during `equals`, the visible
list length after exceptions from each of the two searches, and
the operation order through a duplicate-key exception. Both Java
references matched all five rows with empty stderr at
`55d7fdda5b772c9899c5abc1c7ca8e7a7ed166010ed07ff94f7297e232bad94a`.

A second Java observer passes 16 distinct comparable keys with the same
hash through the pinned graph. Collection calls `compareTo` 59 times.
Looking up a fresh equal key calls it four more times. The key view
retains the original reference. Changing its hash makes it unreachable
until the original hash is restored. Both runs matched four rows with
empty stderr at
`4ed7749fc6e58ed75ec769382094441a76fea771275b8edb19d5f7e2b7dbe732`.
Checked map storage therefore needs both stored insertion hashes and
the original comparison behavior when a bucket becomes a tree.
[OpenJDK HashMap](https://github.com/openjdk/jdk19u/blob/master/src/java.base/share/classes/java/util/HashMap.java)

A standalone arena diagnostic reproduced these four rows with the same
hash and comparison counts. It covers the measured same-class collision
case and provides a check on the tree layout for the production runtime.

The checked list-query capability now follows the exact lexical
generic binder and selected forwarding calls. It supplies the existing
query-first Object.equals loop with the original owning header. Each
copy under a list loan retains the same allocation, and the original
virtual method runs after the loan. The checked result remains available
to forwarding methods and retained Consumer callbacks.

An authenticated generic Bag generated by the normal translator matched
both independent Java runs for all three checked lookup rows. The
SOURCE key reads its original bag during equality, and both the
forwarding method and the stream callback propagate the same thrown
Java object. Output SHA-256 is
`648708c97df4422ec24e783b44c710e8074a71a7678a2e4f0398850b60562c67`.
A separate instantiation stores a null and two equal-content String
references across storage and query. The Native observer matched both Java
runs at `0f8074c50ccfd29241898c758f495116065d473821df8d5208409c5089039f3f`.
Both Native observers recorded empty stderr, no JVM linkage, an empty
`PATH`, and `RUST_MIN_STACK=8388608`.
The generated Cargo package regression passed with the same stack setting.

The exact pinned GraphUtils replay cleared all five `Node: JavaMapKey`
errors. The direct and owning-handle `addNode` bodies now use two
independent checked queries. The remaining three compile errors are in
`cluster`. The untyped collector fallback cannot recover the mapper's
`Node` query operation, select `Collectors.toMap`, or materialize the
typed map from the traversal.

For diagnosis, a scratch copy of the emitted GraphUtils replaces only
the failing `cluster` terminal and leaves the generated list methods
untouched. The standalone Native observer reenters `getNodes` during
equality and matches both Java traces for the same-identity query and both
failure points. The three rows matched at
`747336171153a02550cd2126b5b707c432d61c7df506c307be24c69ee3433877`.
This isolates the list behavior while the complete packet still fails to
compile at the collector.

The focused range fixture now passes Java and Native execution after the
translator keeps fused IntStream ranges as Rust traversals and groups a
block-valued upper bound. The fixture covers an empty array materialization,
a populated array materialization and ordered checked callback execution.
The standalone host recorded `RUST_MIN_STACK=8388608`.

The exact pinned GraphUtils source now generates executable Native Rust.
The checked collector retains the original node header, lowers the second
mapper under its own lexical binding, and stores the original insertion hash.
The standalone Native observer matched both Java references for all seven
rows at `a91500d7886cd826e4c12766741985685ad0c9d61564c118e24bf5220c6e2d48`.
The generated Cargo package compiled and its Native observer matched
the same seven rows.
Separate Native observers called the same generated graph with compatible
checked Native key implementations. The five null, reentrant equality, and
duplicate rows matched at
`55d7fdda5b772c9899c5abc1c7ca8e7a7ed166010ed07ff94f7297e232bad94a`.
The four collision and mutable hash rows matched at
`4ed7749fc6e58ed75ec769382094441a76fea771275b8edb19d5f7e2b7dbe732`.
All three Native observers used `RUST_MIN_STACK=8388608`, an empty
`PATH`, no JVM linkage, and empty stderr.

The original javac census has 12 explicit declarations and one derived
constructor.

| Declaration | Native disposition |
| --- | --- |
| `GraphUtils` and `Graph` | Owner and generic type metadata |
| `nodes` and `neighbors` | Retained list allocations |
| `Graph()` and derived `GraphUtils()` | Executable initialization |
| `getNodes` | Live unmodifiable view over the original node allocation |
| `addNode` | Checked list searches around the original insertion |
| `addEdge` and `addNeighbor` | Original reference-identity test and neighbor writes |
| `cluster` | Checked traversal and typed hash table construction |
| `joinNodes` and `findRepNode` | Executable shared-array union and path compression |

The generated generic graph can consume Native keys that supply the
original checked reference and comparison operations. Executing a later,
untranslated Java key would require its original executable `equals`,
`hashCode`, text and applicable comparison bodies. The deployment
alternative supplies these through a compatible Native key implementation.
The exact GraphUtils source also compiled in a two-file translation with
a Java caller of the returned map. The original return-type proof now
uses the batch's declaration census. Native callers retain the checked
map carrier through local declarations, returns, and chained access.
The two-file observer matched five Java rows at
`80d0c971cc7916396653c7cae1b70f3d8ee9da7e3e561ca3480055c6de7a9efd`.
It exercises size, lookup, key membership, replacement, discarded
replacement results, and the checked exception when a missing value is
unboxed. A later two-file replay on OpenJDK 17 authority matched seven
rows at
`41d17badde1c9255c3718f709b15dbc126fe167ba3e2576ccecc92c944a5d817`.
The checked String-key map accepts nullable Object query references
and retains a missing lookup as null through a direct source return.
The runtime also matched ten Java rows in a separate collision probe
at `d8da19aef0a8b19471d5d08c52b87212c893b8c9faa0ffbd2ed2279326c1bc9b`.
That probe checks incoming-key equality across runtime classes, the
same-class comparison calls in a tree bin, exception propagation, and
the distinction between nullable key and value operations. Translation
of live map views and structural mutation during a key callback still
needs compiler or runtime work.

### GATK CompressedDataList

The frozen authenticated compiler rejects the anonymous iterator's four
fields at declaration reconciliation. The diagnostic candidate now
reconciles the anonymous owner and emits the source class methods. It
reports seven Rust errors covering anonymous iterator admission, shared
key and entry access and the Iterable initialization dependency.
The later authenticated normal-package replay with the generic list
repair reports six errors. Two concern admission of the original
anonymous iterator, two concern taking a key snapshot from a retained
map, and two concern traversing that map's entries. Both producer hashes
and the exact one-file pin matched before and after the replay.

The iterator retains the enclosing receiver, snapshots the sorted key
iterator once and reads counts from the live map at the original transitions.
Its next method can return the last key after exhaustion. Preserve that
behavior through the Native iterator adapter, including partial state
writes if a later map read fails. Keep the ability to store keys that have
no natural order. The original sorting and iterator construction are the
operations that can reject those keys.

The existing checked iterator can serve the anonymous class after verifying
the exact original JDK Iterator override set. It needs ordered field
initializers and captures for outward field reads. Both direct and Iterable
dispatch must receive the same retained enclosing owner. A retained map
entry cursor can cover an enhanced-for body that only uses copied children.
General Map.Entry values need live entry handles. Map.get and Map.put also
need checked query hashing, query-first equality, and a way to invoke
callbacks after releasing the map loan. These operations need to preserve
the distinction between an absent key and a present null value.

A reduced retained-map traversal compiled in the normal Native package.
The Native observer matched both Java runs for all three rows at
`663eccba51ad75c64df9edfd0537ec4c6db1b77242d9f937d6a6e6b56786aa5b`.
The original iterator can finish normally after a structural insertion
in the last loop body. Advancing after an insertion throws
`ConcurrentModificationException` when an original entry remains.
The Native cursor releases its map loan before running the loop body.
An entry retained by the body still needs its own live entry representation.
The checked sort producer also replayed the pinned GraphUtils packet
against both OpenJDK 17 oracle runs. Its seven Native rows matched at
`a91500d7886cd826e4c12766741985685ad0c9d61564c118e24bf5220c6e2d48`
with empty stderr and matching source and producer guards.

A separate reduced generic map passed Cargo check and matched six Java
oracle rows at
`039d26e2900890b98577d974803119039ee9acc1fffd21fa56b8f83fe9cec56a`.
A direct `keySet().toArray()` snapshots the original nullable key headers
into a fresh array with runtime class `[Ljava.lang.Object;`. Writes to
one array leave other snapshots and the map intact. Its sibling live key
view still observes inserts. The Native observer sorts the two text
labels for display.

The checked `Arrays.sort(Object[])` adapter passed the normal Native
package build and matched five independent OpenJDK 17 oracle rows at
`5983d9fa2ffd7182b4d9b4fec9cec99c54df13153cc22233b6aa897ccf58a64e`.
The observer verifies String reference identity, ordering of 128 boxed
integers, fresh array snapshots, and the original exceptions for a
mixed-class array and a null array. It ran with empty stderr, an empty
`PATH`, an unusable `JAVA_HOME`, and `RUST_MIN_STACK=8388608`.
The normal CLI and regular library digests were
`ca70d1e97472f64d44bf710a1d09b415e6e4427b9430b08c99dfdf6877a645a0`
and `be134a471642a2aff70e4a99b1b80df836081d53063af0f52ba909e8ee489d58`.
The algorithm replays stable Java ComparableTimSort through short checked
array accesses. A standalone diagnostic matched 20 additional Java rows
covering merge and gallop transitions, callback order, and partial array
writes on a thrown comparison.

An authenticated normal-package replay now dispatches a compiled final
class's direct `Comparable<C>.compareTo(C)` through its original owning
header. The bridge preserves null for the source body and checks an
incompatible original Java class before calling the implementation.
Array operations retain the codec's reference transport when moving
slots. A single-unit probe matched two Java 17 rows at
`2352b2f50d842215392347d459449c484cc33a1d01f31bb3c9ed1213672d4ddc`.
A two-unit probe matched four rows at
`86e11ce326d10fdfe89f26f892776afc2a3a6b91eb174ceee261ca89d1844354`.
It verifies two occurrences of the same receiver, stable ordering on a
covariant array, rejection before the comparison callback, and
partial reordering before the original exception propagates by identity.
The same build reproduced the five bootstrap array-sort rows.
All Native observers had empty stderr. The CLI and regular library
SHA-256 values were
`d4f06c43d196ca69f8ac3079f9a616eeeb11918b6cc4605304f781499c9f75bb`
and `e8c6a6e5fadfe058dfdc6238db28acc61d2724c918ed4c1869da740d555c113c`.

The reduced stateful anonymous iterator isolating the enclosing
reference also produces two compile errors at the same allocation in
the ordinary and retained-owner methods. Its independent Java oracle
matched five rows at
`568b7bed2a936df0db2142dcfdf2da7c27b8ba00c8e0366670e71f4ca6b41134`.
It verifies initializer timing, live reads of enclosing fields, nullable
results, identity across aliases, independent cursors, and the original
remove exception. The compiler's current stateless lift excludes its
fields, instance context, and generic platform interface.

The equivalent named nonstatic cursor first exposed six Rust failures.
Its enclosing receiver is now available when its field initializers
execute, nullable field copies keep their original carrier, and a
same-cursor assignment releases its read loans before borrowing the
destination mutably. The live cursor publishes the specialized nullable
item ABI and its copied payload requires a method-level Clone bound.
The authenticated normal package passed Cargo check and the Native
observer matched the five Java rows above through the owning cursor
entry point. Its CLI and regular library SHA-256 values were
`998bd7206b98f8b963bcba39d59b5eb500659ad10d0164effe34dde1e7337687`
and `5e38fff4152f5265cdc7b4f7b416d269c6de77b16c931749bab27f7620ef1ad4`.
The reduced anonymous lift now also compiles and matches the five rows
through its direct owning entry point. The generated child retains the
original enclosing instance, allocates a separate cursor for each call,
and keeps its original field and method declarations in the source
census. The checked remove body selects the original stock exception
constructor in the anonymous callable. Its CLI and regular library
SHA-256 values were
`9c0bffc22114098b020a236831ac5e5e57e47da05ab9706373441f0f34cc7d88`
and `4008ff1bb71489a39d539305f0bc867fc526fc0d6b42c613fa3f89bbbaa8e03a`.
The translated caller through Iterable still needs the owning callback
and nullable item contracts. The exact packet also needs the lift to
cover its immediately returned local and its checked sorted-key
initializer.

An authenticated replay of the exact one-file packet with both map-view
repairs reduced the compile failures to four. Repeating it on the checked
sort producer left two errors at the anonymous iterator allocation in the
ordinary and retained-owner methods. Both exact producer roles and the
single original source hash matched before and after the replay.
Reading the counts after sorting also needs a checked Object key query
on this packet's backing map that preserves the snapshot's reference
headers.

A reduced two-file package now translates a private final `Map<K,Integer>`
initialized by the original no-argument `HashMap` constructor. Field reads,
returns and cross-file aliases retain the same map allocation. Only the
methods that run checked key operations or call those methods acquire the
checked key bound. Its two Native rows match both Java 17 runs with empty
stderr at `63b288f96688d73d9d68fad0315bc9e821a69a03771428414c97c6d6e013cd47`.
The additional `getOrDefault` case uses a generic local alias and keeps a
stored null distinct from a missing key. All three rows match at
`38b3cd84c9f9c319a1f710caa7ecdb4539276796b0031ec6837baf3650e1657e`.
The exact pinned field now emits the same checked allocation. The final
owner has no field reassignment in the enrolled original sources. A
two-file Java 17 and Native probe preserves direct same-package map
contents updates and the getter alias. An original peer that reassigns
the field to a `TreeMap` prevents this specialization. That probe still
needs polymorphic Map storage in the regular lowering path.

A reduced generated package now builds a private natural `TreeSet` from a
checked map's key view and returns its iterator. Its six Native rows match
both Java 17 runs with empty stderr at
`74d250dbd8f03c8ec6da3713adc401f8d34d0f5602646520d595a7d4511a9873`.
The iterator keeps its sorted keys after later map updates and enforces
Java removal rules. A separate Native runtime diagnostic matched six Java
rows at `6abb12afab6b0eaa5e624080698d78fdf450f5154503d3febddc0b36a0ed7ed6`.
It verifies pending and exhausted cursors, value replacement, preservation
of a comparator exception, and a collision-chain append that Java can
observe after treeification throws. The checked map's fresh `Object[]`
also preserves Java's bounds failure in that last case. The packaged
String and Integer array-sort probe still matches all five Java rows.

The checked map's immediate entry loop now pulls one live pair at a
time and releases the map loan before the body runs. A separate generated
probe matches four Java 17 rows with empty stderr for a merge, an aliased
self-merge, a null count that throws on unboxing, and an Object query on a
String collision tree. Its digest is
`b65f9a4de1c78e5de35e9df15a5f83d1ec772acffdd642ca5583d5c97371da7a`.
The pinned entry loop emits this form. The string concatenation now
rejoins the original `Map.get(Object)` selection and retains the original
Object key header.

The exact one-file packet generated, passed Cargo check and matched both
independent OpenJDK 17 oracle runs for all eight rows. Its Native output
SHA-256 is `3b330be74153d47dbfd0c47b7619243e802455b254b05ee6104d5dca74274ec8`.
The observer ran with empty stderr, an empty `PATH`, an unusable
`JAVA_HOME` and `RUST_MIN_STACK=8388608`. The immutable normal CLI and
regular library SHA-256 digests were
`999d5ba372035710f3cd728478d41998d5963016e4921528f7b7d136d77b236d`
and `825aace0d8417edc597eac0de11916967afe0a9480fe67fc3eed6d0e9b58806e`.
The same generated crate matched four more Java 17 rows for a live
count update, the cursor state after failed count unboxing, failed
initial count unboxing and null-key handling. That output digest is
`fb62705208b1c77d579380a7356a0b7d534de47100fd4746766735448bf86375`.
The existing stateless anonymous-class observer also matched at
`9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa`.

The Native cursor owns the same enclosing reference and keeps one sorted
key snapshot. Each count read observes the live map at the original
transition. The cursor owner loan ends before invoking the inner cursor
or a key callback. The checked map key capability belongs to the
anonymous constructor, `next()` and the factory that wires the callbacks.

| Original declaration | Current disposition |
| --- | --- |
| `CompressedDataList<T>` and derived no-argument constructor | Emitted source owner and default map allocation |
| `valueCounts` and `getValueCounts()` | Checked Native map with nullable keys and boxed values. The getter returns a live alias |
| `isEmpty()` | Reads the retained backing map |
| `iterator()`, anonymous class, and derived anonymous constructor | Retained source allocation and three checked callable endpoints. The named method preserves its immediately returned Java local |
| Anonymous `keySetIterator`, `currentKey`, `currentValueIndex`, and `currentValueSize` | Ordered source field initialization using the enclosing map and the detached sorted key cursor |
| Anonymous `hasNext()`, `next()`, and `remove()` | Source bodies preserve nullable and repeated exhausted results and the original remove exception |
| `toString()` | Fresh Object array, checked natural sort, source-order formatting, and original Object-key map lookup |
| `add(T)` and `add(T,int)` | Checked map presence test, count lookup and unboxing before replacement, or insertion with the new count |
| `add(CompressedDataList<T>)` | Immediate checked entry traversal with alias-safe count updates |

The exact packet's observer exercises boxed Integer keys. A separate
three-file replay verified a compiled key that declares `Comparable` of
its own class. Its three rows cover original equality in a collision tree,
sorted iteration and propagation of a key's `IllegalStateException`
through string concatenation. Its output SHA-256 is
`828487c45e80451a91b0ce2394b2d8ffb5bd849ab3f7ffd296a05c22a87a42cb`.
A two-file replay covers boxed Byte, Short, Long, Float and Double. Its
five rows include a Long collision tree and the effects of signed zero
and NaN payloads on Java equality and ordering. Its output SHA-256 is
`4a53791bd584b5ec5418cea98fde009ad9092617e4c62ba77ad59234a7f27595`.
Both replays and all eight original rows matched both Java 17 oracles
with empty stderr. The CLI and regular library SHA-256 digests were
`2727800db9fd2efc15a58b4a3702ba5882ab700401648a7a9fa4e9db1d89fa04`
and `d688c2baabc42491fb8fe0c4f15119ef66c094b449cee1e5e5ccd6edcfbc6dbf`.

Other compiled Comparable shapes still need an original class proof for
the checked map's tie-breaking rule. Hash and equality callbacks that
mutate the active map remain a separate runtime case.

### HTSJDK PeekableIterator

The authenticated baseline fails at iterator and Closeable dispatch,
stream construction and the reflective close path. Retain the source
iterator's header across projection into checked traversal. The generic
binder written as Object is separate from the java.lang.Object class.
The nullable prefetched value drives hasNext. The original next method
still advances when that value is null, so a later non-null value can be
exposed by an explicit next call.

A fresh replay on the checked counted-iterator producer reports 37 Rust
errors. The failures include the prepared `Object` binder in class
initialization, the cursor and inherited default-method ABIs, Stream
close dispatch and reflective lookup.

A reduced two-file packet isolates initialization of a class that
implements a generic interface with a parameter named `Object`. The
planner now accepts the sealed preparation's renamed binder and checks
the original interface root separately from its type arguments. The Native
observer matched two OpenJDK 17 rows for the original class name, retained
element identity and a separate `java.lang.Object` call. The output
SHA-256 is `536805c7a87594bb67a9d233976893f2ba88fed8a2a051a331349775373531a7`.
The immutable CLI and regular library SHA-256 digests were
`47b2dce91e74448eddea8acc311ddcd2ea5f5dcc67797d33bd28b6a82f55638b`
and `88ee015bc816c481861e8b85601706ab20631ee647bc5e3a8cb0a55a0792c624`.

A second replay of the reduced packet preserves separate null states for
the retained Iterator reference, an item returned by the Iterator and
exhaustion. The generated Native observer matched seven Java 17 rows at
`f3786a59e20fc23c28c568a008e4b148a818e1aced6d6bb86ff57fbda76c6b5b`.
It covers a null item followed by a live one, repeated reference reads,
exhaustion, unsupported removal, a null constructor argument and the
original identity of a callback exception. On the same producer the
original CompressedDataList packet still matched all eight rows. The CLI
and regular library SHA-256 digests were
`60ffae8dcdfcdaa05a9dae4143414db36fb65c6c40bac13a024a6019ef65d09f`
and `bf364da873b70819fa5c414c18089da48ae6c8a9020f86eb42f61e4e1c814975`.

The following authenticated replay selects the inherited JDK
`Iterator.next()` operation using the original call and the retained
field's Native cursor slot. The exact packet now emits the checked cursor
call in `advance()`. Its Rust compile error count fell from 37 to 33.
The reduced seven-row cursor and exact eight-row CompressedDataList
observers both matched their independent Java 17 runs with empty stderr.
The CLI and regular library SHA-256 digests were
`46156c386baab9a85af85f618aebeb6651e8ee62144bcf2e78a2418be5f7bfb0`
and `97182fec1869ff6fba1699571e8e8a089c931184cbd300649492dd0069c43e3d`.

The checked reference Stream ABI retains an optional owning Runnable and
propagates close-handler exceptions through the selected BaseStream methods.
Two Native probes captured the original object through `this::onClose`
and through a separate receiver parameter. Both matched all five Java 17
rows at `8a0d559fda5d480e97a66eabf87abeb61ef4685466cbc13c2ecd205982ba5b8d`
with empty stderr. Separate assertions covered a null handler's absent
message and a repeated throw of the same exception object followed by a
distinct suppressed exception. The prefetched field's solved storage now
supplies `ObjectType: Clone` on `peek` and `next` only. The exact packet
reports 18 compile errors in inherited traversal and reflective close.
The CLI and regular library SHA-256 digests were
`18b80edf9098d8f68bdd4d9044c8b1e9d8bb0b8f645785f54682878d9b67a84d`
and `f17a4fe07104209d929c2c9645abb08e2989d9671b5922ad6811e187ac56526d`.

The two CloseableIterator defaults now use the same owning cursor view.
The checked list drain closes after successful traversal. The lazy
stream retains a zero-argument callback on the original owner. Both
carry nullable items through traversal. A three-file probe with the
unchanged CloseableIterator source and a compiled cursor matched all
four Java 17 rows at
`94ef712bc0aad42e325676324cb826a24d7c616f448331f99efe69c202c770c2`
with empty stderr. The exact PeekableIterator packet has four remaining
errors in CloserUtil. The same producer preserved all seven focused
prefetch rows and all eight original CompressedDataList rows. The CLI
and regular library SHA-256 digests were
`f580aedf156113e98a9477658a878dff4bcf8a2157025823489281f63c902215`
and `4c711e873cde1205a6630729a21300a7acdda8ae88a9e8dd58e51db5afe4bc40`.

The checked Native reflection path now selects the original zero-length
varargs tail for both `Class.getMethod` and `Method.invoke`. It validates
the compiled owning endpoint before publishing a public zero-argument
`close()` on a final class with ordinary Object ancestry. Package assembly
retains the contributions from separate source files and rejects conflicting
rows for the same binary owner. The single-file probe matched five Java 17
rows, including a null result for a void method and the original cause of
InvocationTargetException. Its stdout SHA-256 was
`615d5a2abd9414d1b0d02c70b350863bb8a42c2fc6a8c621536c32080658281e`.
The separate three-file probe matched two Java 17 rows at
`dbb63798cccb8c5059e5f9317a9accfff3e5847a1aead1d426e1ce3d83a0e97c`.
Both Native runs had empty stderr. The exact PeekableIterator packet
now emits both reflection calls and reports three compile errors in
erased Closeable membership and dispatch. The original CloseableIterator
default-method probe and the exact CompressedDataList packet preserved all
four and eight Java rows respectively, with empty Native stderr. The CLI and regular library
SHA-256 digests were
`d030e144d5b1e4562e0e7ab8acc32b0fe73e2d234fa574cae0768be69a041ade`
and `5f3af009fa7a3f4df6ecfa9024e34dafb6ce0fd97f4050474f4d773f097d9ba1`.

CloserUtil must preserve the IOException-only catch on direct Closeable calls and
the reflection exception handling on fallback. A known compiled class
requires an executable public no-argument method catalogue and dispatch
thunk. A later untranslated class has no such Native executable definition
available to the fallback. Its deployment needs a pretranslated class or
an explicit compatible Native capability registration.

The exact three-file packet compiles and its Native caller matches both
ten-row Java 17 runs with empty stderr. The stdout SHA-256 is
`35c635fa5d96fa0440617fd8ce046d345591b8159387ccbdcd72080f3ddf0aeb`.
The observer at `scripts/corpus-observers/htsjdk_peekable_iterator.rs` links
Native implementations of the Java oracle's two caller-owned classes.
It also checks reentrant close and propagation of the original unchecked
exception. A separate compiled Java cursor retained its identity across two
Iterator views and matched both rows at
`2e6f0b80b5daf169ff28efc2168156ec177894bece86e618b244e9210dffb439`.
The CLI and regular library SHA-256 digests were
`fcca332311fd73f2ae93304105a15a426157e43fa0abe529d19e37ffb8469104`
and `383555fb38464ad11b0632424de758bbd22ead619485c7da2d6c0ff0f50cc6d5`.
The same build preserved four CloseableIterator default-method rows,
eight CompressedDataList rows and two cross-file reflection rows. The
seven-row erased Closeable probe also preserved null and cast failures,
checked exception identity and the IOException-only catch.

| Original owner | Declarations | Native disposition |
| --- | --- | --- |
| `PeekableIterator` | Class, type parameter, `iterator`, `nextObject` | Class metadata and generic storage retain the original cursor reference and the nullable prefetched item. |
| `PeekableIterator` | Constructor, `advance`, `hasNext`, `next`, `peek` | Executable constructor and owning traversal with source-order prefetch and exhaustion. |
| `PeekableIterator` | `close`, `remove` | Executable delegate close and the original UnsupportedOperationException. |
| `CloseableIterator` | Interface, type parameter, abstract `close`, `toList`, `stream` | Interface and type metadata, virtual close entry, executable checked list and Stream defaults. |
| `CloserUtil` | Class, implicit constructor, `close(Object)`, `close(List)` | Class metadata, default construction, executable null gate, ordered dispatch and source exception handlers. |

The two `CloserUtil.close` overloads and `PeekableIterator.close` require
the original runtime class and its executable close capability when the
input carries one. The determinate Native reflection path covers a public
zero-argument void `close()` on admitted final classes in the ordinary
linked class world. Deployments can supply an exact compiled class and its
owning thunk through the Native registration API. Arbitrary future
untranslated classes require executable definitions at link time.

### HTSJDK CoordMath

The authenticated production packet generated, compiled, and ran the
standalone Native caller. All 15 rows matched both Java runs with empty
stderr at the CoordMath digest above. The probe calls every original static
method, including reversed intervals, zero-length results, signed 32-bit
arithmetic boundaries and strand-specific cycle calculations.

| Declaration | Native disposition |
| --- | --- |
| `CoordMath` | Native source owner and Java binary name |
| `getLength(II)I` | Inclusive width with wrapping arithmetic |
| `getStart(II)I` | Inclusive start from width and end |
| `getEnd(II)I` | Inclusive end from start and width |
| `overlaps(IIII)Z` | Signed comparisons and original short-circuit order |
| `encloses(IIII)Z` | Inclusive signed containment |
| `getOverlap(IIII)I` | Original max/min endpoints and inclusive width |
| `getCycle(ZII)I` | Original strand branch and wrapping arithmetic |
| Derived `CoordMath()` | Native payload constructor. Erased reference ingress and compiled subclass construction still need coverage |

### GATK SetSizeUtils

The authenticated production packet generated, compiled, and ran a standalone
Native caller. All 75 rows matched both Java runs with empty stderr at the
SetSizeUtils digest above. The caller exercises each table boundary, nine
inputs at three load factors, exception types and messages, and mutation of
the public array through its shared allocation. The Native executable ran
with an empty PATH, an unusable JAVA_HOME and no JVM libraries in its dynamic
dependencies.

| Declaration | Native disposition |
| --- | --- |
| `SetSizeUtils` | Native source owner and Java binary name |
| `legalSizes` | Shared primitive array initialized once, with mutations visible to both searches |
| `getLegalSizeAbove(JD)I` | Forward scan with load-factor division, long conversion and checked exception |
| `getLegalSizeAbove(J)I` | Delegates with a load factor of 1 |
| `getLegalSizeBelow(JD)I` | Indexed scan with the lower-bound exception and last-element fallback |
| `getLegalSizeBelow(J)I` | Delegates with a load factor of 1 |
| Derived `SetSizeUtils()` | Native payload constructor. Erased reference ingress still needs coverage |

### Picard SeriesStats

The authenticated crate fails at five operations on the same
`BTreeMap<JavaBoxedDouble, AtomicLong>`. The original private map receives
only boxed primitive `double` inputs. Use Java's Double ordering for that
key, including separate signed zeros, canonical NaN equality and NaN after
positive infinity. This leaves bin traversal, update order and percentile
indexing intact.

A diagnostic build of the emitted crate with that ordering matched both
original Java runs for all five reference rows. A fresh translator build
with the boxed ordering repair then generated and compiled the exact
production packet without changes to the emitted Rust. Its standalone
observer again matched both Java runs with empty stderr at
`f35fa9a61703b8e9a29496bebecc0f1cf8b0bc87b2dc7bb157b7bdf59d590514`.
The authenticated `40edd48` producer reproduced the five rows with
empty stderr. Its CLI SHA-256 is
`4d5d4e20d8d7bc0d926b800f778e0ab128a6d0382fbb6bd1a23d51c1f25440fe`
and its regular library SHA-256 is
`b549daf861102579946951ccad70e6a0d627cdfc5ae9beb58f3cf3fb60a45004`.
The observer also verifies ordering of both signed zeros, both infinities
and two NaN payloads. A separate diagnostic with six decimal observations
produced a one-bit
standard-deviation difference at the square in the ordered variance fold.
The pinned Java implementation multiplies the deviation by itself for
exponent 2.0. The emitted Rust uses `powf`. The current oracle covers the
original five cases.

| Declaration | Native disposition |
| --- | --- |
| `SeriesStats` | Native source owner and Java binary name |
| `last`, `sum`, `min`, `max`, `count` | Original initialization, accumulation and signed-width count |
| `bins` | Ordered boxed Double keys and Native atomic counts |
| `add(D)V` | Ordered state updates followed by bin insertion or increment |
| `getLast()D`, `getCount()I`, `getMin()D`, `getMax()D` | Original state reads and empty results |
| `getUniq()I`, `getMean()D` | Distinct bin count and accumulated mean |
| `getMedian()D`, `getPercentile(D)D` | Ordered bin traversal and original percentile fallback |
| `getStd()D` | Ordered variance fold and square root, with the numerical difference above |
| Derived `SeriesStats()` | Native payload constructor exercised by the caller |

### HTSJDK PositionalOutputStream

The authenticated crate rejects the JDK superclass initialization and the
nonvirtual `super.close()` call. Emitted upcasts to `OutputStream` also
panic. The authenticated platform base has no class initializer. Its
constructor calls `Object()`, and its base `flush()` and `close()` are
no-ops.

The exact two-file Native packet now passes Cargo check. The original
JDK 17 constructor and lexical `super.close()` selections are replayed
through their stateless base bodies. The virtual call to the delegate
remains in the emitted method. A separate observer using the built-in
byte-array delegate matched all four Java 17 rows at
`9c54dd846f7a076c1bb33b834d2df6ab237885433733145695ad408d3dc2a243`
with empty stderr. The CLI and regular library digests were
`1ee195a12f6412e60b329dd688ed5586f3f1d58706571434afa2b5863756a68b`
and `35f5a5596b9dc58fb778d8c5e9b2246baad91266ebf0dab04b4a9fee86e77123`.
That stock-delegate check predates the owning source adapter used by the
original oracle's compiled delegate.

Both `OutputStream` and `LocationAware` need Native adapters over one
retained source owner. Advance the position at the Java write point and
release the owner loan before invoking the delegate. The three-argument
write must forward the original owning nullable byte array and the signed
offset and count without validation at the wrapper. The one-argument write
reads the array length before updating position. A delegate must receive
the original signed value for `write(int)`; only the final byte sink
narrows it. Repeated closes reach the delegate. Delegate failures propagate
with their original identity. These requirements affect the source stream
representation, virtual ABI and the subclass's entry points.

The exact two-file packet passed Cargo check and replayed all four
stock-delegate rows on the normal Native CLI
`4dcc7cd1b5a90241eacb1612cfaad0bb93a0fe11e25c30a9f7f0fb0ede61320a`
and regular library
`56ef351238139d056abca71e1d355ad8944dc8daf6fe55e0141c42e892590632`.
The same build also compiled the exact production sources with a
translated delegate fixture. Its Native observer matched both original
eight-row Java 17 runs with empty stderr at
`98e4d595fe84722f0ae3e43b06c9cba8e5604a2dcbaf933b9a132b8634ae5e97`.
The observer checked that the OutputStream and LocationAware projections
identify the same original instance. Both producer roles and exact inputs
matched before and after each run.

The focused `tests/fixtures/native_compiled_output_stream` caller matched
both Java 17 runs at
`80b35e2db45d0e74ad3153c5184770a1c91b58ac13bffdf826566e6b3290e1b3`.
It re-enters the wrapper to read its updated position, sees the original
`257` scalar and byte-array reference, and writes through that reference.
It checks null range forwarding, the original exception identity,
repeated closes and the deferred null-delegate failure.
The same translator build also reproduced the complete CircularByteBuffer,
PeekableIterator and CompressedDataList reference outputs with empty stderr.

A follow-up ran the focused whole-array write through the concrete source
type while keeping the OutputStream alias live. The call retains the
field's array handle until the original overload returns. The alias audit
uses the same authenticated owner and storage plan as the lowering.
The focused packet generated and passed Cargo check with no alias error,
and the Native output matched the same Java digest with empty stderr.

| Original declarations | Native disposition |
| --- | --- |
| `LocationAware`, `getPosition` | Interface metadata and executable source-backed dispatch |
| `PositionalOutputStream`, `out`, `position` | Class metadata and a retained owner with nullable delegate and live position |
| Constructor and `getPosition` | Executable initialization and field access |
| All three `write` overloads | Executable writes with retained Java byte-array and delegate dispatch |
| `close` | Executable lexical superclass call followed by virtual close on the delegate |

A delegate that calls back into Java code needs its compiled Native class
and exact owning call adapters linked with the translation. A class name
or a Java classfile supplied at runtime provides no Native executable body.
Other stock stream wrappers that pass borrowed Rust byte slices still require
an owning byte-array path to call a compiled source override.

### HTSJDK Histogram

The authenticated crate fails in ordered-map construction and access,
mutation of retained bins, generic Object operations, and JDK call
selection. Both Java runs matched all 19 oracle rows. The frozen inline
`BTreeMap` cannot retain a user comparator or produce a live descending
key view. The emitted `values()` snapshots the bins and the emitted copy
constructor cannot retain the original comparator and shared bin owners.

Use shared ordered-map nodes with a retained nullable comparator and
checked comparison. Preserve the originally stored key when a comparator
treats another key as equal. Natural ordering validates the first key
against itself, and a supplied comparator can admit null. The copy needs
its own map structure. Its comparator, keys and bins retain their original
identities. Bin mutation, live key and value iteration, and iterator
removal need to address that retained storage. The existing boxed Double
ordering repair also applies to the separate median-deviation map.

`Bin.getIdValue()` must examine the actual key and preserve the original
unsupported-operation exception for non-numbers. Rejoin raw Histogram
and Bin equality casts to their erased objects and dispatch the original
key, map and bin operations. Static Math imports and `Optional.ifPresent`
are separate lowering failures. The key view's explicit `toArray()` in
`trimByTailLimit` needs a retained Java reference-array snapshot.

The original Histogram field and its three stock TreeMap constructors
now select Native ordered storage. The separate translated String-table
control matches both Java 17 runs across six rows with empty stderr at
`4dcd49957edb370e9f1d225ca69875c5a1dc338faf8ac2bf9a0b368767cbede2`.
It checks comparator identity, same-key replacement, comparison order
in a sorted copy, and natural-order null rejection.

A Native observer against the same ordered-map runtime matched twenty
Java 17 rows with empty stderr at
`803f9290bf1c33d09376703192c1755dd9603a0665096f5b69f4d887989ac5bf`.
The replay covers reentrant comparator writes, checked removal, cursor
order, fail-fast checks, replacements, and endpoint snapshots in the
generated Rust 2021 crate. The original Histogram still needs its live
collection views and remaining Bin and numeric operations.

The static Math import control matches five Java 17 rows with empty
Native stderr at
`296676cff48f8bdfff9d944d2fe2283569226663097b9b8a17c2f83cf566828d`.
The original javac overload controls argument widening and the selected
Native operation. The replay covers argument order, integral overflow,
both signed-zero lanes, and shadowing of the import by a source method.

### Picard CircularByteBuffer

The authenticated production packet generated and compiled. A standalone
Native observer matched the six serial Java rows with empty stderr through
capacity and count reads, wrap-around, draining after close and the
closed-write exception. The serial output digest is
`e48d92302bf3423b687aaa4d592cad1520cbb6736c968e3526562946f188ca5f`.
The original oracle also checks a waiting writer and an interrupted
reader. Its two eight-row runs match at
`166484f7702a2b36b504cc6bc2b97dfc866bf54bea659e7a1c630106e2ccf40a`.

The baseline held an exclusive borrow of the buffer throughout each
method. The repaired translation retains one shared owner for the buffer
state and monitor. A waiting method releases its payload loan and the
monitor's full reentrant depth before sleeping. It reacquires the monitor
before it examines state or delivers `InterruptedException` to the
original `PicardException` handler. Monitor entry and wait notifications
use separate queues. Checked primitive array copying retains the caller's
array identity across the wait and checks null and bounds before copying.
The checked failures preserve the Java exception classes. The copy
runtime supplies no OpenJDK-specific bounds diagnostic text.

Both pinned production files generated and compiled on the normal Native
CLI at `60a254a7fd1621a11ce278c5577f7c1bcba7b4c4295fda49bece085c8e9b65ba`
with regular library
`7add7ca797dc1dc3b3489fae3061cde9c7630a080b73164d4fc217b610ca5b38`.
The Native observer matched both eight-row Java 17 runs with empty stderr.
It also confirmed that a waiting writer sees a mutation to the caller's
array and that null and bounds failures leave the destination unchanged.
The caller uses the Native thread handle to observe wait registration
before it releases the writer or interrupts the reader. Both producer
roles and the pinned inputs matched before and after the runs.
The same build also matched the ten PeekableIterator rows and the eight
CompressedDataList rows with empty stderr.

| Original declarations | Native disposition |
| --- | --- |
| `CircularByteBuffer` and its constructor | Executable shared owner and constructor |
| `bytes`, `capacity`, `nextWritePos`, `bytesAvailableToWrite`, `nextReadPos`, `bytesAvailableToRead`, `closed` | Retained buffer and instance fields |
| `write`, `read`, `close`, `isClosed`, `getCapacity`, `getBytesAvailableToRead` | Executable instance methods on the shared owner |
| `PicardException` and both constructors | Executable Native throwable and constructors, retaining the original cause |

### HTSJDK DateParser

The authenticated packet fails in Calendar construction, field constants,
field access and several Throwable paths. Both Java runs matched 20 rows
with empty stderr at
`c985b1622b64ed734d8780b3bca26e9697be5711a20f2d1f39b93c54e6139e40`.

The parser constructs a GregorianCalendar with an explicit UTC TimeZone.
It needs a typed Native calendar with shared mutable fields, zero-based
month, lenient normalization at the default Julian and Gregorian
cutover, and fresh Date creation from the selected instant. The existing
hybrid calendar conversion can provide the field arithmetic. Normalize
before applying each original hour or minute adjustment. The original
parser treats the unseparated `-0030` offset as a 30-hour adjustment.
A separate arithmetic probe used the existing Native conversion for
nine cases including the cutover, leap-date normalization and signed
offsets. Its fields and instants matched both Java Calendar runs at
`d24e225b1dee80f75d7dd4fefe41650c06300470943dcb6a91b2ba5716451ff4`.
A stateful Native diagnostic also matched five Java rows at
`9d1ae476c612695dca0e4af93c061d090c20540c8a1e748a9aeedc8426e59d22`.
Adding zero retains the pending field assignments. A nonzero addition
normalizes them first. The diagnostic also covers clearing, assigning an
instant before a field change, and retaining the normalized era when
setting a new year. These checks cover the Calendar model used for the
repair. The translated DateParser still needs that model.

The shared locale-default refactor preserves the focused native
`SimpleDateFormat` path. Its three-row Rust probe matched both Java
runs with empty stderr at
`f43ff5704e39dc5db36468e74bb4d7678b57ec1435f18843bc421f5b4e6c936f`.
The broader `NativeFixedDateConverterProbe` still reports the same
four errors on the frozen producers before and after the refactor.
Three reject unproved source Throwable ancestry and one rejects an
allocation conversion that needs an identity-preserving adapter.

StringTokenizer needs checked nullable UTF-16 ingress so null fails at
the original constructor with its original message. Resolve typed
`Calendar.get` calls before rechecking Throwable ancestry, because
unresolved call types can withhold the compiler proof for both exception
constructors. Then verify the nested binary name, original cause identity
and inherited Throwable display.

The original javac protocol supplies seven `Calendar.get(I)I` sites,
two `GregorianCalendar(TimeZone)` constructor sites and 28 static
Calendar field observations, all with descriptor `I`. A separate
tokenizer probe confirmed that a whole-input token retains its String
header and that delimiters may be supplementary code points. It also
covers unpaired UTF-16 surrogates, exhaustion, and the distinct null
input and null delimiter failure sites. A standalone Rust diagnostic
matched both Java runs at
`f7c664808958c5b7e2203595493051c39c993d29e0631c0b566d576d6f9d434d`
with empty stderr.

The checked Native tokenizer lowering passes nullable Strings to all
three modeled constructors and preserves Java exceptions through the
generated calls. A translated fixture compiled and matched six Java
rows with empty stderr at
`a6d58092cf411505dcff39b0b063e8b998cbbe95883afff6da362873a7d1f556`.
The emitted tokenizer runtime and managed String carrier matched 15
rows with empty stderr at
`b3da4c83fd39fa5efc5cfa553b977bc0ca29be03e90a5f23a6fac3d31767ec05`.
The rows include zero remaining tokens on exhausted input with a null
delimiter and the original exceptions from traversal. These checks cover
the tokenizer calls used by DateParser.

An authenticated DateParser emission trial that supplied only the
`Calendar.get(int)` signature retained all four unresolved `get` calls.
The integer argument was still unresolved at each site. The javac
observations identify eight distinct `Calendar` constants whose field
types must reach overload resolution. The generated `get` facade in
this trial was a stub, so executable Calendar state and field access
remain required.

A separate Java fixture verifies Calendar and Date ownership at the
API boundary. A Calendar alias sees later writes, `setTime` snapshots
the input Date, and each `getTime` creates a distinct Date. A null
`setTime` input throws `NullPointerException` with the message
`date must not be null` and leaves the calendar unchanged. Both Java
runs produced the same three rows with empty stderr at
`67b5a8c7d702dd6d89792e7fdadd80082b464aef76060e26eaae2ff042c36c63`.
A standalone Rust prototype using the retained Date core matched
those rows. The translated corpus still needs Calendar construction,
upcast and method lowering. A separate ten-row DateParser arithmetic
probe exposed one extreme pair of year and month values that differs
without Java's signed `int` wrapping on the normalized calendar year.
Applying that wrapping before hybrid arithmetic matched all ten Java rows.

A focused compiler probe selected the `int` overload for a literal
field number, `Calendar.DAY_OF_MONTH` and
`java.util.Calendar.DAY_OF_MONTH`. In a separate lexical scope, an
original nested `Calendar` with a String field still selected the
String overload. This verifies overload resolution. Native execution
uses a retained UTC Calendar for the selected `GregorianCalendar`
constructor and Calendar view. Its lowering requires the original JDK
constructor and method selections. An authenticated translated fixture
compiled and matched all three Calendar and Date ownership rows above
with empty stderr and no JVM linkage. It also checked Calendar alias
identity, zeroed fields after `clear`, and mutation through an alias.

An authenticated emission of both pinned source files with the constant
resolution repair removed the four unresolved `get` diagnostics and
proved the source Throwable constructor chain. A subsequent build with
the retained Calendar provider compiled both files. The standalone
Native caller matched the original 20-row digest above with empty
stderr, an empty executable search path, and no JVM linkage.

A separate authenticated fixture reproduced a move at the generated
try closure boundary. The repaired lowering checks the original lexical
binding and retains the native header when a return crosses that
boundary. The fixture matched early return, fallthrough and the original
number-format exception with empty stderr at
`944cca2a1ee2ea4e3033ff3731456412c19da5a1e37bf842a8f771fe650eec35`.
The same frozen producer preserved all 15 virtual file pointer rows
at `d7e4d6f0976a577ed53ce03b4ed8b41a370bbd8a790744c0b85df2a0575a11a6`
with empty stderr.

The original declaration census records 16 explicit declarations and
one derived default constructor. Their dispositions on the compiled
packet are as follows.

| Source declarations | Native disposition |
| --- | --- |
| `DateParser` and its derived no-argument constructor | Source class metadata and an executable `DateParser::new`. |
| `DateParser.check`, `getCalendar`, `parse`, `twoDigit`, and `getIsoDate` | Executable bodies with the original control flow. The oracle reaches them through `parse` and `getIsoDate`. |
| `SAMException` and `DateParser$InvalidDateException` | Source class metadata and Throwable envelopes retain the original binary names and superclass information. |
| Four constructors on each exception class | Executable no-arg, message, cause-only, and message-plus-cause paths. The original parity run exercises message, explicit cause, and inherited class and cause reads. |

The pipeline still reports `unsupported_inheritance` for the nested
class. The authenticated Throwable paths above cover its constructors,
class identity and inherited Throwable behavior. The `getIsoDate` entry
uses the retained Native `Date` provider. An arbitrary untranslated
Java `Date` subclass can override the virtual `getTime` call and needs
executable code that is unavailable to this Native packet. The caller
can obtain milliseconds from a Native implementation of that method
and pass a retained Date constructed from the result.

A follow-up checked nullable inputs to the public exception
constructors. Both Java references for a two-level Throwable fixture
matched all ten Native rows with empty stderr at
`69544c25de4c3279dd8fef377ee7683f506cff5450a40bb0355fdd72f159c8e4`.
The rows distinguish an open cause from an initialized null cause and
verify the original cause identity. A two-package emission with the
pinned `SAMException` also verified nullable message and cause slots
through the subclass constructor chain. The full two-file parity replay
with this constructor ABI matched both 20-row Java outputs with empty
stderr at `c985b1622b64ed734d8780b3bca26e9697be5711a20f2d1f39b93c54e6139e40`.
Nine additional rows for both pinned exception classes and `getIsoDate(null)`
matched at `d0f1315b7db3b687dcfca56a548ff573ea5495d80a49ba538a51a3b64709874d`.
The probe ran with an empty PATH, an unusable JAVA_HOME and no JVM libraries
in its dynamic dependencies.

The original source Throwable preservation fixture also exercises a
constructor in a static initializer block. The emitting frame now
reconciles the exact original block within the synthetic class
initializer. An authenticated emission with an interleaved instance
initializer and two adjacent static blocks verified that both the
original class literals and the selected Throwable constructors remain
in their respective blocks. The standalone Native observer matched all six
rows from both original Java runs with empty stderr at
`49803158c64faa779bb7c1264efea9bd39be6889eb8b675358b2185f1a5557f4`.
The original source Throwable preservation fixture also returned zero
with the frozen emission and an independent Native caller, matching
both separately compiled Java runs with empty stderr.

### HTSJDK AbstractIterator

The frozen build reports an unresolved `java.util.Iterator`
initialization dependency. The generated owner already has methods for
the base algorithm. The new platform initialization contract has a
focused passing test.

The Java probe's child declares only `advance()`. The Native Iterator
adapter selects the inherited `hasNext()`, `next()` and `remove()`
virtual slots and invokes them on the same retained receiver.
The base `next()` also calls virtual `hasNext()` and retains the current
element before advancing. The base commits its state writes after a
successful `advance()`. Mutations inside the override still take effect
if it throws. After the null sentinel, base traversal makes no further
advance calls.
The original calls and exception paths are covered by the matching Java
oracle runs at
`797a7a8ca15c10aa8566eb2b6cedbdf389da0553e481046cf157e3b3d57e49d7`.

The alias audit shares the Native emitter's retained-owner and
inherited-method eligibility checks. The generated crate passed Cargo
check without `observable_alias`. Its standalone Native execution
reproduced all eight Java rows at the digest above with empty stderr.
The pipeline still reports `unsupported_inheritance` on the child.
The separate production-only crate passed Cargo check and retains a
panic stub for the abstract `advance()` slot. Packet acceptance still
requires an inheritance proof covering generic base state and virtual
dispatch, and an explicit disposition for the raw abstract entry.

The existing construction-only path can retain base fields and
constructor templates while materializing inherited methods on compiled
children. Generic admission needs a verified binding at each child edge
and proof that the specialized owner retains the nullable element and
the original initialization order. A raw `extends Base` can erase the
type argument to `Object` and must have separate evidence. A reachable
base-typed receiver needs a dispatch carrier. The production-only
packet lacks a concrete subclass and needs a template disposition
that describes the executable code required from future subclasses.

The authenticated template build admits the original generic root after
checking the enrolled declarations and each direct child's original parent
binding. The exact production-only packet passed Cargo check and retains
`Option<E>` and the iteration flag. The standalone struct exposes no
invocable abstract methods. With the original oracle's concrete child, the
same build compiled the inherited bodies and matched both eight-row Java
17 runs with empty stderr. The CLI digest is
`959ca356f11094e5c1694cb8a5790862e924ecb9db9c5fcb24e5fd8379f6d63f`
and the regular library digest is
`972f2f5509b8485880ea9c0140101f251a80ae96935e38dca4948083dbfe8be3`.
The child still emits `unsupported_inheritance`. The runtime replay checks
its actual inherited state and virtual calls. The compiler still needs an
emission receipt for the concrete hierarchy edge.

The focused `tests/fixtures/native_abstract_iterator_has_next` child also
matched both Java 17 runs with empty stderr at
`1af1038bfc065ab2ddb6865990b5358e470b757df01897f29eedd1110c92bcbc`.
Its first `next()` through an Iterator alias invokes the original `hasNext`
override and throws before calling `advance`. After the child allows
iteration, the retry returns the original element by identity.

A subsequent frozen build retains the construction template when the
concrete child is compiled in the same package. It uses the parent
argument count captured before the resolver qualifies the written type
name. The original owner check remains strict. In both co-translations,
the base retains `Option<E>` and the iteration flag and omits the
invocable abstract slot. Both Native transcripts were unchanged with
empty stderr. The concrete-child edge still requires an emission receipt.

The concrete child now has an emission receipt joining the original
`extends AbstractIterator<String>` selection to its specialized fields,
initialization and executable virtual methods. The override probe also
verifies the separate lexical `super.hasNext()` entry. Both child packages
compiled and matched their original Native transcripts with empty stderr.
The inheritance diagnostic cleared for both. The raw-superclass probe
still reports unsupported inheritance because it requires a separate
erased construction and dispatch contract.

| Original declarations | Native disposition |
| --- | --- |
| `AbstractIterator<E>`, `next`, `iterating` | Generic construction template and retained state slots |
| Derived no-argument constructor | Null cursor and false iteration flag at concrete construction |
| `hasNext`, `next`, `remove`, `peek`, `isIterating` | Executable original bodies materialized on the compiled child |
| Abstract `advance` | Override metadata. Requires a compiled child with a bound element type and a Native implementation |

### HTSJDK ListMap

The frozen crate omits the HashMap state, rejects the superclass
initialization dependency and emits unresolved `get` and `put` calls.
Both Java reference runs agree across five rows at
`5bacdeb78fcd6210fcd9bb1fa39ff8f19328d05ffc33a7db6c34ac713a426a60`.

The same frozen candidate used for LRUCache removes the HashMap
initialization diagnostic. Cargo check still reports unresolved
`get` and `put` and a missing `V: Clone` bound. Both producer
hashes and the pinned inputs matched before and after the runs.

Establish the instantiated external superclass `HashMap<K, List<V>>`
and retain one shared map through the source owner and its HashMap and
Map projections. `add` looks up the key, retains the stored list, and
releases the map loan before appending. When the result is null it
creates and stores a new list before appending. The shared map engine
needs the same checked hashing and equality used by CompressedDataList.
Its lookup must distinguish an absent entry from a stored null for
Map consumers. The list reference, element and key are each nullable.
Retaining a list handle requires no `V: Clone` bound. The checked
lookup must release the map loan before invoking key callbacks. Map
views need to preserve the containing source object's identity as well
as share its map storage.
The Java probe also verifies that removing and replacing an entry
leaves the previously retained list available with its original contents.

A separate Java 17 subclass oracle verifies identity across `Map` and
`HashMap` views, virtual `put` dispatch through the erased bridge, and
`getOrDefault` bypassing an overriding `get`. It also verifies that appending
to a stored immutable list throws through `List.add`. Both runs agree at
`d62dd08c3566094eea15fe42580d869c0f5e3d0ce2f85977697d9c3d7101c389`.

The checked HashMap removal prerequisite now passes a seven-row Java 17
oracle and a Native run at
`53cd3aecc99096a751cc9b74dd8c5c566ae505899da5efc8ef3bf454388b5ea7`.
The fixture covers a throwing hash callback on an empty map, callback
order on a collision, the removed value's reference identity, null
values, absent keys, and an existing cursor's fail-fast behavior.
Native stderr was empty. On the same frozen producer, the exact
CompressedDataList and Graph packets also matched their Java oracles.

The exact ListMap now compiles with one checked HashMap allocation.
The Native observer uses the generated checked-map projection and matches
all five Java 17 rows with empty stderr at
`5bacdeb78fcd6210fcd9bb1fa39ff8f19328d05ffc33a7db6c34ac713a426a60`.
It mutates the projected map, then calls the original translated `add`
through the source owner. Existing lists retain their identity and receive
the appended values. A null mapping receives a new list, and a removed
list remains available through its previous reference.

| Original declaration | Native disposition in the pinned packet |
| --- | --- |
| `ListMap<K,V>` and its `HashMap<K,List<V>>` binding | Instantiated source type with checked parent storage and a checked Native projection |
| Implicit no-argument constructor | Executable constructor with one stock HashMap allocation |
| `add(K,V)` | Checked lookup and insertion, retained ArrayList allocation, and checked List append with separate nullable key, list and element slots |

The co-translated `PinnedListMapAliasControl` fixture also passes all five
Java 17 rows with empty Native stderr at
`cfd07d1df9f276122681d5ecd2aa2aa8be29367cf02739fdd2d34a0567efc15e`.
The ordinary `HashMap` and `Map` upcasts share the original ListMap allocation.
The fixture covers a missing key, a null mapping, mutation through both
aliases, and retention of a removed list. The overriding subclass and
immutable-list callback remain separate verification cases. The ArrayList
path uses an element reference-copy bound so later List reads and iterators
can retain the original elements.

### Checked TreeMap values retained by source classes

The focused `GenericCheckedFieldProbe` fixture exercises a generic tree
key and an allocated, mutable source value. The translated operation
retains the selected value once, releases the receiver loan before the
right-hand side, and writes through the original reference. Java 17 and
Native Rust agree on all three rows at
`9e579b58411980ff18ff7928d5e4bd851cda6c53bcce8cb4f50f208f245f81df`.
The rows cover receiver identity after a reentrant update, a throwing
callback with no final write, and a null receiver that prevents the
callback. Native stderr is empty.

### Checked Optional callbacks

The `OptionalIfPresentChecked` fixture uses an authenticated Java 17
`Optional.ifPresent` selection. The translated operation evaluates the
argument before checking the receiver, invokes the retained consumer only
when there is a value, and passes through the original callback exception.
A nullable Optional reference and an empty Optional retain distinct states.
Java 17 and Native Rust agree on five rows with empty Native stderr at
`a6b1b5cdf09b462c15116961b032958b9b6a3950bd983a7ce2d1149c3bc33dc7`.

### Backed TreeMap collections and iterators

The `CheckedTableViews` fixture exercises live key and value collections,
identity across repeated view calls, an enhanced for loop, iterator removal,
and fail-fast detection after a structural change. Java 17 and Native Rust
agree on five rows with empty Native stderr at
`bee572f073911ec70c346799a9cdf877eda53ad7732485a15cd7af24e84252a3`.
The checked view keeps access to the original table while each iterator
retains its own cursor and structural revision.

## Final Native replay

All 21 packets compiled separately from their pinned Java sources on commit
`fa3d4255e81a7b3db3b005f6ed8c0c2a9a248e2f`. The observer executions
matched 131,973 rows from two independent Java 17 runs, with empty
stderr in both Java runs and every Native run. The same Native CLI and
regular library passed all nine earlier Commons closure builds and 11
probes, totaling 25,588 rows with the same output digests as the previous sweep.
The Commons probes used their established Java 19 oracle recipes.

The declaration audit mapped 273 explicit and 13 derived declarations.
It located 192 compiled bodies and 6 bodies materialized
on a compiled subclass, 32 types, 51 storage items, and 5 metadata entries.
Native production execution required no JVM, JNI, Java subprocesses or
untranslated Java.
The additional compiled Histogram equality caller matched five Java 17
rows for distinct bins, cross-generic equality, self, null, and other
classes.

The VirtualFilePointers observer was rerun on its original generated
crate after declaring its direct dependency on the packaged text-case
runtime. The remaining Commons checks resumed on the same Native build
after a scratch launcher interruption.

- CLI SHA-256 `f1924d83c8bb3fdc4890bd048b9c94377b8816469af1b78d2f1d7a090f9edc65`
- Regular library SHA-256 `686130a2fa59d36fdd520493b2ffe365a1ee9b282d40a0bc7e8462d9a8e9dc30`
- Declaration audit TSV SHA-256 `2637623d89b5e6039ca56be74a59ec458055b268d0c9c190dba60877a4d04482`

| Packet | Java files | Audited declarations | Matched rows | Native stdout SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `gatk-unsigned-types` | 1 | 6 | 65,804 | `e027f5a024cb3a99a535d1b0f9952da4f291d17fc756918c04b47bcee2a6ccdf` |
| `gatk-key-value` | 1 | 10 | 13 | `721ca42c6cfc5ca55b0138626dce023f457e746752a09ef8e4e106bd0f7d3c9e` |
| `htsjdk-virtual-file-pointers` | 1 | 16 | 15 | `d7e4d6f0976a577ed53ce03b4ed8b41a370bbd8a790744c0b85df2a0575a11a6` |
| `gatk-lru-cache` | 1 | 5 | 16 | `16851f4eabac6e02b3a5a495b9ba098aecca7caff3a3f7f387d2b7d79dedd8cf` |
| `htsjdk-murmur3` | 1 | 10 | 92 | `fe15247e0d3f9052986531dd9a75fada23ae00e29860daf4c81d1b97725e856d` |
| `picard-unsigned-types` | 1 | 7 | 65,810 | `bcf9cc4c72ca036737d1a379262fb36eeda3d779795c160e6581420bccd0c8df` |
| `htsjdk-comparable-tuple` | 2 | 10 | 12 | `0aa759ffe89ea63d688c876034e9ca322fd86fe28f4deead69ca28864982f71e` |
| `gatk-close-at-end-iterator` | 1 | 8 | 11 | `9dcc57f278cf4b8d293d0ec24751babc2bd0b1181ec7193ee243e464f5b1e044` |
| `htsjdk-lazy-value` | 1 | 10 | 12 | `2f9327aba4de3ff8944c5f3d717a5f461667bc4844318ee53e3a0d6d657f78e2` |
| `picard-graph-components` | 1 | 13 | 7 | `a91500d7886cd826e4c12766741985685ad0c9d61564c118e24bf5220c6e2d48` |
| `gatk-compressed-data-list` | 1 | 19 | 8 | `3b330be74153d47dbfd0c47b7619243e802455b254b05ee6104d5dca74274ec8` |
| `htsjdk-peekable-iterator` | 3 | 18 | 10 | `35c635fa5d96fa0440617fd8ce046d345591b8159387ccbdcd72080f3ddf0aeb` |
| `htsjdk-coordinate-math` | 1 | 9 | 15 | `bd5bb51057403dccce840fe068e3f828f9ff85a198b1c9c6b739fe87d5264fe9` |
| `picard-series-statistics` | 1 | 18 | 5 | `f35fa9a61703b8e9a29496bebecc0f1cf8b0bc87b2dc7bb157b7bdf59d590514` |
| `gatk-collection-sizing` | 1 | 7 | 75 | `0bb480f42c78496fe0999f57d4aa1268035f09b97a420bb008ee5e6603d4dfd1` |
| `htsjdk-positional-output` | 2 | 11 | 8 | `98e4d595fe84722f0ae3e43b06c9cba8e5604a2dcbaf933b9a132b8634ae5e97` |
| `htsjdk-histogram` | 1 | 61 | 19 | `8fc136659c0d0bcde510da333a5227839541a400855de099d5a3d7acafbce0d1` |
| `picard-circular-byte-buffer` | 2 | 18 | 8 | `166484f7702a2b36b504cc6bc2b97dfc866bf54bea659e7a1c630106e2ccf40a` |
| `htsjdk-date-parser` | 2 | 17 | 20 | `c985b1622b64ed734d8780b3bca26e9697be5711a20f2d1f39b93c54e6139e40` |
| `htsjdk-abstract-iterator` | 1 | 10 | 8 | `797a7a8ca15c10aa8566eb2b6cedbdf389da0553e481046cf157e3b3d57e49d7` |
| `htsjdk-list-map` | 1 | 3 | 5 | `5bacdeb78fcd6210fcd9bb1fa39ff8f19328d05ffc33a7db6c34ac713a426a60` |

| Commons probe | Matched rows |
| --- | ---: |
| `codec-crc` | 326 |
| `io-charset` | 9 |
| `lang-mutable-object` | 10 |
| `lang-fluent-bit-set` | 19 |
| `text-double-format` | 16 |
| `text-diff` | 337 |
| `text-levenshtein` | 2,293 |
| `codec-hex` | 15,935 |
| `codec-hex-throwing-charset` | 7 |
| `codec-hex-successful-charset` | 3 |
| `codec-binary` | 6,633 |
