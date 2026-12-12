# Forty Native corpus packets

The ordered queue starts at `jts-number-util` and ends at
`htsjdk-custom-gzip-output` in the corpus registry. Each of the 40 recipes
pins its upstream Git commit, names each production source explicitly, and
records the source SHA-256 and UTF-8 encoding. The queue contains 14 JTS,
13 HTSJDK, 5 exp4j, 5 Jahmm, 2 GATK, and 1 Picard packet. Its 25 one-file,
12 two-file, and 3 three-file packets passed standalone Java 17 compilation
with empty class and source paths.

The declaration census found 677 explicit Java declarations and
57 javac-derived members. All 40 packets compiled to Native Rust
and matched the Java 17 observations documented below.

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

## exp4j ArrayStack

The same authenticated Native build emitted and compiled the one-file
stack packet. The declaration census contains ten explicit rows.

| Original declaration | Native disposition |
| --- | --- |
| `ArrayStack` | Compiled source owner with a shared receiver path |
| `data`, `idx` | Retained primitive double array and signed stack index |
| `ArrayStack()`, `ArrayStack(int)` | Executable default-capacity delegation, capacity validation, and backing array initialization |
| `push(double)` | Checked growth and array copy, then incremented index store |
| `peek()` | Checked empty-stack error and nonmutating indexed read |
| `pop()` | Checked empty-stack error and read with the original post-decrement |
| `isEmpty()`, `size()` | Executable observations of the logical stack index |

Both independent Java 17 runs and the Native observer matched all 18
rows with empty stderr at
`494639f49c2cccd09a2ad683a106c65fb558ff65ad55b4fc9366d2ab615913ee`.
The observer uses the generated shared receiver API and covers growth,
reuse, LIFO order, signed zero, NaN, infinity, and the original exceptions.
The observer decodes the retained UTF-16 capacity error message. The
retry used the same generated crate and frozen producer.

## JTS IntArrayList

The same authenticated Native build emitted and compiled the one-file
packet. The declaration census contains 12 explicit rows.

| Original declaration | Native disposition |
| --- | --- |
| `IntArrayList` | Compiled source owner with a shared receiver path |
| `data`, `size` | Retained primitive int array and independent logical size |
| `IntArrayList()`, `IntArrayList(int)` | Executable default-capacity delegation and signed capacity validation |
| `get(int)`, `size()` | Executable physical array bounds and logical size observations |
| `ensureCapacity(int)` | Checked capacity growth and array copy |
| `add(int)`, `addAll(int[])` | Checked writes and ordered size update, including empty and null input handling |
| `toArray()` | Executable detached copy of the logical prefix |
| `toString()` | Executable original delimiter, order, and signed integer formatting |

Both independent Java 17 runs and the Native observer matched all 11
rows with empty stderr at
`4f309b2b291a77ec6ec6516a59f80b14cb1e4334ea4cd57749f4a1f2224b8090`.
The oracle covers reserved slots, default and zero capacity, growth,
bounds failures, and modifying the detached array without changing the
list.

## HTSJDK CodeUtil

The same authenticated Native build emitted and compiled the one-file
packet. It also compiled a separate Java caller that passes a null
`Consumer`. The two production method bodies matched byte for byte
between the standalone crate and the caller build.

| Original declaration | Native disposition |
| --- | --- |
| `CodeUtil` | Compiled source owner with its original binary name |
| `getOrElse(T, T)` | Executable choice between retained nullable generic references |
| `applyIfNotNull(T, Consumer<T>)` | Executable null test, fallible Consumer invocation and exception propagation |
| Javac-derived `CodeUtil()` | Executable default constructor |

Both independent Java 17 runs and the Native observer matched all six
rows with empty stderr at
`704087c72468b0990b1dc8a3156eb72dcb2911b32d8c3cbd1ccaf8bd60f7dc79`.
The oracle covers reference identity, mutation through a Consumer,
skipped consumers for null input, a null Consumer on non-null input,
and propagation of a callback exception.

## exp4j ValidationResult

The same authenticated Native build emitted and compiled the one-file
packet. The declaration census contains seven explicit rows.

| Original declaration | Native disposition |
| --- | --- |
| `ValidationResult` | Compiled source owner with shared reference identity |
| `valid`, `errors` | Boolean state and retained nullable list reference |
| `ValidationResult(boolean, List<String>)` | Executable constructor retains the caller's list |
| `isValid()`, `getErrors()` | Executable reads of the stored flag and original nullable list |
| `SUCCESS` | Initialized static slot retains one shared source allocation |

Both independent Java 17 runs and the Native observer matched all five
rows with empty stderr at
`5c5cd278cf40cfcffd03facbf44438d13001221e171a8f72f9af71bddf1c2510`.
The oracle covers both directions of list mutation, null errors, and
the identity of the static success object.

## JTS Bintree Interval

The same authenticated Native build emitted and compiled the one-file
packet. The declaration census contains 17 explicit rows.

| Original declaration | Native disposition |
| --- | --- |
| `Interval` | Compiled source owner with a shared mutable receiver |
| `min`, `max` | Original double endpoint fields |
| `Interval()`, `Interval(double, double)`, `Interval(Interval)` | Executable default, normalized bounds, and independent snapshot constructions |
| `init(double, double)` | Executable normalization into the retained interval |
| `getMin()`, `getMax()`, `getWidth()` | Executable endpoint and width observations |
| `expandToInclude(Interval)` | Executable comparisons and conditional endpoint writes |
| `overlaps(Interval)`, `overlaps(double, double)` | Executable inclusive overlap through both entry points |
| `contains(Interval)`, `contains(double, double)`, `contains(double)` | Executable containment over the original three overloads |
| `toString()` | Executable endpoint formatting with Java double display |

Both independent Java 17 runs and the Native observer matched all nine
rows with empty stderr at
`f82dcb96392ee8e422d59bd4126fe35602eda309cbf22a848da8ecc42fe5896b`.
The oracle covers reversed and touching bounds, snapshot independence,
signed zero, and using the receiver itself as the expansion argument.

## HTSJDK Tribble MathUtils

The same authenticated Native build emitted and compiled the one-file
packet. The declaration census contains 13 explicit and two
javac-derived rows.

| Original declaration | Native disposition |
| --- | --- |
| `MathUtils`, `RunningStat` | Compiled source owners retain the original outer and nested class names |
| `oldMean`, `newMean`, `oldStdDev`, `newStdDev`, `recordCount` | Four double accumulators and the signed long sample count |
| `push(double)`, `clear()` | Executable first-sample and incremental updates, and count reset |
| `numDataValues()`, `mean()`, `variance()`, `standardDeviation()` | Executable sample count, mean, sample variance and square root |
| Javac-derived `MathUtils()`, `RunningStat()` | Executable default initializers |

Both independent Java 17 runs and the Native observer matched all nine
rows with empty stderr at
`99b53dddd398de56614242858c47a85ac476aa7ea5bb43f27d8dc43b527b63bc`.
The oracle compares the double results by raw bits and covers empty,
first sample, subsequent samples, reset, reuse, and independent
accumulators.

## exp4j value tokens

The three registered files contain 20 explicit declarations. The
original baseline failed to compile because the translator selected the
one-argument string conversion for `String.valueOf(char[], int, int)`.
The frozen Native CLI and regular library have SHA-256 digests
`2f71093c1d0e149c2fbf6aa15997f21f7f217e0b0fca53b925aadac6965dd066`
and `45bf6220343f5239418d5319bf31abfe3010e9c0194fdc43ca9ff4b42362caf7`.
The repaired generation reuses the native UTF-16 range and checked
floating-point parsing implementations. Its constructor plan retains the
nullable input to `VariableToken` through the original field assignment.

| Original declaration | Native disposition |
| --- | --- |
| `Token` | Source base owner and closed carrier for the two original children |
| `TOKEN_NUMBER`, `TOKEN_OPERATOR`, `TOKEN_FUNCTION`, `TOKEN_PARENTHESES_OPEN`, `TOKEN_PARENTHESES_CLOSE`, `TOKEN_VARIABLE`, `TOKEN_SEPARATOR` | Seven short constants with their original values |
| `Token.type` | Original signed tag stored on the base and replayed into the children |
| `Token(int)`, `getType()` | Constructor initializes the original tag, and the base receiver reads it through the compiled carrier |
| `NumberToken`, `value` | Original source owner and double payload |
| `NumberToken(double)`, `NumberToken(char[], int, int)` | Double constructor retains raw value, and array constructor evaluates and checks the UTF-16 slice and parse before delegation |
| `NumberToken.getValue()` | Reads the retained double payload |
| `VariableToken`, `name` | Original source owner and nullable String reference |
| `VariableToken(String)`, `getName()` | Retains and returns the original String identity or null |

The standalone and caller crates have identical signatures and bodies
for the original constructor and getter implementations. Both Java 17
runs and the compiled Native caller matched all nine rows with empty
stderr at `42fe9cf80e5aba6b22e67c43e5a0318c51f18ef824830fb997769fd472b828c1`.
The oracle covers the two original receiver upcasts, signed zero,
subnormal parsing, nullable name identity, left-to-right slice argument
effects, and the three original exception classes. The argument-effects
case invokes the same selected String conversion from a Java caller
with a mutable array.

The constructor staging, checked constructor frame, physical argument,
and scoped reflection hosts passed on the same Native build. Both
float-parsing regression tests passed. Replays matched the previous
18 ArrayStack rows and 11 IntArrayList rows with empty stderr.

## JTS Dimension, Location, and Position

The three registered files contain 26 explicit declarations and three
javac-derived constructors. The original Native emitter made the
`Character.toUpperCase(char)` call a Rust ASCII method on `JavaCodeUnit`,
which Cargo rejected. The repair preserves the selected `char` or `int`
ABI and implements Java 17 simple uppercase and lowercase with a pinned
Native table. Provider selection also retains the already qualified
platform owner when an unrelated nested source uses the name `Character`.

| Original declaration | Native disposition |
| --- | --- |
| `Dimension`, `Location`, `Position` | Compiled source owners retain their original binary names |
| `Dimension.P`, `L`, `A`, `FALSE`, `TRUE`, `DONTCARE` | Six signed integral dimension constants |
| `Dimension.SYM_FALSE`, `SYM_TRUE`, `SYM_DONTCARE`, `SYM_P`, `SYM_L`, `SYM_A` | Six original UTF-16 code-unit constants |
| `Dimension.toDimensionSymbol(int)` | Checked integer-to-symbol switch retains the original error class and message |
| `Dimension.toDimensionValue(char)` | Simple uppercase of the original unit, switch to a dimension, and exact original text for rejected symbols |
| `Location.INTERIOR`, `BOUNDARY`, `EXTERIOR`, `NONE` | Four signed integral location constants |
| `Location.toLocationSymbol(int)` | Checked switch returning the original code unit or exception |
| `Position.ON`, `LEFT`, `RIGHT` | Three signed integral position constants |
| `Position.opposite(int)` | Exchanges left and right and returns the input for every other position |
| Javac-derived `Dimension()`, `Location()`, `Position()` | Executable default initializers |

Both Java 17 runs and the Native observer matched all 27 rows with empty
stderr at `f0a0df9b16bcedd688aabacde96070f40fd681bc965bda3d12176b8c2572ee8a`.
The oracle covers all accepted symbols, case variants, unknown positions,
and the original messages for invalid values and Unicode input. A
separate Native case-table diagnostic matched two independently compiled
Java 17 runs over all UTF-16 code units, all Unicode code points and
four invalid `int` values. Its binary transcript SHA-256 is
`82c56239f73769900bd6852bf6dc4b1d6ac6bcd8f19ca0b93b1a39e2438c064c`.

The frozen CLI and regular library SHA-256 digests are
`ed85c9cc81b459755b1a6fc5f3eaa188e9c01744ac0c94ac896507644754c14d`
and `38f4439f36bd6a4520c1799e209f6c97c98987dc30e44c76506a232be895390f`.
The focused translated caller covers qualified ownership, the boxed null
exception, widening from byte and short, and supplementary `int` values
through local bindings and nested calls. The existing Native identifier
fixture also verifies its complete Java 19 `char` domain and boxed null
behavior on this translator build.

## HTSJDK IterableAdapter

The registered one-file packet contains five explicit declarations. Its
standalone Native translation already retained a nullable cursor reference.
An authored Java caller exposed a separate failure through `Iterable<String>`.
The generated view tried to add item nullability to the adapter's own generic
argument even though the cursor storage already represented it. A direct
interface invocation also used an inline required-result callback signature.

The Native view now uses the iterator method's item contract and preserves
the adapter's original generic argument. `Iterable.iterator()` returns the
cursor, null, or the original Java exception. An enhanced `for` loop checks
for a null cursor before asking for its first item. The loop can observe a
null item when the cursor is present. Both concrete and interface calls
operate on the original adapter allocation and share its one-use gate.

| Original declaration | Native disposition |
| --- | --- |
| `IterableAdapter<T>` | Compiled source owner with its original binary name and a Native Iterable view sharing allocation identity |
| `isIteratorCalled` | Private Boolean initialized to false and set once before the cursor result returns |
| `theIterator` | Retained optional cursor reference with independently nullable items |
| `IterableAdapter(Iterator<T>)` | Constructor retains the supplied cursor or null without advancing it |
| `iterator()` | Executable one-use gate followed by return of the original cursor reference, or the original repeated-call exception and message |

The standalone observer covers six rows at
`1c0a5f56cab3db75b401a0b398ecc547a0789fc966fe29ece712b19407c07911`.
The interface observer covers 14 rows at
`c696be785709ce57b636c022600bdd2200ed0da812a434f79b2b6bd629b7758b`.
It checks identity across views, both orders of mixed concrete and interface
calls, a missing cursor, a present cursor carrying a null item, and the
checked enhanced-for behavior. Both paths use independent Java 17 first and
replay runs and run the compiled Native crate with empty stderr.

The frozen normal CLI and regular library SHA-256 digests are
`184ea2fcb47776cf02d5453e6ded1207c5fc2cf08bfbe4106981aec54fe87c9a`
and `ec86406ecd2a3b07c05548f64498b002b4bf677a89a8ea65e69af1beb12b3495`.

The same build preserved all eight prior GATK `CompressedDataList` rows at
`3b330be74153d47dbfd0c47b7619243e802455b254b05ee6104d5dca74274ec8`
and passed the array-backed Iterable fixture. The older checked and
retained Iterable fixtures reproduce their existing source-owner
resolution errors and the checked fixture's Rust assertion mismatch
between `JavaBoxedInteger` and an integer literal on both builds.
Two fixtures in the broader Native callback suite also reproduce the
missing no-argument `AssertionError` constructor on both builds. The
normal verification reran the Character identifier contract using the
same frozen producer artifacts.

## exp4j built-in functions

The two pinned sources contain 83 explicit declarations and 24
javac-derived constructors. The original Native baseline emitted the 23
anonymous implementations. Rust rejected the registry's stored-reference
conversions, its inherited getter forwarding and several numeric
expressions. It also rejected the missing constructor proof in the
original `cot` body.

| Original declaration | Native disposition |
| --- | --- |
| `Function` | Composed source base with checked construction and an abstract `apply` dispatch contract |
| `Function.name`, `numArguments` | Original name reference and argument count carried by each implementation |
| `Function(String, int)`, `Function(String)` | Checked constructor and default-arity delegation, retaining Java's validation order and messages |
| `Function.getName()`, `getNumArguments()` | Executable original getter bodies on the composed base |
| `Function.apply(double...)` | Virtual Native entry dispatches to each compiled subclass with its checked array argument |
| `Function.getAllowedFunctionCharacters()` | Fresh 53-unit array in the original order |
| `Function.isValidFunctionName(String)` | Exact Java 17 letter and decimal-digit checks on UTF-16 code units |
| `Functions`, javac-derived `Functions()` | Compiled source owner and default constructor |
| `INDEX_SIN`, `INDEX_COS`, `INDEX_TAN`, `INDEX_COT`, `INDEX_LOG`, `INDEX_LOG1P`, `INDEX_ABS`, `INDEX_ACOS`, `INDEX_ASIN`, `INDEX_ATAN`, `INDEX_CBRT`, `INDEX_CEIL`, `INDEX_FLOOR`, `INDEX_SINH`, `INDEX_SQRT`, `INDEX_TANH`, `INDEX_COSH`, `INDEX_POW`, `INDEX_EXP`, `INDEX_EXPM1`, `INDEX_LOG10`, `INDEX_LOG2`, `INDEX_SGN` | All 23 original static index values |
| `Functions.builtinFunctions`, static initializer | One class-initialization state owns a 23-entry nullable reference array populated once in source order |
| `Functions.getBuiltinFunction(String)` | Original name comparisons, null miss and existing reference on lookup success |
| `Functions$1` through `Functions$23`, their `apply` overrides and derived constructors | Separate source-backed anonymous allocations for `sin`, `cos`, `tan`, `cot`, `log`, `log1p`, `abs`, `acos`, `asin`, `atan`, `cbrt`, `ceil`, `floor`, `sinh`, `sqrt`, `tanh`, `cosh`, `pow`, `exp`, `expm1`, `log10`, `log2` and `signum`, with original argument reads, arithmetic, arity and checked effects |

The registry stores the optional function carrier and copies the original
reference on lookup. The Java-facing virtual call uses one nullable array
handle contract. A named payload can borrow that same handle for its body.
The `cot` constructor selection follows its exact anonymous method inside
the original static initializer, and a checked parent constructor retains
the original argument expressions as it binds their staged values.

The standalone oracle covers 47 rows at
`f35fbb44c171646dbae5fee34d1752a88b37ae3b37cdbbe091287d74f7168d1d`.
The authored Java caller covers eight rows at
`196495a58b4c61fd233d7d6e3080b1e2715610f8e19f34b7dc31f21920c52c54`,
including concrete and anonymous subclass dispatch, null lookup, empty
and null varargs arrays, and the original constructor validation errors.

The frozen normal CLI and regular library SHA-256 digests are
`b14389627e30b0f2e555465a9f21089ff704cf9a083cb46588f0cfb08b1af5e1`
and `0857a0f414907c1d20e376a9e9571e4c9cb8c386601b6e681e2683eda5a669c4`.

Four focused compiler regressions passed with `RUST_MIN_STACK=8388608`.
They cover exact Character overload selection, the anonymous constructor's
original executable and operand, primitive array reads in anonymous
comparisons, and source varargs precedence over the same-named JDK SAM.
The compiler test host used an isolated test checkout with compatibility
updates for nine pre-existing test compilation errors. The pre-existing
Character identifier test passed on the frozen normal build.

The same build preserved all 27 JTS Dimension, Location and Position
rows at `f0a0df9b16bcedd688aabacde96070f40fd681bc965bda3d12176b8c2572ee8a`
and all eight GATK `CompressedDataList` rows at
`3b330be74153d47dbfd0c47b7619243e802455b254b05ee6104d5dca74274ec8`.

`FunctionValue::apply` dispatches to compiled implementations. A subclass
supplied after translation as Java bytecode alone lacks a Native `apply`
body and is unsupported. Include its source in the Native build or deploy
a Rust implementation of `FunctionAnonymousDispatch` with the selected
array and exception contract.

## JTS Matrix

The registered one-file packet contains four explicit declarations and
one javac-derived constructor. The frozen normal producer from the exp4j
verification compiled the exact source on its first run.

| Original declaration | Native disposition |
| --- | --- |
| `Matrix` | Compiled source owner retaining `org.locationtech.jts.math.Matrix` |
| `swapRows(double[][], int, int)` | Checked cell-by-cell swap through the original row references, retaining completed column swaps if a later checked read throws |
| `swapRows(double[], int, int)` | Checked swap of two cells in the original vector, with the original same-index return |
| `solve(double[][], double[])` | Checked in-place elimination and back substitution, original overload calls and exception ordering, and a fresh solution vector or the original singular null |
| Javac-derived `Matrix()` | Executable default constructor |

The generated outer array retains optional row handles and the right-hand
vector can share one of those rows. Compound updates read the old value and
evaluate the right-hand operand before they take a mutable loan. The pivot
swap leaves row identities in place and retains mutations from any completed
columns when a later row is too short.

Both independent Java 17 runs and the Native observer matched 17 rows with
empty stderr at `ff8cb89336070cd1601215553f2a5d2ab61a76a0ee6c9dbe3dcd3cd1d9bef5a4`.
The oracle covers single-row and larger solutions, signed zero, singularity
after mutation, wrong dimensions, empty and missing rows, a right-hand vector
that aliases a row, duplicate row references, a partially completed ragged
pivot, and the independence of solution allocations across calls.

A two-file variant adds an authored Java caller with explicit null matrix
and vector arguments. The Native observer matched all five Java 17 rows with
empty stderr at `ab2505169756b3dca976446d26861fc61667a89b57f62ac50d0b37688dbee615`.
That replay checks the original null-pointer messages and which argument
fails first when both are null. It also checks that the supplied non-null
array is unchanged after each failing call.

## HTSJDK Iterables

The registered one-file packet contains four explicit declarations.
The normal Native producer from the exp4j verification compiled the exact
source on its first run.

| Original declaration | Native disposition |
| --- | --- |
| `Iterables` | Compiled source owner retaining `htsjdk.samtools.util.Iterables` |
| Private `Iterables()` | Compiled empty constructor body |
| `slurp(Iterator<T>)` | Constructs an independent list, tests `hasNext` before each `next`, and appends the original references and null elements in order |
| `slurp(Iterable<T>)` | Invokes the factory once and passes its original result to the iterator overload, propagating factory failure |

The standalone closure returns owned lists. The compiled Java caller's
identity comparisons and list alias select retained Native list handles.
Both assignments of the same Java list share the original handle, and each
separate invocation creates an independent list, including empty results.

The six standalone rows matched Java 17 with empty stderr at
`3a1b3d85071b7528a3d80ab5a69c17c0199338902802ab0db931938865fd87c6`.
They check traversal order, nullable item and reference identity, exhausted
and partially consumed cursors, and the original exception identity at
factory, `hasNext` and `next` boundaries. The authored caller checks list
aliasing and independence, then observes the exception classes for null
Iterable, null Iterator and a factory that returns null. All four rows
matched Java 17 with empty stderr at
`1ff1fdfd0097d8ec0af34780ad72aa45dd86f1ea565e26b0ca1adfffb64f7c48`.
A null Iterable's
Native message is `Java null receiver`. Java 17's helpful-null message names
`Iterable.iterator()` and the null parameter.

The callback must have a compiled Native implementation. A Rust cursor or
Iterable factory can implement the same checked operations. Java callback
bytecode supplied after translation lacks an executable Native body.

## exp4j built-in operators

The two registered files contain 49 explicit declarations and nine
constructors derived by javac. The original source compiled on Java 17.
The frozen Native baseline emitted one Rust compile error for the empty
root `super()` call. With the authored caller it also failed to emit the
unary-plus adapter because its checked primitive-array input was nullable.

The repaired normal CLI and regular library have SHA-256 digests
`b36ac2792b2c484fdd291351a491c0c0815c440e82b6772f7d1b49bcac417e0b`
and `09a2325127ae41094eea7daa816b9b2dd71853cc8fab1e48a2107c537fa0a78f`.

The fixed constructor consumes the established no-state root invocation
and preserves source assignment order. An anonymous override can return
a checked primitive-array access directly or use it within supported
arithmetic. The array-read lowerer keeps bounds and null checks when the
same formal becomes nullable through a compiled Java call site. The
constructor signature solver recognizes the exact Java String field store
among direct assignments and retains the original optional String reference
in the standalone closure.

| Original declaration | Native disposition |
| --- | --- |
| `Operator` | Shared source hierarchy carrier and abstract virtual dispatch contract |
| `PRECEDENCE_ADDITION`, `PRECEDENCE_SUBTRACTION`, `PRECEDENCE_MULTIPLICATION`, `PRECEDENCE_DIVISION`, `PRECEDENCE_MODULO`, `PRECEDENCE_POWER`, `PRECEDENCE_UNARY_MINUS`, `PRECEDENCE_UNARY_PLUS` | Eight original constants, including aliases |
| `ALLOWED_OPERATOR_CHARS` | One mutable static UTF-16 array published through retained handles |
| `numOperands`, `leftAssociative`, `symbol`, `precedence` | Original constructor fields retained on each base payload |
| `Operator(String, int, boolean, int)` | Constructs the payload in original assignment order, preserving the optional String reference even in the standalone closure |
| `isAllowedOperatorChar(char)` | Scans the original mutable static array by actual UTF-16 code units |
| `isLeftAssociative()`, `getPrecedence()`, `getSymbol()`, `getNumOperands()` | Four original getter bodies and virtual base forwarding |
| `apply(double...)` | Abstract checked virtual contract with the selected primitive-array representation |
| `Operators`, implicit `Operators()` | Compiled source owner and default constructor |
| `INDEX_ADDITION`, `INDEX_SUBTRACTION`, `INDEX_MUTLIPLICATION`, `INDEX_DIVISION`, `INDEX_POWER`, `INDEX_MODULO`, `INDEX_UNARYMINUS`, `INDEX_UNARYPLUS` | Eight original slot constants |
| `builtinOperators`, static initializer | Allocates one eight-slot array and places the eight retained dispatch objects in original initialization order |
| `Operators$1` through `Operators$8`, eight derived constructors | Eight distinct Native anonymous payload births with the original inherited constructor metadata |
| `Operators$1.apply`, `Operators$2.apply`, `Operators$3.apply`, `Operators$4.apply`, `Operators$5.apply`, `Operators$6.apply`, `Operators$7.apply`, `Operators$8.apply` | Addition, subtraction, unary minus, unary plus, multiplication, checked division, power, and checked remainder, respectively |
| `getBuiltinOperator(char, int)` | Switches on the UTF-16 unit, returns the cached object, and returns null for an unknown operator |

The standalone and authored-caller observers compare results to Java 17,
including signed-zero behavior, cached reference identity, character-array
mutation, nullable symbols and arrays, exception text, and original source
callbacks. NaN reporting uses Java's canonical `doubleToLongBits` value.
The standalone 21-row output matched at
`e4ebf32cce9fe96fe3555768e2f523080d2d656cf9a8923ba6e3a1c6a28d0a1a`.
The authored caller matched all eight rows at
`9c948240f554d82de1b5e1eb983573c0667b1ffd8b450c1c02275d062950e6d5`.
Both Native runs and both Java 17 executions for each observation had empty
stderr.

The affected exp4j replays matched their established Java 17 results with
empty stderr. This covers the nine value-token rows and the 47 standalone
and eight authored-caller function rows.

Four focused Rust regressions passed in an isolated test-only compatibility
checkout that corrected nine existing libtest compile errors. The ordinary
producer used the unmodified production build configuration. The constructor
runtime verifier initially exhausted its five-minute package watchdog. The
same CLI and library passed the affected fixture with a 900-second watchdog
in the isolated verification recipe. All five runtime checks passed with
`RUST_MIN_STACK=8388608`.

An untranslated Java subclass supplied after translation has no executable
Native override. Compile its source alongside the operator packet or provide
a Native implementation of the generated dispatch trait at deployment.

## JTS quadtree DoubleBits and IntervalSize

The registered two-file packet contains 20 explicit declarations and one
default constructor derived by javac. The original source translation
compiled on the first attempt with the authenticated Native producer from
the exp4j operators packet.

| Original declaration | Native disposition |
| --- | --- |
| `DoubleBits` | Compiled source owner with retained receiver handles where caller aliasing requires them |
| `EXPONENT_BIAS` | Original exponent bias of 1023 |
| `x`, `xBits`, `DoubleBits(double)` | Constructor retains the original double separately from its canonical Java bit pattern |
| `getDouble()` | Reinterprets the current mutable bit pattern as a double |
| `biasedExponent()`, `getExponent()` | Extracts the original eleven-bit exponent field and applies the bias |
| `zeroLowerBits(int)`, `getBit(int)` | Applies wrapping mask construction and Java's masked 64-bit shift distances |
| `numCommonMantissaBits(DoubleBits)` | Reads both receivers in the original low-to-high order, including a comparison with the same allocation and a checked null peer |
| `toString()`, `toBinaryString(double)` | Formats the bit pattern as unsigned binary and appends the stored original double using Java display |
| `powerOf2(int)` | Enforces the original inclusive normal exponent bounds and constructs the checked double bit pattern |
| `exponent(double)`, `truncateToPowerOfTwo(double)` | Reuses the original object construction and bit operations |
| `maximumCommonMantissa(double, double)` | Preserves the zero and unequal-exponent exits and mutates the selected first mantissa |
| `IntervalSize`, implicit `IntervalSize()` | Compiled source owner and default constructor |
| `MIN_BINARY_EXPONENT` | Original limit of -50 |
| `isZeroWidth(double, double)` | Checks equality, then divides the width by the larger absolute endpoint and applies the inclusive exponent test |

The standalone Native observer and both independently compiled Java 17 runs
matched all 18 rows with empty stderr at
`bc3d1349b080826a85c0375484d189bc5dc81b0300100a7996c4fb2af125291b`.
The oracle exercises signed zero, subnormal and canonical NaN handling,
bounds text, same-object comparison, masking at 64 bits, exponent limits,
binary formatting and the quadtree interval threshold.

The authored caller makes the mantissa peer nullable through the original
virtual method signature. Its two Native rows matched Java 17 with empty
stderr at `5c89c2462c7760421219fd5658493ad124d3dfe1517fa64f202a6bd501cd6044`.
The null result includes Java 17's full member and parameter diagnostic.
The masked-display case confirms that `toString()` reads the updated bits
and displays the original numeric value. Both closures compiled without
translator changes.

## HTSJDK PeekIterator

The registered one-file packet contains nine explicit declarations. The
normal Native producer from the exp4j operators packet compiled the
original source on the first attempt.

| Original declaration | Native disposition |
| --- | --- |
| `PeekIterator<T>` | Compiled source owner with a checked native iterator interface |
| `underlyingIterator`, `PeekIterator(Iterator<T>)` | Retains the original cursor reference, including its nullable receiver slot |
| `peekedElement` | One nullable cache slot, with Java null as the empty sentinel |
| `hasNext()` | A cached reference short-circuits the backing callback |
| `next()` | Returns and clears the cached reference, or invokes the backing cursor when the cache is empty |
| `peek()` | Reads the backing cursor only while the cache is empty and retains the returned reference |
| `remove()` | Throws a checked `UnsupportedOperationException` independently of the cursor |
| `getUnderlyingIterator()` | Returns the original backing cursor handle |

The exact standalone Native output matched both independent Java 17 runs
over nine rows with empty stderr at
`abd666a8462e299188a606f5c2af3515f2081e887931b333c3328e8c7b4a6a89`.
The oracle checks backing identity, cache and cursor interleaving, checked
exhaustion text, and the original treatment of null elements. Peeking a null
advances the backing cursor and leaves the cache empty.

The authored caller exposed a separate interface boundary. The original
Native build lost the concrete class's `Iterator<String>` parent during
diamond inference and attempted three incompatible erased conversions. It
also emitted Rust value equality between the cursor view and its source
object. The repaired inference uses the original bound stock Iterator
parent and routes both constructor sites through the existing checked
live adapter. The comparison retains both operands in Java evaluation
order and compares their original allocation identities.

The repaired caller matched both Java 17 runs over four rows with empty
stderr at
`d56e0fe3f68d518f1e85788ba0e22d16edd768e9888ddb35cef13429083e81dd`.
The backing class also implements the stock Serializable marker. The
resolver retains the authenticated Iterator owner alongside that marker.
The caller checks identity across the iterator view, shared cache traversal,
removal through both the wrapper and its backing object, and the helpful
null-receiver exception. The original source also matched all nine rows
on the repaired normal producer. The four affected IterableAdapter and
Iterables replays matched 6, 14, 6, and 4 rows with empty stderr.

The authenticated normal CLI and regular library SHA-256 digests were
`000bd21fd107322daf40a9ff6e4e972632c226f2654d5d489cc02fec1aa55c83`
and `fb6c99fcc6c69c1f022e5ff8caa5352f6af222ea675023146fdad1831f49d736`.
Four focused Rust checks passed with `RUST_MIN_STACK=8388608` in an
isolated test-only checkout containing compatibility corrections for
pre-existing libtest compilation errors. The isolated normal verification used a longer packaging timeout for the
Character runtime regression after the earlier guarded run timed out during
assembly.

The backing cursor needs a compiled Native implementation. A Rust
`JavaIterator` adapter can supply the checked operations. Java callback
bytecode supplied after translation lacks an executable Native body.

## Jahmm ExponentialDistribution

The packet contains two registered production files with twelve explicit
original declarations. The first normal Native build compiled and matched
all fifteen distribution observer rows. The generated uniform provider
sampled clock nanoseconds on each call. The original observer checks only
that the generated exponential sample is nonnegative, so it also passed with
that provider.

| Original declaration | Native disposition |
| --- | --- |
| `RandomDistribution` | Native interface retaining the original Serializable marker ancestry |
| `RandomDistribution.generate()`, `logProbability(double)`, `probability(double)` | Three executable interface slots dispatched to the supplied compiled implementation |
| `ExponentialDistribution` | Compiled source owner implementing the interface |
| `rate` field, `rate()` | Original scalar storage and read |
| `serialVersionUID` | Associated signed 64-bit constant with the exact original value |
| `ExponentialDistribution(double)` | Ordered `<= 0` check, checked exception with the original text, and rate initialization |
| `logProbability(double)` | `ln(rate) + (-n * rate)` with NaN, infinity, and signed-zero behavior |
| `probability(double)` | `rate * exp(-n * rate)` including the original behavior for negative inputs |
| `generate()` | One draw from the shared native Math provider, followed by `-ln(u) / rate` |

The default stock Math operation now reaches a lazily seeded synchronized
48-bit generator. Each double combines the next 26 bits and 27 bits. The
same generated provider produced all forty fixed-seed Java 17 values bit for
bit. A separate caller checks the short and fully qualified stock Math
spellings. The generated package retains a single state holder for both.
The interface accepts compiled Native implementations of `RandomDistribution`.
The registered declarations use Serializable as marker ancestry. They expose
no object-stream operations.

The observed distribution, seeded sequence and dual-spelling caller matched
15, 40 and 1 Java 17 rows with empty standard error. The focused planner
check verified the default selection and configured provider overrides under
both stock owner spellings. The authenticated normal CLI SHA-256 was
`8f1606acbd4259e3dcb47398290799f6f5ad6602e45d35b3e15ddbd1b8604595` and the regular library SHA-256 was
`eb2f2539675d66c63dfd25d11fe255c4a35905eb78700267383dd64538663b70`.

The standalone observation has SHA-256 `399023cbd3a8b79b824d89de16953a8ef82313ddd40cc2bbc48da0b6aebdaa0e`.

## JTS Assert and AssertionFailedException

The packet contains two registered production files with ten explicit
original declarations. The Java 17 census also found Assert's compiler-derived
default constructor. The first normal Native source-only build compiled and
matched nine rows covering present Object arguments and assertion details.
Its two equals overloads required boxed Object arguments, so their public
Native signatures could not carry Java null. The normal authored-caller build
accepted both null positions after caller literals supplied nullable argument
constraints. The standalone source ingress now carries nullability independently
of the callers present during translation.

| Original declaration | Native disposition |
| --- | --- |
| `Assert` | Compiled source type exposing the original static methods |
| `isTrue(boolean)` | Forwards with an absent message |
| `isTrue(boolean,String)` | Selects the original exception constructor and preserves absent and empty messages |
| `equals(Object,Object)` | Forwards both nullable Object references with an absent message |
| `equals(Object,Object,String)` | Checks the actual receiver, dispatches its original equals operation with the nullable expected argument, and on false converts expected then actual to Java text before adding the optional detail |
| `shouldNeverReachHere()` | Forwards with an absent message |
| `shouldNeverReachHere(String)` | Raises the original exception with conditional detail |
| `AssertionFailedException` | Compiled source exception retaining its qualified class name and RuntimeException ancestry |
| `AssertionFailedException()` | Constructs the source exception with an absent message |
| `AssertionFailedException(String)` | Constructs the source exception with the supplied optional message |

The Native signature planner gives stock Object parameters of public static
source methods nullable slots. It preserves the selected Object owner and
payload representation, including configured replacements and source shadows.
The checked equality and text operations consume the existing nullable slot.
The null-receiver rows compare exception class and callback order. The
assertion failure rows also compare the source-computed exception message.

The equality entry points dispatch to implementations compiled into the
Native program or supplied through an executable Native object adapter.
An Object implementation supplied as arbitrary untranslated Java after
translation would require compiling its equals and toString behavior ahead
of time or providing a Native adapter that implements those operations.

The normal Native standalone, authored dispatch and authored checked-callback
observers matched 11, 11 and 5 independent Java 17 rows with empty standard
error. The policy test covered the stock owner, a source shadow, a type binder
and a package-private declaration. A fresh digest check found no stock Object
formal candidates in the 26 registered blobs of the preceding 18 packets.
The normal CLI SHA-256 was `7e8253a6367d60790c92a854b0471964cfb1cbe6e92e54763ac3c31990d1f14e` and the regular library
SHA-256 was `ccf362df29f1be076843b51856efe9e563fd6fd1ae60c59990d07ba8b7174804`.


The standalone observation has SHA-256 `5451367b00393b3f449c74146630ed5642f1f7db073b61a1450c021fdc0aa958`.

Object preservation covered erased field identity and nullable arguments. The
JTS caller separately covered throwing overrides. The preceding and current
authenticated producers emitted byte-identical Rust for two failing repository
fixtures. The CSV observer exposed missing runtime class metadata in the shared
generic array copy after adapting its stale primitive transport. The generic
Object fixture has existing erased dispatch and trait ABI errors. Both failures
were retained independently of the JTS acceptance.
## HTSJDK IterableOnceIterator

The exact one-file packet contains five explicit declarations and one
javac-derived constructor. The authenticated predecessor emitted the
original method body, but the successful `return this` branch tried to
return a borrow of the abstract source object as an owning iterator. An
authored subclass also exposed incompatible inherited carrier results and
the difference between a null item and the end of the iterator.

| Original declaration | Native disposition |
| --- | --- |
| `IterableOnceIterator<T>` | Source abstract owner with the original stock `Iterator<T>`, `Iterable<T>` and `Closeable` parents. A known compiled subclass supplies the live operations on its owning receiver. |
| `iterated` | Original per-receiver Boolean field, initialized false for the compiled child and updated once before publishing the iterator view. |
| `iterator()` | Returns an owning cursor view of the same Java object on the first call. The second call throws `IllegalStateException` with the original message. The cursor preserves nullable items and dispatches to the compiled source operations. |
| `remove()` | Throws the original `UnsupportedOperationException` with `remove() not supported`. |
| `close()` | The original method completes successfully without state changes. A compiled override is dispatched on the original owned receiver through either the base or `Closeable` view. |
| Javac-derived `IterableOnceIterator()` | The callable concrete subclass constructor includes the original inherited initialization. The abstract class has no directly instantiable receiver. |

The generated generic base forwards the full instantiated cursor after
checking the construction invariant. The owning cursor and erased
`Closeable` views both retain the source allocation. The overload resolver
uses the original JDK hierarchy owner records for `Iterable` and
`Closeable` and preserves invariant generic argument checks. The alias
audit receives an exact local transfer receipt from emission.

The direct authored subclass oracle covers iterator identity, mutation
through the original object and iterator, null items, exhaustion,
exception messages, and enhanced-for iteration. The separate override
oracle calls `close()` through the stock interface and through the
original abstract base view and checks the same counter after each call.
The compiled deployment requires the concrete subclass and its method
bodies in the Native source closure. An application that obtains new Java
subclasses after translation needs to compile those subclasses into the
closure or supply equivalent Native implementations of the required
operations.

The authenticated Native CLI and regular library have SHA-256 digests
`b8c1e0bfa24aec248694a6be38c81c3340ee660f177d720771a139e1f511f96e`
and `76b84339a53d15b2bc2d051f04d8ccb8775054250d642e2bdaa91145c85b0f15`.
The standalone exact source compiled. Both Java 17 runs and the Native
caller matched all seven rows with empty stderr at
`a060381b17857f028fbad7b9cbc839ba8b45973b7ec465bc078fed6d937efd8c`.
The override oracle matched its one row with empty stderr at
`8b690eee8b8c30246fb3c0743bcb34de3711b0759c8f2d55918694c946207765`.
Ten observations of earlier HTSJDK and GATK iterator packets also
matched their Java 17 output. The replay covers IterableAdapter,
Iterables, PeekIterator, PeekableIterator, CloseAtEndIterator,
CompressedDataList, and AbstractIterator.

## Jahmm GaussianDistribution

The exact two-file packet contains 22 explicit declarations and no
javac-derived declarations. The authenticated predecessor compiled the
packet and reproduced the first 11 direct oracle rows. The stock Random
facade was a unit struct, and `generate()` panicked when it called the
unimplemented `nextGaussian()` method.

| Original declaration | Native disposition |
| --- | --- |
| `GaussianDistribution` | Compiled source class implements `RandomDistribution`. |
| `mean`, `deviation`, `variance`, `logVarianceTerm`, `varianceTerm` | Original double fields retain the constructor calculations. |
| `randomGenerator` | Original class-static reference initializes once and retains an owning stock Random handle. |
| `PI2`, `LOG_PI2`, static initializer | Original ordered assignments compute both fields. |
| `GaussianDistribution()`, `GaussianDistribution(double,double)` | The default constructor delegates. The parameterized constructor retains the calculations and rejects both zero signs and negative variance with the original exception. |
| `mean()`, `variance()` | Executable original parameter observations. |
| `generate()` | Draws from the shared stock generator and applies the original deviation and mean in source order. |
| `logProbability(double)`, `probability(double)` | Executable original density formulas, including the observed infinity and NaN paths. |
| `serialVersionUID` | Emitted original long constant. |
| `RandomDistribution` | Compiled source interface with the original `Serializable` marker in its Java ancestry. |
| Interface `generate()`, `logProbability(double)`, `probability(double)` | Executable dispatch to the compiled distribution implementation. |

The stock generator uses the Java 48-bit state, preserves allocation
identity when cloned, and caches the spare Gaussian per generator.
Reseeding clears that cache. The verified source callers cover a shared
stock alias, a signed long constructor and setter selected from int
arguments, the bounded rejection path, and continued draws on the
original allocation. The imported stock type remains distinct from the
companion source class named `Random`.

The Gaussian observer compares ordinary samples at the Java oracle's
scaled precision and interleaved uniform draws by their raw bits. The
seeded Rust observer uses the existing generated crate-visible accessor
in a guarded same-crate build, preserving the original field's visibility.
The no-argument generator uses a process-wide atomic seed uniquifier and
the Native monotonic clock. The existing Math holder remains independent
of distribution generator instances and uses the same state algorithm.

The authenticated Native CLI and regular library have SHA-256 digests
`34ca91c791872b962639c3c8595d73e6cf1ba4bc581cba64cb53e61bde68593b`
and `b7229a4f809368198fbc196a7ac2431ebca0ab7e25f9afaf4b7e72ae88a2a1be`.
The standalone exact two-file source closure compiled. Each Native
observation matched two independent Java 17 runs with empty stderr.

| Observation | Matching rows | Stdout SHA-256 |
| --- | ---: | --- |
| Direct | 15 | `8e0a6363410d45b2102d91e7af2c19a4ab64b7bf6e02b4409b75c9cbab9135ef` |
| Seeded | 12 | `d1f915c0145018c76964e842d389ecffadb7d3834740be628fb719c928bba7a8` |
| Static | 1 | `e2d6db39dedbb042224ad1d58cb5d97e649662cdb8281e7d1c6c9c46f8d596b0` |
| Object | 1 | `37e34e9ba3af1e027baa56aabcb836f13ce346a44840b213f9e133c8fa64c9c7` |

All three affected Jahmm ExponentialDistribution observations also
matched their previous Java 17 outputs, including the 40 raw seeded
uniform rows.

## JTS ObjectCounter

The exact packet contains 11 explicit declarations and no javac-derived
members. The authenticated predecessor compiled the pinned Java source but
emitted a String-keyed raw map with an unavailable constructor adapter. The
first lookup also lost the owning Counter identity and the external method
signature dropped support for null keys.

| Original declaration | Native disposition |
| --- | --- |
| `ObjectCounter` | Compiled source owner with one retained checked HashMap per instance. |
| `counts` | Original private raw Map declaration. Its physical key and value each store nullable canonical Object references. The authenticated initializer chooses stock `HashMap()`, and each field use selects a direct stock `Map.get` or `Map.put`. |
| `ObjectCounter()` | Executes the declaration initializer once for the new owner. |
| `add(Object)` | Looks up the incoming key. A missing count allocates and inserts a Counter. An existing count increments through the stored reference. A key callback can throw before a write. |
| `count(Object)` | Looks up the incoming key, casts the result through its original Object reference, and returns zero for an absent count. |
| `Counter` | Compiled private nested source type with one owning reference per retained counter. |
| `Counter.count` | Original signed integer field. |
| `Counter()`, `Counter(int)` | Execute both original initialization paths. |
| `Counter.count()` | Reads the retained accumulator. |
| `Counter.increment()` | Updates the stored accumulator with Java integer wrapping semantics. |

The checked map retains the key's runtime identity and invokes the incoming
key's `hashCode` and `equals` in stock order. A lookup copies a live optional
Object header when the same Java reference is needed for insertion. A cast
recovers the owning Counter reference, so increments remain visible through
later lookups. The authenticated formal type graph distinguishes bootstrap
Object from source classes and enclosing type variables.

The checked runtime hashes before it captures the table for insertion.
A compiled key can insert into the same counter during `hashCode`, and
the outer insertion then observes the updated table. Lookups and equality
scans still guard against structural changes while they traverse an active
table. Matching Java in those cases requires retaining the original table
and node references for the duration of a reentrant callback.

New Java key classes need executable `hashCode` and `equals` bodies in the
translated closure or equivalent Native implementations on an original
reference header. The map has no execution path for arbitrary new bytecode
supplied after deployment.

The authenticated Native CLI and regular library have SHA-256 digests
`4c4b3bb499cdbdb109a6bdc4e16bff37a642f2a2db8f883185bcd37481a5ff2c`
and `69d1f23863151fe01acb501d9cf6d148d95a4ab0a1aec788078314a573a83342`.
The standalone exact Java source compiled as Rust. Each Native observation
matched two independent Java 17 runs with empty stderr.

| Observation | Matching rows | Stdout SHA-256 |
| --- | ---: | --- |
| Standalone exact packet | 11 | `0f0c7c0cc07fc78302d0782d421c96d3e67f9dacdcd9b0566b8f93104b8451ab` |
| Co-translated Java caller | 11 | `0f0c7c0cc07fc78302d0782d421c96d3e67f9dacdcd9b0566b8f93104b8451ab` |
| Throwing hash callback | 1 | `c54f087c354ac5ecc5fe0fd445114d554a687c3691bb447609b591718140b83b` |
| Throwing equality and exception identity | 1 | `d78b470cff54fbe8c405f4c814caba2175a6b12e93fa3ef9ab537cfeef3e76d1` |
| Reentrant hash callback | 2 | `44903c635406ffde9b9db5ec2d2e57b2720b960713c687f3295c6618dba6d1ac` |

GATK CompressedDataList, HTSJDK ListMap, Picard Graph components, and
JTS Assert also matched their previous Java 17 results across 31 rows.
The focused toolchain checks covered stock key dispatch, generic Object
reference identity, and nullable equals arguments.

## HTSJDK ValidationUtils

The exact packet contains 11 explicit declarations and one javac-derived
constructor. The authenticated predecessor emitted incompatible Rust
bounds for `Collection<I>` and `Collection<?>`. The authored Java caller
also exposed missing Native ArrayList superclass operations and nullable
Supplier results.

| Original declaration | Native disposition |
| --- | --- |
| `ValidationUtils` | Compiled source owner with the ten original overloads and predicates. |
| Javac-derived `ValidationUtils()` | Executable default constructor. |
| `nonNull(T)` | Forwards the original reference with the default object name. A successful call returns the same reference. |
| `nonNull(T,String)` | Tests null before returning the original reference. The String overload preserves a null name in Java concatenation. |
| `nonNull(T,Supplier<String>)` | Defers the checked Supplier call until rejection. A missing receiver, a null supplied message, and a thrown source exception retain distinct outcomes. |
| `nonEmpty(T,String)` with `T extends Collection<?>` | Preserves the concrete owning reference, rejects null before dispatch, and runs its virtual `isEmpty` operation once. |
| `isNonEmpty(Collection<?>)` | Returns false for null and otherwise invokes the original collection's checked `isEmpty` operation through a borrowed view. |
| `nonEmpty(String,String)` | Rejects null before its emptiness test, preserves the message's String rules, and returns the original nonempty reference. |
| `nonEmpty(String)` | Delegates with the original default name. Whitespace remains nonempty. |
| `nonEmpty(T)` with `T extends Collection<I>` | Carries the original item binder into the wildcard overload and returns the original collection. |
| `validateArg(boolean,String)` | Constructs a checked exception only on rejection. The direct message remains nullable. |
| `validateArg(boolean,Supplier<String>)` | Evaluates the invocation condition before entering the Supplier result path. The original supplied message or callback failure determines the exception outcome. |

The co-translated source subclass keeps one stock ArrayList base. A lexical
`super.isEmpty()` checks that base, while Collection invokes the override on
the original subclass reference. The caller observes a stored null element,
both retained references through the declared List locals, and the exact
number of virtual checks. The two List locals preserve their original
nominal types and use the owning subclass reference for their checked
reference comparisons.

The Supplier result carries `Option<JavaString>` independently from the
callback receiver. A retained closure copies a native StringBuilder header
before capture. Later Java concatenation borrows that header, so the
round-trip observes the same mutable builder. The direct observer also
checks that the `nonNull` passthrough does not require a Clone operation on
its value.

The authenticated ArrayList superclass path covers a compiled direct,
final, no-argument subclass with a stock String element binding and the
selected base operations. The checked Collection API can call known
compiled implementations or a Native implementation of its reference
operations. A newly supplied Java class requires its method bodies to be
compiled into the Native deployment.

The authenticated Native CLI and regular library have SHA-256 digests
`c329b4542374c07701d77ee8d597b1023feb64e13a6baca5ef55209a083ddc88`
and `160288e886aa1eb4654f749645dc189c6c5bfebf852864efd3507d8b6afb2c94`.
The standalone exact closure compiled. The direct Rust caller and the
co-translated Java caller each matched all 26 Java 17 rows with empty
stderr at `cbc7d995d2d4f46d238ec0967cf3f1af81b0ca74286b614bf944a8b25680ad40`.
The earlier HTSJDK CodeUtil and Iterables and JTS Assert and ObjectCounter
observations matched across 38 replayed rows.

A preservation fixture still fails to compile a legacy Optional value.
The predecessor and this producer emit the same `NullableNativeSupplierProbe.run`
body and the same missing `Clone` error for `Box<dyn Any>`. The
`ProducerBuilderCopyProbe` reproduces the same generic interface conversion
and moved field errors with byte-identical source-owner Rust from both
producers. The nullable Supplier, retained callback, and generic Clone
preservation checks passed on the authenticated compiler pair.

## Jahmm LogNormalDistribution

The authenticated Native baseline compiled this exact three-file closure
without a translator change. The independent census found 39 explicit
declarations and no javac-derived members. The original source includes
LogNormalDistribution and the same pinned GaussianDistribution and
RandomDistribution files audited in packet 21.

| Original declaration | Native disposition |
| --- | --- |
| `LogNormalDistribution` | Compiled source owner implements the original distribution interface. |
| `mean`, `variance`, `standardDeviation`, `logTerm` | Four original double fields. The constructor computes the deviation and reads the Gaussian class's initialized log constant when computing the log term. |
| `SQRT2PI` | Source class initialization computes and stores the original square root before constructing the generator. |
| `randomGenerator` | Own class-static stock Random allocation, independent of the Gaussian source class's generator. |
| `LogNormalDistribution()`, `LogNormalDistribution(double,double)` | Delegating and parameterized constructors keep the default parameters, ordered calculations, and checked exception for nonpositive variance. |
| `mean()`, `variance()` | Executable reads of the stored log-domain parameters. |
| `arithmeticMean()`, `arithmeticVariance()` | Original exponential formulas and arithmetic order. |
| `generate()` | Draws a Gaussian from this class's generator, scales and shifts the value, and exponentiates it. |
| `logProbability(double)`, `probability(double)` | Original checked argument paths and original density formulas. The signed-zero, negative, positive-infinite and NaN observations match. |
| `serialVersionUID` | Original private long constant. |

The companion owners keep the declaration dispositions from packet 21.
The current emitted Gaussian owner includes both constructors, all five
methods, the five instance fields, its Random reference, the two ordered
static assignments and their initializer, and the original long constant.
The interface retains its three dispatch methods and Serializable marker
ancestry. The packet exercises distribution methods, with Java object
serialization outside these call paths.

The CLI and regular library are the same authenticated pair used for
HTSJDK ValidationUtils. Both observers matched two independent Java 17
executions byte for byte with empty stderr.

| Observation | Matching rows | Stdout SHA-256 |
| --- | ---: | --- |
| Direct | 17 | `2d85c3962b38f3063358437e3f428a06d24923bab2c315030bd6c41c758b03c9` |
| Seeded | 8 | `4e9091c4f205286e42430af90d3d07d002c025220e3381def4fd212b9dcbdd52` |

The direct observer compares the default draw's finite-positive property.
The seeded observer interleaves draws from the two source classes, checks
Gaussian-derived values at the oracle's scaled precision, checks uniform
draws by their raw bits, and reseeds one instance. The guarded same-crate
observer uses the generated accessors for the existing Native handles.

## JTS PriorityQueue

The exact one-file closure has 11 explicit declarations and no
javac-derived members. The authenticated predecessor emitted the original
heap fields but failed to compile its raw Comparable parameter path.
Both heap stores rejected the concrete placeholder and the direct
comparison had no implementation. The heap's intermediate Object
binding also unwrapped a nullable list result before Java would use it.

| Original declaration | Native disposition |
| --- | --- |
| `PriorityQueue` | Compiled source owner holds the original heap fields. |
| `size` | Signed Java int counting logical items, with source-order changes preserved on checked failures. |
| `items` | Retained raw ArrayList with nullable owning Object headers and checked index operations. |
| `PriorityQueue()` | Creates the empty backing list with its original null sentinel. |
| `add(Comparable)` | Appends and increments the size before staging the original sentinel. Retains the key's owning reference and calls the selected checked Comparable operation after evaluating its argument. |
| `isEmpty()`, `size()` | Original observations of the logical size. |
| `clear()` | Resets the logical size before clearing the backing list, including its sentinel. |
| `poll()` | Retains the original smallest header, copies the logical tail, updates the size, and reorders. Null and checked index failures follow the original list operations. |
| `peek()` | Returns the same header stored at index one or Java null when the queue is logically empty. |
| `reorder(int)` | Keeps the raw Object local nullable, checks both explicit Comparable casts in Java order, preserves the tie direction, and copies original references through the heap. |

A selected raw Comparable formal keeps its Java descriptor while using
the same nullable Native header as the list. A known source class
implements the selected interface through its compiled erased bridge.
The caller uses the authenticated java.base parent to select the
original overload. The bridge checks its own argument type before
calling the original body. Bootstrap numeric and text wrappers use their
existing Native comparison operations.

Repeated comparisons copy only the handle, preserving identity. The
direct raw call evaluates its right operand before checking receiver
null. Explicit casts still establish the checked interface before
evaluating the right operand. The Native heap operations release their
list loans before invoking comparison code. The source keeps writes
that precede an exception, including the increased size after a failed
insertion.

The authenticated CLI and regular library have SHA-256 digests
`acfe59685f2204871f7066fa370ba7e83882d82c27f734ab717d66c95f139119` and
`35f7c18532dce6a664cb2fd123eb62757f6b37a603f891a29007b5ff3825b4a2`. The exact
closure compiled and all observations matched two independent Java 17
executions byte for byte with empty stderr.

| Observation | Matching rows | Stdout SHA-256 |
| --- | ---: | --- |
| Direct | 20 | `22a321c2d91d7a5575670f75c76a873fba34cf00707e7ad867c1c5d3eb0bcc83` |
| Post-failure null hole | 3 | `49c1925c8e11d7dc03b54450a6ccefa030c646c44572b5528dd8ed34b010eea6` |
| Co-translated caller | 18 | `7c8fc9e93db3474206e834a4b354041ec6517c284d95a4f123cd167eb319973d` |

The co-translated caller exercises the original checked Runnable
around the failed insertion after clear. The direct and post-failure
observations also check the erased bridge rejection and continued reads
after a failed null insertion. JTS ObjectCounter and HTSJDK
ValidationUtils matched across 37 replayed rows. The focused contracts
checked argument evaluation before receiver null, source comparison
dispatch, and the typed Comparable view's state and identity.

Native queue keys can use supported bootstrap wrappers or compiled
Comparable implementations with a checked erased entry. A new Java
class supplied after translation needs its comparison body compiled into
the Native deployment or implemented through a registered Native
comparison operation.

## HTSJDK RuntimeScriptException

The authenticated baseline compiled the one-file original closure.
The independent census identified five original declarations, with no
javac-derived member.

| Original declaration | Native disposition |
| --- | --- |
| `RuntimeScriptException` | Compiled source owner with the original HTSJDK binary name and RuntimeException ancestry. The exported checked exception retains the owning source reference. |
| `RuntimeScriptException()` | Initializes the stock base with an absent message and a cause slot open to its first assignment. |
| `RuntimeScriptException(String)` | Retains the nullable message reference and leaves cause initialization open. |
| `RuntimeScriptException(String,Throwable)` | Retains the nullable message and cause references. The cause slot is initialized even when its value is null. |
| `RuntimeScriptException(Throwable)` | Initializes the nullable cause slot and derives the message by one checked virtual `toString()` call on a present cause. |

The observations cover all four constructors, null inputs, one-shot
cause initialization, and preservation of the original wrapper and cause
references. The co-translated caller observes the virtual text call
through a compiled Throwable subclass and the same exception object
after a superclass catch.

The CLI and regular library are the same authenticated pair used for
JTS PriorityQueue. Both Native observers matched independently compiled
Java 17 output byte for byte with empty stderr.

| Observation | Matching rows | Stdout SHA-256 |
| --- | ---: | --- |
| Direct | 16 | `61d8261ee07cf3a0b92ca85a635c2ac6dd3755bb300426c83e469df25cf643b7` |
| Co-translated caller | 20 | `4c090f294285d7424cd29c2244bc0578cae581a16b8fae92e60b5f3c8ceb65cc` |

## Jahmm PoissonDistribution

The exact two-file closure contains 19 original declarations and no
javac-derived member. The authenticated Native baseline compiled with
the same CLI and regular library used for JTS PriorityQueue.

| Original declaration | Native disposition |
| --- | --- |
| `PoissonDistribution` | Compiled source owner implements the original discrete distribution interface. |
| `mean` | Stores the original double passed to the constructor. |
| `logFactTable` | One class-static, checked double array initializes the original 30 entries. |
| `C0`, `C1`, `C3`, `C5`, `C7` | Original double coefficients used in the Stirling expression. |
| `PoissonDistribution(double)` | Checks the original nonpositive condition and retains the original mean. |
| `mean()` | Executable read of the original parameter. |
| `generate()` | Multiplies draws from the existing Native Math random holder until the original cutoff, then returns the adjusted Java integer count. |
| `logProbability(int)` | Executes the original log-domain formula and propagates the checked argument exception from the factorial helper. |
| `probability(int)` | Exponentiates the checked result in source order. |
| `logFactorial(int)` | Uses the original table length to select the lookup or Stirling calculation. Negative indices keep the original checked failure. |
| `serialVersionUID` | Original private long constant. |
| `DiscreteDistribution` | Compiled interface with the original Serializable marker ancestry. |
| Interface `generate()`, `logProbability(int)`, `probability(int)` | Dispatch through the compiled Poisson implementation. |

The observer covers ordinary masses and log masses, the original
table-to-Stirling boundary, the tail and recurrence, NaN propagation,
both zero signs in invalid construction, and negative observations.
The unseeded draw is checked for its nonnegative result in the ordinary
parameter case. The Native observer matched 17 Java 17 rows with empty
stderr at
`fb53f63c1022778587b1617def1087e069314ecbc1d9fde509498c4889e84e6b`.

## JTS ItemBoundable

The packet contains two files, eight original declarations, and no
javac-derived member. The exact predecessor compiled with a public
constructor that required both Object arguments to be present. The
co-translated Java caller supplied enough null evidence to make its
separate constructor build nullable. The authenticated signature rule
now retains each original nullable parameter in the standalone closure.

| Original declaration | Native disposition |
| --- | --- |
| `Boundable` | Compiled source interface with owning receiver adapters for known implementations. |
| Interface `getBounds()` | Checked Native callers receive the compiled implementation's nullable Object reference through virtual dispatch. |
| `ItemBoundable` | Compiled source owner implementing Boundable and carrying the original Serializable marker ancestry. |
| `bounds` | Retains the nullable original bounds reference. |
| `item` | Retains the independently nullable original item reference. |
| `ItemBoundable(Object,Object)` | Moves each nullable argument into its original field. |
| `getBounds()`, `getItem()` | Return the selected field's reference. Changes through another alias remain visible. |

A Native caller can provide a retained Object header or a modeled
linked reference through the published erased carrier. Getter
reference copying uses those existing representations. An external
payload needs that retention contract before it can enter this Java
reference boundary.

The direct caller and translated Java caller matched all five Java 17
rows, including independent null arguments, aliasing through the
interface, mutation, and equal String contents with distinct
identities. Both observations had empty stderr and stdout SHA-256
`0f48a9ea5b6a585b9392884cd891313d42df08c374cd934cf75b78c987f6b287`.
Eleven JTS ObjectCounter replay rows also matched.

The CLI and regular library have SHA-256 digests
`9bcc1f742e3dcc7fb23268a859093a42dac2513930a6435950ea8fea2bfbc35a` and
`294d2601cd42ef643aff371e8d073d8c8ecfbe9eb1441cee31cd91e2e2b1398d`.
The focused checks also verify independent null ingress in a constructor
compiled without a Java caller, and preserve the existing published
parent view's identity and shared state.

## HTSJDK StopWatch

The exact one-file closure has nine explicit originals and a
javac-derived default constructor. The authenticated Native baseline
compiled with the same CLI and regular library used for JTS
ItemBoundable.

| Original declaration | Native disposition |
| --- | --- |
| `StopWatch` | Compiled source owner holds three independent instance fields. |
| Javac-derived `StopWatch()` | Executable default constructor initializes the original zero times and false running state. |
| `startTime`, `elapsedTime`, `running` | Preserve the original signed Java long values and boolean state. |
| `start()` | Reads the Native wall clock in milliseconds, records the start time, and sets running. |
| `stop()` | Reads the wall clock, accumulates the original signed difference, and clears running. |
| `reset()` | Calls stop before resetting the timestamps. |
| `getElapsedTime()` | Adds a current interval only while running. The stopped value stays fixed. |
| `getElapsedTimeSecs()` | Divides the elapsed milliseconds by 1000 with Java integer truncation. |

The Native observer matched nine independently compiled Java 17 rows
with empty stderr at
`d7f72ac029c5e6d81010a9a0f696c1a3086d497241977f2e43aa920eef952370`.
The oracle compares reset and instance isolation, frozen values after
stop, and integer truncation. Its output uses no absolute timestamp.

## Jahmm SimpleMatrix

The exact one-file closure has 26 explicit originals and a
javac-derived default constructor. The authenticated predecessor
compiled the exact source and its direct observer matched Java 17.
The translated Java caller exposed a separate array text gap.

| Original declaration | Native disposition |
| --- | --- |
| `SimpleMatrix` and javac-derived `SimpleMatrix()` | Compiled source owner and executable default constructor. |
| `matrix(int,int)`, `matrix(int)` | Checked matrix allocation with distinct retained rows. Both dimensions must be positive. The square overload delegates. |
| `matrix(int,int,double)`, `matrix(int,double)` | Fill the original selected rows and preserve pre-decrement evaluation. The square overload delegates. |
| `matrix(double[][])` | Copies the observed rectangle into independent rows, with original checked indexing on ragged inputs. |
| `matrix(double[])` | Copies the original vector elements into a fresh one-column array. |
| `vector(int)` | Creates the original zero-filled vector and propagates negative-length failure. |
| `vector(double[])` | Clones storage with independent identity and original double values, including signed zero. |
| `matrixIdentity(int)` | Sets the diagonal of the newly allocated square. |
| `nbRows(double[][])`, `nbColumns(double[][])` | Read outer length and first-row length in their original positions. |
| `dimension(double[])`, `isSquare(double[][])` | Report vector length and compare original row and column queries. |
| `transpose(double[][])` | Preserves column-before-row shape evaluation and copies each value into its transposed position. |
| `plus(double[][],double[][])` | Checks original shape compatibility and adds into a fresh copy. |
| `plus(double[],double[])`, `minus(double[],double[])` | Check vector length and update a detached clone. |
| `times(double[][],double[][])` | Preserves the original allocated width and loop bounds, including trailing zeros and checked excess-width failure. |
| `times(double[][],double[])` | Checks the original vector and matrix dimensions and accumulates into a fresh vector. |
| `decomposeCholesky(double[][])` | Preserves writes through the selected lower-triangular row alias and the original positivity check. |
| `determinantCholesky(double[][])` | Checks square input and multiplies the original diagonal in source order. |
| `inverseCholesky(double[][])` and `lowerTriangularInverse(double[][])` | Allocate detached outputs and preserve the original square and full-rank checks. |
| `toString(double[][])`, `toString(double[])` | Preserve the source's spacing, line breaks, and numeric text. |

The translated caller now formats retained primitive rows through the
stock Arrays.deepToString selection. It copies each row handle before
rendering and preserves null rows and ragged lengths. A null outer
array returns its Java literal. A non-null empty matrix returns a
fresh String. Shallow float and double array text uses the existing
Java numeric formatters.

Both the direct observer and the co-translated Java caller matched
42 Java 17 rows with empty stderr at
`796895ac2aef1ac4ecf8cb82868fd5c0a96e49f3063cd17e6ce854e3c82f7597`.
The two JTS Matrix preservation runs matched 22 earlier rows.

The CLI and regular library have SHA-256 digests
`5f6f924d213a39d9336908d3516ecd981f21122feccd5a4513c49cef45c056d4` and
`dd148abebef1609553c3d819b1b4f4b9c76c9df0c4dac8f4e60b9f60fbc7b643`.
The focused checks cover null, empty and jagged array text, repeated
row identity, and primitive floating-point text.

## JTS CollectionUtil

The packet is `jts-collection-util` from LocationTech JTS at Git commit
`a92aff4e7f54ea4398e55f80faf8d5ecebee4bea`. The sole UTF-8 production file is
`modules/core/src/main/java/org/locationtech/jts/util/CollectionUtil.java`
with SHA-256 `de4822f77f9ec4e61a0fe803cb647ddb9c4bbaf8e75bda317d1fb9707d806e8e`.
The independent Java 17 census has six written declarations and one
javac-derived default constructor.

| Original declaration | Native disposition |
| --- | --- |
| `CollectionUtil` | Concrete source class carrying the three original static methods. |
| `CollectionUtil.Function` | Native source-interface reference with a checked erased Object invocation. |
| `Function.execute(Object)` | Carries a nullable Java reference into and out of the callback and propagates the original thrown reference. |
| `transform(Collection, Function)` | Visits the original collection using a checked live cursor and appends each callback result, including null, to a fresh mutable list. |
| `apply(Collection, Function)` | Invokes the callback in cursor order and discards its successful results. |
| `select(Collection, Function)` | Uses Boolean value equality on the nullable callback result and appends the original item through the same reference header when selected. |
| Javac-derived `CollectionUtil()` | Ordinary Native construction for the empty source class. |

The predecessor inferred an unbound `T` for raw `Iterator.next()` in two nested
callback calls. Java 17 selects the bootstrap method's erased `Object` return.
The initial diagnostic Rust also assigned a cursor over canonical nullable
objects to a legacy boxed cursor and unwrapped null elements. The repair
preserves the selected owner's erased logical return separately from the live
cursor's qualified physical child. It carries that same header through the
source interface invocation and retains the identity of the newly allocated
raw result list. The original loop bodies control the order of iteration,
callback checks, Boolean comparison and appending.

An external caller must supply a translated source callback or a Native
implementation of the generated interface. A custom collection can participate
through a represented Native collection or an available compiled provider.
Arbitrary untranslated Java implementations supplied after translation provide
no executable Native callback or cursor operations.

The exact generated crate compiled through the frozen normal Native producer.
Its direct Rust integration caller matched ten Java 17 rows with empty stderr
and SHA-256 `3202a5d5c0e883d1dc886c7090cca651cc2a3ee3862049b06415402a3b6298c5`. A smaller translated
Java caller matched three more rows covering source lambda construction,
nullable results and captured exception identity with SHA-256
`39b044c1208098fe86ee5877a95af42da777c507dc16d4acc8b06c833c87a944`. The focused tests retain
raw versus typed overloads, and verify cursor failure before a null callback
check. Prior HTSJDK Iterables, PeekIterator, IterableOnceIterator and
ValidationUtils cases replayed a total of 46 rows from the same frozen pair.

The larger supplemental caller also exercised generic varargs and unrelated
Object conversion helpers outside this original packet. Those caller paths
remain excluded from the three-row translated witness. The exact observer
checks Boolean selection against null, Boolean true and the string `"true"`.
The frozen normal CLI and regular library have SHA-256 digests
`719a64fdf6acd1dadd0dcc27cabaa5455ccb480a6d2cf4c2e38054ee42757951` and
`b864f66550013be4aa4eb05268916dc6e7919b016f5917d6fc545b7ea6713e66`.

## GATK UniqueIDWrapper

The packet is `gatk-unique-id-wrapper` from the Broad Institute GATK at Git
commit `f0941754d12d5ed3e91eba449753fb0ad3b54bba`. The sole UTF-8 production file is
`src/main/java/org/broadinstitute/hellbender/utils/UniqueIDWrapper.java`
with SHA-256 `6dec7cec56e14ff9f91fbcc5f218b04a76d06b29fe4cedd0ec74487aaa9e5b91`.
The Java 17 census has seven written declarations and no derived member.

| Original declaration | Native disposition |
| --- | --- |
| `UniqueIDWrapper<A>` | Represents the same original class and one shared counter across generic instantiations. |
| `counter` | The initialized atomic counter retains one allocation across static reads and Native threads. |
| `id` | Immutable ID assigned the pre-increment value from the original counter operation. |
| `wrapped` | Final nullable generic reference slot preserving the identity of the input. |
| `UniqueIDWrapper(A)` | Allocates one ID before storing the original nullable payload. |
| `getId()` | Reads the existing instance ID without incrementing. |
| `getWrapped()` | Borrows the stored nullable reference without requiring the payload to implement Rust `Clone`. |

The predecessor compiled the exact source but returned ID zero for every
allocation in the observed serial and concurrent calls. The generated static
accessor copied a facade handle whose `Clone` duplicated the number. The
shared native AtomicLong storage retains the allocation across those reads
and performs one sequentially consistent fetch-add per constructor. The
increment and addition methods retain Java's signed wrapping and their
individual pre-operation or post-operation return values. The native facade
uses allocation identity for reference equality and hashing.

The original generic binder and final field assignment furnish the nullable
constructor boundary. The source descriptor still erases `A` to `Object`.
The borrowed getter's return shape controls the required Rust bounds, while
owned return copies can still require `Clone`. The Java oracle verifies
nullable and aliased values and that constructors on two workers consume the
same 32-element sequence. The Native observer uses Rust threads and invokes
the emitted constructor on each worker. The original source documents the
counter's process-local scope, which supplies the same deployment assumption
for the translated class.

The exact generated crate compiled through the frozen normal Native producer.
Its direct Rust integration caller matched five Java 17 rows with empty stderr
and SHA-256 `0018f6b7a5fc235ac971b4b95f28a4778e2bbc9573e9b1584eef93eb8e24a51f`. A co-translated Java
caller matched three more rows with SHA-256
`2ae4d00940d7369c7de205fd66c9a8bbba740664611a7a5bdb1bf037677aea4f`. Focused execution covers
aliasing, wraparound and 1,024 concurrent fetch-add operations, with
existing owned generic reads preserved. HTSJDK PeekIterator and
IterableOnceIterator replayed 11 rows through the same frozen pair.

The frozen normal CLI and regular library have SHA-256 digests
`3272cfe717e2fff72dbc77a551950facb1eceef779c3ab452a66858e3b343c2e` and
`074c7e9c628991a465c5fe41cf9e630129526d93d1d4a31eed7a4f82f3fcae4f`.

## JTS MathUtil

The packet is `jts-math-util` from LocationTech JTS at Git commit
`a92aff4e7f54ea4398e55f80faf8d5ecebee4bea`. The UTF-8 production file is
`modules/core/src/main/java/org/locationtech/jts/math/MathUtil.java`, with SHA-256
`ec35fb95b9d61b61c5999d3f0d236490118faadbea1d269be20648ab60a8e539`.
The original Java 17 census has 17 written declarations and one implicit
default constructor.

| Original declarations | Native disposition |
| --- | --- |
| `MathUtil` and its implicit constructor | Emits the source class and default constructor with class initialization. |
| `LOG_10`, `PHI_INV` | Computes each initializer through the existing Native math calls. |
| `clamp(double,double,double)`, `clamp(int,int,int)`, `clampMax(int,int)` | Preserves the declared overloads and original boundary comparisons. |
| `ceil(int,int)`, `wrap(int,int)` | Keeps Java division, remainder and wrapping integer arithmetic. |
| `hypot(double,double)`, `average(double,double)` | Evaluates the original floating expressions in source order. |
| `log10(double)` | Retains the original natural-log path and infinity guard. |
| `max(double,double,double)`, `max(double,double,double,double)`, `min(double,double,double,double)` | Keeps the source comparison and update sequences. |
| `quasirandom(double)`, `quasirandom(double,double)` | Retains the default increment and the source wrap condition. |
| `shuffle(int)` | Keeps the fixed-seed Java Random sequence and the original array swaps. |

The predecessor compiled the packet and matched six observation rows
before its `Double.isInfinite` fallback reached an unimplemented stub.
A guarded copy of the exact output matched all 15 rows after a one-call
rewrite at the original `double` operand. The translator gives stock
`Float` and `Double` finite and infinite predicates a shared Native call
plan. The formal primitive type controls widening and checked unboxing,
and source or provider declarations retain their selected backend.

The exact generated crate and the co-translated Java caller each matched
15 independently compiled Java 17 rows with empty stderr and SHA-256
`bb812a97e0ad35b698c755caf685ff993725fe5173119ce0d5c7be9133150da4`. The focused Native regression
checks both primitive widths, widening, nullable boxed unboxing, and a
source class that has a method with the same name as a JDK predicate.
The existing floating wrapper constants test also passed. A standalone
Math method-reference fixture reports an overload-resolution diagnostic on
both the predecessor and the candidate. That fixture exercises floor,
ceil, square root, maximum, and power references.
The Jahmm Gaussian and log-normal packets replayed 32 rows through the
same frozen producer.

The frozen normal CLI and regular library have SHA-256 digests
`e46f629ec313107d6b1bb62c4054c8cec104bd051a4727920ab8f14e282773fd` and
`975d9929657ba7599887ccb64f3d357ac8bc065961dc18660d78bb900756d0b1`.

## Picard AtomicIterator

The packet is `picard-atomic-iterator` from Picard at Git commit
`dc7f254babaa6ebed1c1e57169465fa119c51b07`. The two UTF-8 production files
are `src/main/java/picard/util/AtomicIterator.java` with SHA-256
`6a3280f8cd0c00d0db089161c5923414140f407ba4a9c041e0e66d9ff0eb52a0`
and `src/main/java/picard/util/Iterators.java` with SHA-256
`70d07873d390f7c76e37351a942f3e56a9d385a8eb81e40ee51df3aba876fa37`.
The original Java 17 census has five written declarations and the implicit
`Iterators()` constructor.

| Original declarations | Native disposition |
| --- | --- |
| `AtomicIterator<T>` | The source interface exposes a checked callable result and retains callback identity across owning copies. |
| `AtomicIterator.next()` | Holds the original monitor across the checked availability test and conditional advance. A consumed null and exhaustion both produce an empty Optional. |
| `Iterators`, implicit `Iterators()` | Emits the source utility owner and its Java default constructor. |
| `atomicIteratorOf(Iterable<E>)` | Checks the Iterable receiver, evaluates its iterator provider once and retains the returned cursor, including null. |
| `atomicIteratorOf(Iterator<E>)` | Retains the nullable original cursor and allocates one reentrant monitor per returned callback. |

The predecessor discarded the synchronized body during parsing and emitted a
Rust compile error. Its eager factory also unwrapped a null cursor one call
too soon. The checked protocol keeps the mutable cursor state behind its
owning alias, makes cursor failure separate from an empty Optional, and
releases the monitor on every exit. Plain Object values keep an
allocation-local monitor initialized on first use and expose the Rust value
entry used by the JTS CollectionUtil observer. A guarded diagnostic copy
with the minimal checked body matched both original Java witnesses before
verification of the translator-generated program.

Native Rust callers can choose the generated synchronized entry points with
a transferable cursor provider. Those providers hold shared checked
operations and preserve cursor state across caller threads. Source Java
factory calls keep the existing local cursor contract when their provider
supplies a local cursor. Automatic synchronized storage for other compiled
source cursor providers requires a transfer proof at their original
allocation. Arbitrary untranslated Java provider classes require their
executable implementation to be translated in advance or supplied as
checked Native operations.

The frozen native crate matched seven exact Java 17 rows with empty stderr
and SHA-256 `32c7e2911ec5e3de7f126380b70d85a9b24d4515deaa155a76ef8af6d749b9f1`. The observer uses
two Rust workers with the same returned callback. Both workers together
consume each of the 48 original values once. The additional Java witness
matched six rows with SHA-256 `192b50a341328f855452e2290a61cf3710c535bb1bcb833560817d6dcdaf6dae`,
including eager initialization, deferred null failure, original exception
identity, and continuation on another worker after the checked exception.
Focused execution verifies reentrancy, labeled continue and break, and
existing monitor wait behavior. HTSJDK Iterables, PeekIterator, and
IterableOnceIterator matched 15 replay rows through the authenticated
iterator build. The final producer adds the plain Object value entry
and matched 15 more rows in JTS ItemBoundable and JTS CollectionUtil.

The frozen normal CLI and regular library have SHA-256 digests
`b9f1d1689500838907a2f67a5ae85d33127527af0b8305c91443550145cde83f` and
`2a8dc13e71e9efbf71b3e0a4dc91e393237549e6185248cefcc3f503e6c02fe8`.

## JTS DD

The packet is `jts-double-double`, pinned to LocationTech JTS Git commit
`a92aff4e7f54ea4398e55f80faf8d5ecebee4bea`. Its UTF-8 production file is
`modules/core/src/main/java/org/locationtech/jts/math/DD.java` with SHA-256
`a15fa71307698779201e31e3397ceb79157a56d3b6418de8e747884d3e3d7ee1`.
The original Java 17 census has one type, 14 fields, five constructors
and 69 methods, totaling 89 written declarations.

| Original declarations | Native disposition |
| --- | --- |
| `DD` | Retained source reference carrying two words and the original source class metadata. |
| `PI`, `TWO_PI`, `PI_2`, `E`, `NaN`, `TEN`, `ONE` | Class initialization computes and retains the original shared references. |
| `EPS`, `SPLIT`, `MAX_PRINT_DIGITS`, `SCI_NOT_EXPONENT_CHAR`, `SCI_NOT_ZERO` | Emits the source scalar and String constants. |
| `hi`, `lo` | Carries the mutable high and low words on the same owning allocation. |
| `DD()`, `DD(double)`, `DD(double,double)`, `DD(DD)`, `DD(String)` | Constructs fresh instances with source initialization, copy and parser behavior. |
| `createNaN()`, `valueOf(String)`, `valueOf(double)`, `copy(DD)`, `clone()` | Keeps fresh results, typed source cloning and owning reference identity. |
| `init(double)`, `init(double,double)`, `init(DD)`, `setValue(DD)`, `setValue(double)` | Stores the source words in order and returns the original receiver where declared. |
| `add(DD)`, `add(double)`, `selfAdd(DD)`, `selfAdd(double)`, `selfAdd(double,double)` | Keeps the compensated sums and the source choice of new or retained receiver. |
| `subtract(DD)`, `subtract(double)`, `selfSubtract(DD)`, `selfSubtract(double)`, `negate()` | Retains the source subtraction and sign changes in their declared order. |
| `multiply(DD)`, `multiply(double)`, `selfMultiply(DD)`, `selfMultiply(double)`, `selfMultiply(double,double)` | Preserves the split-word arithmetic and same-object operand reads. |
| `divide(DD)`, `divide(double)`, `selfDivide(DD)`, `selfDivide(double)`, `selfDivide(double,double)`, `reciprocal()` | Keeps compensated division and the original conditional paths. |
| `floor()`, `ceil()`, `signum()`, `rint()`, `trunc()`, `abs()` | Retains low-word boundary effects and sign and NaN branches. |
| `sqr()`, `selfSqr()`, `sqr(double)`, `sqrt()`, `sqrt(double)`, `pow(int)` | Runs the source square, root and integer-power sequences. |
| `determinant(double,double,double,double)`, `determinant(DD,DD,DD,DD)` | Executes the compensated determinant overloads. |
| `min(DD)`, `max(DD)`, `gt(DD)`, `ge(DD)`, `lt(DD)`, `le(DD)`, `compareTo(DD)` | Preserves source ordering and input identity on the reference selectors. |
| `doubleValue()`, `intValue()`, `isZero()`, `isNegative()`, `isPositive()`, `isNaN()` | Reads the retained components with Java scalar conversion and predicates. |
| `equals(Object)`, `hashCode()` | Preserves the identity check, numeric equality, and source signed-zero normalization before hashing. |
| `dump()`, `toString()`, `toStandardNotation()`, `toSciNotation()` | Uses the original format selection, including the nullable special-value result. |
| `extractSignificantDigits(boolean,int[])`, `stringOfChar(char,int)`, `getSpecialNumberString()`, `magnitude(double)`, `parse(String)` | Keeps the exponent output array, significant-digit arithmetic, Java UTF-16 operations and checked parser exceptions. |

The predecessor compiled the packet and matched 16 rows before ordinary
decimal formatting reached a premature null unwrap. Both source formatters
receive a nullable String and branch on that value. A two-branch diagnostic
rewrite in guarded copies matched all 21 rows. The translator uses the
selected SOURCE function's owning String result to keep the local nullable
until the original check. The checked magnitude array and the compensated
arithmetic run through the existing Native operations.

The frozen native crate matched all 21 independently compiled Java 17 rows
with empty stderr and SHA-256 `f073aefc1013c1d89be55d4862d2035a18db0b34d63e4485870049fa13fc9026`. The observer
covers same-object multiplication, copy and clone identity, retained class
constants, low-word precision, and exact decimal and parse-error output.
The scoped regression verifies both nullable branches of qualified and
receiverless source calls and checks that each initializer runs once.
A separate conditional fixture reports the same moved-field diagnostic
on the frozen predecessor and the candidate. That fixture exercises a
nullable String field rather than a local initialized by a source call.

The observation exercises the declared typed `compareTo(DD)`. An erased
comparison caller can use the typed Native entry after checking that its
operand retains the original DD allocation.

The frozen normal CLI and regular library have SHA-256 digests
`07df4b3022bc9ca82cfce2b27fe7c28995777d1fedace3258bd23da3d6945b18` and
`a188d2c7c15bef9255b5c57533a7b0e7865475e160136c839ae4d6b3b918997c`.

## HTSJDK ResourceLimitedMap

The packet contains 15 explicit declarations across two files and one
javac-derived anonymous constructor. The frozen predecessor emitted an
unordered hash-map carrier, rejected the anonymous allocation assignment, and
generated two invalid entry traversals. Both functor methods also lacked their
checked result ABI. The guarded copied-output diagnostic matched all 20 Java 17
observations before translator changes began.

| Original declaration | Native disposition |
| --- | --- |
| `ResourceLimitedMap` | Compiled source owner retaining a checked access-order map. |
| `hashTableLoadFactor` | Original float constant, used in both capacity computation and construction. |
| `map` | Private final field storing the checked linked map with nullable key and value slots. |
| `cacheSize` | Final signed integer and eviction threshold. |
| `functor` | Final nullable reference to the original callable provider. The eviction closure retains that provider's reference header. |
| `ResourceLimitedMap(int, ResourceLimitedMapFunctor)` | Evaluates the original prefix, capacity calculation, and three ordered constructor operands, then validates and builds the linked allocation before publishing the field. |
| Anonymous `LinkedHashMap<Key, Value>` | Checked linked allocation with its own map identity and a retaining eviction hook. |
| Derived anonymous constructor | Its exact original allocation receipt binds the unpositioned javac owner, the written bootstrap base with its lexical binders, and the `(IFZ)V` constructor shape. |
| `removeEldestEntry(Map.Entry)` | Uses current size and the owning entry node after insertion. A true result removes the oldest entry. If the callback throws, the just-inserted mapping stays in the map. |
| `get(Key)` | Tests presence, calls the functor on a miss, inserts through the hook, and then performs the access-order lookup. A present null value bypasses the factory. |
| `remove(Key)` | Performs a checked key lookup and removes the selected entry while retaining its nullable return value. |
| `containsKey(Key)` | Performs a checked presence query without touching access order. |
| `finalizeAll()` | Walks live entries in access order and invokes the functor with the original nullable operands. Clears the map only after traversal succeeds. |
| `ResourceLimitedMapFunctor` | Emits the source interface and its Native reference dispatch wrappers. |
| `makeValue(Key)` | Checked callable accepting a nullable key and returning a nullable value. |
| `finalizeValue(Key, Value)` | Checked callable accepting nullable key and value references. |

The allocation proof confirms the override's original bootstrap entry
parameter and inherited size call, the direct final enclosing-field reads,
and the exact source functor method before replacing the anonymous
allocation with a retained hook. This scope covers the packet's original
override. Caller-supplied Java providers need a translated implementation in
the executable source closure. A Native embedding can provide the emitted
functor trait with owning reference semantics and checked exceptions.

The normal CLI and regular library have SHA-256 digests
`037e6a71590a4da4974dafe209f326d18ca7fa505f8b0189851d85bb67b231d1` and
`1947ed022612da9f207bb0c1bf4eddea58c97a1ebcb94807b03e96b3d8075323`. The isolated Native executable matched all 20 rows from two
independently compiled Java 17 runs with empty stderr. Stdout SHA-256
is `e4b4d6cb3cac7c62fa0061f8927c81c4c9d2e0f85dd67c1a8dea2162975ade73`.

A separately compiled three-file observation translates a Java functor
implementation as well. Rust and Java both produced `211`. The two
callback methods forward nullable String arguments through the original
provider identity. The fact-aware bridge recognizes that both String
spellings select the same default Java owner and preserves the settled
checked result and owned or borrowed argument slots.

The checked-map runtime revision matched all 26 JTS ObjectCounter rows across five
observations, plus five HTSJDK ListMap rows and seven Picard GraphComponents
rows. The retained linked-map controls added nine Java 17 observations and
verified that clearing through an alias invalidates an active cursor while a
detached entry retains its original identity. The named LinkedHashMap
override fixture also matched its three Java 17 observations. No earlier
packet uses the specialized source-interface String parameter pattern
changed in the final producer.


## JTS ArrayListVisitor

The two pinned files contain seven explicit Java declarations. The frozen
predecessor retained the list allocation and getter alias, but used
different Object carriers in the implementation and interface forwarding
method. Its generated Rust failed with a type mismatch. A copied-output
diagnostic matched all five Java 17 observations after both calls used
the same nullable owning Object reference and passed it directly to the
raw ArrayList.

| Original declaration | Native disposition |
| --- | --- |
| `ItemVisitor` | Compiled source interface with checked Native forwarding. |
| `ItemVisitor.visitItem(Object)` | Accepts a nullable canonical Java Object header. |
| `ArrayListVisitor` | Compiled provider with one retained mutable ArrayList per instance. |
| `items` | Stores nullable canonical Object headers in raw list storage. |
| `ArrayListVisitor()` | Allocates one fresh list, with its normal indexed and bulk mutation policies. |
| `ArrayListVisitor.visitItem(Object)` | Appends the incoming nullable header through the checked stock list operation. |
| `getItems()` | Returns the same list allocation through an owning reference. |

The signature repair joins the original Object formals, source interface
edge, and selected raw ArrayList add before aligning the callback and its
known providers. The list continues to preserve reference identity for
distinct equal Objects and aliases returned to the caller.

Both Java 17 runs matched the normal Native output byte for byte with empty
stderr. The standalone witness matched five rows, SHA-256
`311dcde4e53abd8bd348ff311dd2ee6741dcd44a0cb69f392daba907281db83f`. The co-translated Java caller matched one row,
SHA-256 `f1616866875960a5e6c048449989170fa01f88f3485c916d9a31427cfdf566fa`, and checked original collector identity
through the interface, a retained list alias, null removal and surviving
item identity. No earlier packet contains the admitted source callback and
raw ArrayList pattern.

The normal CLI and regular library have SHA-256 digests
`e61db95f61cbaf60f8734463e05a96cac4fe2c2cee92041440856bf9ae0d6287` and
`ab0535683471b146dbf58ccaa152e60a4bf7b316ce8eeddbdcb632e41207756a`.

## HTSJDK CollectionUtil

The pinned file contains 23 explicit declarations and three analyzed
implicit constructors. The frozen predecessor emitted Rust with 19
compile errors. A guarded rewrite experiment matched the Java 17
observations after the collection allocations, map subobjects and
callback bridges carried their original reference domains.

| Original declaration | Native disposition |
| --- | --- |
| `CollectionUtil` | Compiled source utility class. |
| Implicit `CollectionUtil()` | Lowered stock Object default construction. |
| `OBJECT_TOSTRING_COMPARATOR` | Checked comparator over nullable canonical Object references, with original virtual stringification and String comparison order. |
| `makeList(T...)` | Fresh ArrayList retaining the nullable element references from the original argument array. |
| `makeSet(T...)` | Fresh checked HashSet with Java hashing, equality and nullable element references. |
| `makeCollection(Iterator<T>)` | Checked cursor traversal into a fresh LinkedList, preserving nulls and element identity. |
| `join(Collection<?>, String)` | Live collection cursor and original StringBuilder length test, with checked Object text. |
| `getSoleElement(Collection<T>)` | Checked size and iterator calls, nullable result and the original format argument order. |
| `partition(Collection<V>, Partitioner<V,K>)` | Checked call to a retained Native provider, followed by insertion in the original MultiMap. |
| `partition(Collection<V>, Function<? super V,? extends K>)` | Checked nullable Function invocation and retained MultiMap projection. |
| `MultiMap<K,V>` | Compiled source owner with a checked original HashMap subobject. |
| Implicit `MultiMap()` | Constructs the stock checked HashMap subobject. |
| `MultiMap.append(K,V)` | Creates an absent bucket and appends the original nullable element. |
| `MultiMap.appendAll(K,Collection<? extends V>)` | One checked virtual bulk-add call on the original bucket. Stock LinkedList retains its source-array-before-write order. |
| `MultiMap.initializeKeyIfUninitialized(K)` | Checked presence query and insertion of a new LinkedList on a miss. |
| `Partitioner<V,K>` | Abstract source contract with an owning Native provider projection. |
| Implicit `Partitioner()` | Abstract base initialization has no instance data or effect beyond stock Object construction. |
| `Partitioner.getPartition(V)` | Checked virtual provider operation over nullable reference input and result. |
| `DefaultingMap<K,V>` | Compiled source owner with checked HashMap storage and erased Object keys. |
| `DefaultingMap.defaultGenerator` | Retains the nullable original Factory reference. |
| `DefaultingMap.injectValueOnDefault` | Preserves the constructor's Boolean injection mode. |
| `DefaultingMap(V)` | Runs the original delegated constructor with a constant nullable result. |
| `DefaultingMap(Factory<V,K>,boolean)` | Initializes the stock map and retains the original provider and injection mode. |
| `DefaultingMap.get(Object)` | Checks presence, invokes the factory on a miss, optionally injects the result and dispatches a hit to stock superclass storage. |
| `DefaultingMap.Factory<V,K>` | Compiled interface with the checked erased-input bridge and owning reference forwarding. |
| `Factory.make(K)` | Uses the concrete provider's key check with nullable input and result. |

The varargs insertion loop reads each array slot just before its insert.
The live HashSet regression mutates the next slot from a key hash callback.
The checked cursor path retains partition elements and bucket aliases.
The observer also verifies comparator null-check order, default-value
identity, present-null suppression and checked rejection of a wrong key
by a concrete String factory bridge.
The constructor resolver retains the original nested Factory declaration
for diamond inference, including when a compiled caller declares another
class with the same simple name.

The Native provider projection takes an original compiled Native operation
and an owning reference. Executing a new Partitioner or Factory supplied
only as arbitrary Java bytecode after translation requires its executable
body. Include that implementation in the Native build or supply a Native
provider with the same checked operation contract.

Both Java 17 runs matched the normal Native output byte for byte with
empty stderr. The exact observer produced 16 rows, SHA-256
`19c8ec8e2938de9cd49adb3847b676a4f315f6087c2fc8e34d22d91eebdab987`. The regular CLI and library have SHA-256 digests
`565d482f965af335f11e71508a92b5a08dad6fdf40eb16aa99b924ab2a387bc8` and
`e4ba7dd07cdbee3e686447a673ccd4f521cd8982beda876e14a142707e6075eb`.

The co-translated Java provider observer matched 2 rows,
SHA-256 `937950ddf2fe62620939e4227a70416b1f51a87ded7e7dd10b2523992280c8c6`, through both the closed Partitioner
hierarchy and the Factory constructor's typed interface bridge.

The earlier packet replays also matched their Java 17 oracles.

- `jts-object-counter` matched 11 rows.
- `htsjdk-validation-utils` matched 26 rows.
- `htsjdk-resource-limited-map` matched 20 rows.
- `htsjdk-list-map` matched 5 rows.
- `picard-graph-components` matched 7 rows.

## HTSJDK LittleEndianInputStream and LittleEndianOutputStream

The two exact files retain all 28 original declarations. There are no
derived Java declarations in this packet.

| Class | Original declarations | Native disposition |
| --- | --- | --- |
| `LittleEndianInputStream` | Type, `buffer`, and constructor | Retains the nullable original input delegate and the shared eight-byte array allocated by the source constructor. |
| | `readByte`, `readShort`, `readInt` | Reads through the original delegate and preserves byte widths and the ordered EOF checks. |
| | `readLong`, `readDouble`, `readFloat`, `readFully` | Keeps the selected buffer across short-read callbacks, dispatches range reads on the current compiled class, and retains Java bit conversions. |
| | `readString` | Uses the sized Native byte sink and the original signed-byte and decoded-string paths. The Java 17 and Native test runs use UTF-8 as the default charset. |
| `LittleEndianOutputStream` | Type, `written`, and constructor | Retains the nullable original output delegate and the original count. |
| | `write(int)`, `write(byte[], int, int)`, `writeBoolean`, `writeByte`, `writeShort`, `writeChar`, `writeInt`, `writeLong`, `writeFloat`, `writeDouble` | Preserves little-endian writes and the original count updates after successful delegate operations. Range writes share the original array header. |
| | `writeBytes`, `writeString`, `getWrittenCount`, `setWrittenCount` | Preserves Java UTF-16 code-unit truncation, the terminator, checked String dereference and the signed count. |

The Native stock filter paths implement checked delegation. The output
filter also implements inherited whole-array writing and close-once behavior
with Java throwable identity and suppression. An InputStream or OutputStream
supplied at deployment needs an already compiled Native provider. Translate
its Java class into the same deployment or supply the corresponding checked
Rust stream adapter.
Java classpath bytecode supplied after translation has no Native body to
dispatch.

Both Java 17 runs matched the normal Native output byte for byte with
empty stderr. The exact observer produced 17 rows, SHA-256
`93690dc5d9c360a04d05c36ae30d31849130c39f12f77cc28ddb47e05f759f55`. The regular CLI and library have SHA-256 digests
`0318bdb1d37fbe50aecd74078451ad4c3e8b473215936fe507c9d15f11389938` and
`390485c613ea2063282994857971a510fdab9d0e6c5ff9821d0e7232b472e74c`.

The co-translated Java provider observer matched 8 rows,
SHA-256 `897e884734d4da71e83323e9457610b590caa9d8e59b410fa60895fef161e457`. It checks four virtual short reads
on a compiled subclass, retention of the exact array on both stream paths,
and close exception identity, suppression and idempotence. It also checks
that a null input buffer fails at the original length access and that both a
null String literal and a nullable producer leave the output and count intact.

The earlier packet replays also matched their Java 17 oracles.

- HTSJDK PositionalOutputStream replay matched 4 rows.
- HTSJDK PositionalOutputStream replay-providers matched 8 rows.

The two stream runtime tests passed with `RUST_MIN_STACK=8388608`.
Those tests used the preceding authenticated build. The final build adds the
zero-argument ByteArrayOutputStream spelling exercised by the compiled-delegate replay.
The separate FileInputStream fixture reproduced the same compile error on the
predecessor and the focused build. Its `DEFAULTS = createDefaults()` initializer
loses the selected factory call and fails to retain the factory map.

## HTSJDK CustomGzipOutputStream

| Original declaration | Native disposition |
| --- | --- |
| `CustomGzipOutputStream` | Compiled source owner with one retained Native gzip base. Its OutputStream view shares the compressor, delegate and lifecycle state. |
| `CustomGzipOutputStream(OutputStream, int, int)` | Checks the destination and buffer, publishes the Java 17 header through the delegate, then applies the source compression level with a checked result. |
| `CustomGzipOutputStream(OutputStream, int)` | Uses the same path with the stock 512-byte buffer. |

The original source has three explicit declarations and no derived Java
declarations. The Native base uses system libz for raw DEFLATE, retains the
buffer across virtual range writes, and emits the CRC and size trailer.
Its Java 17 close path ends the deflater after finish and closes the
delegate only when finish succeeds. Both stock constructors select
delegated flush with no forced codec flush.

The tested bridge supports the compiled source class and a linked Native
OutputStream provider. An OutputStream written in Java can be translated
into the deployment or supplied through the checked Rust adapter. A Java
class supplied as bytecode after translation has no executable Native
write, flush, or close body. The gzip base covers direct compiled owners
whose linked hierarchy uses the stock stream operations. A subclass that
overrides `finish()` needs a Native virtual dispatch path from `close()`
to the compiled override.

Two independent Java 17 runs matched the normal Native output byte for
byte with empty stderr. The exact observer produced 26 rows
with SHA-256 `3203d95e7094a0d1fec7ac233b8ea219933f7f5711015047896516938e09badc`.
The normal CLI and regular library have SHA-256 digests
`659d45ea9aaae207c6ca902689120af6b883aa59d4c94e75a7dac93718f7c50e` and
`ec3dc5905cf55b770c8fedce75ef27388bdf0d5ffec77aea068ab15c9c71b4ff`.

The co-translated sink matched 7 rows with SHA-256
`4fe197a204e08894ef31ef0c8ef6e1c69b6a8c0d75bf4946a7c92f33f7dcdde9`.
It checks the exact header byte, retained buffer identity across range calls,
separate trailer writes, original exceptions from early and final finish
writes, and retry after a failed delegate close. Both gzip executables link
system libz. The 17-row LittleEndian replay and the 8-row PositionalOutputStream
compiled-delegate replay also matched, and their executables require no libz.
