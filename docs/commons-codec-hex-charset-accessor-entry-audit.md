# Known SOURCE Charset accessor entry audit, 2026-12-06

Latest consumer-protocol foundation and current verification are recorded in
`commons-codec-hex-charset-deferred-checkpoint.txt`. SOURCE ownership and coder
execution remain unfinished.

The checked accessor/text batch is now verified; see
`commons-codec-hex-charset-text-checkpoint.txt` for current results and remaining
limits. The entry failures below are preserved historical diagnostic evidence.

Hex remains incomplete. The verified construction/state foundation is committed
as `5f918cc`; this audit establishes the next failing boundary, not a native
translation or parity pass. No production Java or generated algorithm changed.
XXHash32 remains the user's selected next corpus; the service still holds the
unfinished Hex objective. See `commons-codec-xxhash32-delivery-goal.md`.

## Reproducer and actual baseline

Reusable thin diagnostic: `scripts/corpus-observers/CharsetAccessorProbe.java`,
SHA256 `f896f3a40d770486663fab7b4df148ed66cab9c112212b85ba658f5b0596fe41`.
It constructs a concrete known subclass with a fresh noninterned name, then
checks name/toString String identity through typed, implicit, this and super
calls, plus effectful and nullable receivers. Required abstract factories throw
test-only sentinels and are never called; they supply no replacement algorithm.

Fresh entry evidence is `.tmp/codec-charset-accessor-entry-20261206/RESULT.json`,
SHA256 `682e77aabb5eae4a03e20a00a9051898615b4ac81b0445f5e77bea63c64bd225`.
Original JDK19 javac succeeds and Java prints `0`. Normal owned translation
finishes with process exit 0 but `status.tsv` reports **15 diagnostics and four
invalid patterns**. Process success is not translation success. The generated
packet was not compiled or executed; there is no native parity claim.

Exact producer:
`/big/temp/codec-charset-exception-native-build-20261206-r5/target/debug/new-java2rust`,
SHA256 `1f717bbc0256eea91c084cde4e5ac9bb9ca1b34c970027268c1b46973625c89f`,
verified before and after generation. The original source SHA matches the saved
reusable diagnostic. The entry command used `translate-batch --primary sources
--out-dir translation --jobs 1` from that scratch root, with
`JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK=/usr/lib/jvm/java-19-openjdk-amd64`, a fresh
`JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE` and `RUST_MIN_STACK=8388608`.
No observation-profile widening or producer rebuild occurred.

Actual generated owner is `CharsetAccessorProbe_Probe`, in
`translation/generated/00001_CharsetAccessorProbe.rs` under the entry root.
Locate this owner before selecting methods:

- `own_name` (line 32347), `this_name` (32355) and `typed_name` (32433) call a
  missing SOURCE `name()` and try to recover a String from an Object downcast.
- `super_name` (32363) and `super_text` (32387) emit an unsupported standalone
  Java super expression, despite the final native methods having concrete bodies.
- `own_text` (32371), `this_text` (32379) and `typed_text` (32437) select generic
  Object/display paths. The owning display impl at 32415 formats `Class@hash`.

JDK19 `javap -p -s -c java.nio.charset.Charset` independently shows public final
`name()` and `toString()`, both `()Ljava/lang/String;`: name returns the retained
field, and toString calls name. The existing base-state `.name()` clones the
retained JavaString header, the correct operation. Rebuilding UTF16 content,
interning the result or recognizing a builtin codec by name loses identity.
The CLI does not persist raw METHOD observation output in this entry workspace;
this evidence does not claim a saved selected-site METHOD receipt.

## Whole-path rewrite and boundaries

The framework can express this text repair without redesigning ordinary
Charset references. It is a cross-function contract batch, not a facade spelling
fix. Three independent reviews identified these joins:

1. Select the exact original native final operation: CLASS origin, java.base,
   binary owner java.nio.charset.Charset, public/final/nonstatic method,
   exact String descriptors, zero operands and current backend member contract.
   Join the actual call to the current emitting executable through
   `constructor_body_scope(...).method_selection(lexical_owner, expr)`.
   A copied origin in a different method or edited body grants nothing.
2. Separately require the current SOURCE declaration, certified NativeCharsetBase
   field witness and actual emitted payload projection. Complete the receiver
   once, perform its nullable check, read the correct local/sync payload and
   clone its String header before ending the borrow. A closed hierarchy enum
   must use its real projection, not an assumed `__java_super` field.
3. Publish the nonnull owned String result consistently in raw expression,
   expression-to-slot and physical-result shape paths. Follow the established
   checked Throwable text joins; preserve implicit/this/super distinctions.
4. Share one certified inherited-text operation across SOURCE inherent fallback,
   raw Display, owning `source_java_display_impl_item_for_type`, and
   `source_default_object_string_receiver_shape`. It must precede generic
   Object-hash formatting. Display alone does not fix owning Java text.
5. Ordinary SOURCE erased text already downcasts through
   `JavaArraysDeepToStringElement::java_object_display_result` in stdlib support.
   Preserve that owner/header route for String.valueOf(Object) and append.
   Producer-interface exports have an additional
   `lower_source_producer_object_factory::checked_string_body` gate. Sequence
   and Appendable SOURCE providers also contain default Class@hash branches;
   they must consume the same inherited operation when eligible. Keep actual
   factory/header/inventory publication checks; layout is not export authority.

Do not widen `embedded_external_super_name_for_type` to treat this embedded
state as an ordinary Charset reference. Do not select by Rust `to_string`
spelling: a distinct Java `to_string()` method must remain independent.

## Adjacent semantic gap before broad export

The generated Rc<Probe> JavaMapKey, JavaObjectEquals and JavaHashCode bodies
(entry lines 32401, 32407, 32411) use pointer identity. JDK19 final Charset
hashCode is name.hashCode; final equals checks instanceof Charset and compares
canonical name content. This is a verified generated-body conflict against
bytecode, **not an executed native failure**: the diagnostic does not exercise
those methods and its packet does not compile. Canonical equals/hash factories
have stronger original-operation receipts and may refuse those native inherited
slots; do not describe them all as granting identity semantics.

Broad owning Object/Charset export must preserve final equals/hash together,
including two distinct SOURCE objects with equal names, different name case,
null/unrelated operands and mixed builtin/SOURCE objects. Java reference `==`
must remain allocation identity. An availability-only SOURCE hash check is not
proof of inherited Object semantics. Do not enable a complete Object capability
solely to make text pass while retaining wrong equals/hash implementations.

Regression coverage for the batch must include direct accessor paths above,
borrowed and nullable/effectful receivers, initializer reads after super,
the distinct Java `to_string()` collision, erased/producer/interface text paths,
and stale body/ancestry/backend/foreign same-leaf/closed-carrier negatives.

Ordinary owning Charset locals/arguments/returns, SOURCE factories and successful
coder state remain the separate representation redesign in the previous
checkpoint. This audit grants neither builtin-name substitution nor arbitrary
future untranslated provider execution. Keep rejected declarations in the audit.

## Repeatable original-only preparation

```
python3 scripts/prepare-charset-state-original.py --probe accessor \
  --jdk-home /usr/lib/jvm/java-19-openjdk-amd64 --out /tmp/FRESH-accessor
```

This guards source/tool/JDK bytes and compiled class census, runs the unchanged
diagnostic and saves bytecode evidence and reaped child receipts. It is
explicitly original Java only, not a native acceptance test. Fresh guarded run:
`.tmp/codec-charset-accessor-original-20261206-r1/RESULT.json`.
Receipt SHA256: `9dfac560fb16f3dd475ef20480bcb622fbc2b627ba62d908582f5a67c768d3d0`.
It passes with final guards equal and all started children reaped. The existing
state and constructor preparations also pass unchanged expected observations:
`.tmp/codec-charset-state-original-20261206-accessor-preservation/RESULT.json`
(SHA256 `c3603e4fa1403d88fd791d31f36091255a8f5a3be2db1ccb6c7ac9c698e420be`),
and `.tmp/codec-charset-constructor-original-20261206-accessor-preservation/RESULT.json`
(SHA256 `157c4ac4d50ea5def389e4258c6e46cf04f78fff0c673f52dfba39de7d30e12c`).
Both retain final guards and complete child reaping. These three passes verify
the preparation-tool change only; they do not prove any native repair.
No broad native rebuild is justified before this whole-path batch is implemented.
