# BinaryCodec entry audit

## Scope and source contracts

The new goal covers nine pinned Java files, seven source types and the entire
BinaryCodec algorithm. A fresh generated-code baseline is still required; this
source review is preparation, not successful translation or parity evidence.

The smallest useful risk families are primitive-array erasure, inherited
overloaded interface dispatch, static/fresh allocation identity, native Throwable
integration, and Java byte compound-assignment narrowing. None requires executing
Java supplied after translation.

Concrete source contracts in `binary/BinaryCodec.java`:

* `fromAscii(byte[])` and `fromAscii(char[])` recognize only exact ASCII `1`.
  Other bytes/UTF-16 units contribute zero. Output length is floor(length/8);
  complete groups are consumed from the right, discarding the left prefix.
* Whole byte groups reverse order during encoding/decoding. Compound `byte |= int`
  narrows to byte, retaining the high bit rather than saturating or rejecting it.
* Typed `encode(byte[])` returns byte[], whereas erased `encode(Object)` returns
  char[]. Erased null throws EncoderException; typed null returns a shared empty
  byte array. Erased decode also accepts char[], String and null.
* Null/empty conversions share static empty arrays. Nonempty inputs of length
  one through seven decode to freshly allocated zero-length arrays. Empty String
  construction is also fresh. Identity checks must distinguish these cases.
* Wrong Object kinds throw the original source exception with the original
  message, without invoking user conversions. Inputs remain unmodified.
* Both source exception types retain all four constructors, message/cause
  behavior and inherited inspection/initialization contracts.

The independent Java observer must exercise concrete and all four interface
receiver types, including inherited Object overloads, and package-private
`isEmpty`. Thin callers may format and report results, never replace algorithms.

## Generated-code feasibility gate

Fresh baseline: `/big/temp/java2rust-codec-binary-entry-20261203-r2/RESULT.json`.
It is terminal `FAIL_DIAGNOSTIC_NOT_ACCEPTANCE`, with final guards equal and all
started children reaped. The actual normal producer is
`/big/temp/java2rust-a1094-rng-source-local-native-build-r1/target/debug/new-java2rust`,
SHA-256 `0f3165253e244b97f481b6f5c567d8ff437ddba9e5e07b01190f2571b5f25fa6`.
Authenticated reuse verified unchanged compiled inputs and an exact independently
reviewed uncompiled script/document recipe delta; this is fresh emission, not a
new compiler build. Actual inputs are nine production files and one observer.

Original javac and independent declaration census passed: seven production types,
13 fields, eight explicit constructors and 15 methods, plus the implicit
BinaryCodec constructor. Generation/parse/unsupported/stub-constant counts are
zero. The generated closure fails compilation with 14 errors, in two invalid
pattern files. Raw runtime counters are diagnostic and remain unaudited.

An independent JDK19 run of the observer recorded 6,600 rows, exit zero, with
class/source bookends equal. Output SHA-256:
`82081bf7131edbe5754aae33e75b686c0cb22f09a5d2f00e019ce3fe039d266a`.
This establishes an original oracle, not native parity. Observer source SHA-256:
`5231e95960bd13a22d894bc0079d0ba98d9ff938bb57813ab447da11b5d45d80`.

Representative actual failures and whole-path plans:

1. Six retained-array placement refusals: four in production erased decode/encode
   and two in observer Object display. The cast path treats a borrowed physical
   `Option<&Arc<Mutex<Vec<T>>>>` destination as a plain allocation. Recover the
   same typed canonical header with `java_erased_array_cast_clone_result`, retain
   an owning temporary, then borrow with `.as_ref()` for the existing static ABI.
   Trace optional-argument shortcuts as well as destination-directed casts;
   merely relaxing a placement guard is insufficient. Preserve null, checked
   array class, original allocation identity and evaluation order. This is a
   cross-function physical ABI contract repair, not array representation redesign.
2. Four missing native `init_cause` calls. Native Throwable cause state conflates
   uninitialized and initialized-null, stores causes by value, and lacks the
   fallible operation. Introduce shared cause initialization state with exact
   constructor-overload birth semantics, retained receiver/cause identity and
   correct validation order. Wire native method facts, receiver/argument/result
   conversion and checked effects together. SOURCE no-arg class tagging and
   inherited Throwable string formatting need regression coverage too. This is
   a bounded runtime/compiler contract change using existing SOURCE owner exports.
3. Two `BinaryCodec::new_0` calls disagree with emitted implicit `new`.
   Audit constructor name selection against the actual owner's constructor set;
   do not add a corpus-specific alias or rewrite callers in generated code.
4. Two inherited Object overload calls select `encode_object`/`decode_object`
   on child interface traits that actually expose `encode`/`decode`. Resolve
   naming from the declaration owning the selected inherited signature, while
   retaining distinct typed overloads and original receiver identity.

Independent reviews found no need for executing untranslated Java or replacing
the BinaryCodec algorithms. The current framework expresses retained arrays,
overloaded traits and native SOURCE exception owners; repairs must connect those
existing contracts. Finish the precise constructor/overload audit before edits.

Observer improvements queued for a later coherent batch: richer deterministic
random inputs, erased-to-erased round trips, canonical empty identity through
Object results, fresh identity for every length one through seven, and complete
explicit-null cause initialization checks. Keep this baseline immutable.

The first attempt (`...-r1`) passed original compilation/census but stopped before
translation because Root had less than the mandatory 2 GiB free reserve. About
1.1 GiB of historical a711 focused `debug/deps` was reversibly moved to `/tmp`
with a symlink preserving original paths. Its documented regular library hash
still matches. The relocation receipt is
`.tmp/codec-binary-entry/cache-relocation.json`; no pinned sources, current
producer or historical receipts were deleted.
