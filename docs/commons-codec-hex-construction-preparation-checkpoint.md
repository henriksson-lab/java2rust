# Charset construction preparation and member-proof uniqueness, 2026-12-06

Follow-up: the [unmodifiable membership checkpoint](commons-codec-hex-unmodifiable-membership-checkpoint.md)
records verified runtime rejection-state/order repairs identified by these original
observations. Its open operation-policy limits remain explicit.

This batch hardens retained CLASS signature transport against identical method or
constructor copies introduced after capture. Qualification now counts current
method/constructor sites across the same declaration tree that consumes the masks.
Only a unique original unit/span/kind may use a retained mask. Owner/header/member
checks and ordinary lexical fallback remain unchanged. The focused negative test
covers both copied methods and copied constructors; existing positive tests cover
unique owners and recursive signature slots. Independent read-only review found
no blocker.

This is not native Charset subclass delivery. The earlier ordinary Hex compilation
and 15,935-row parity evidence belongs to producer c31d8ea... before this hardening;
see commons-codec-hex-charset-effects-checkpoint.md. No new normal producer or
whole-corpus parity is claimed for this batch.

## Focused compiler verification

`/tmp/codec-hex-member-uniqueness-units-20261206-r1/RESULT.json`, SHA256
`d6a9999713f41f1f75de78852a469e802b8476259dabe4fcd4ad01cfa3771913`,
passes `PASS_COMPILER_UNITS_ONLY_NOT_CLI_ACCEPTANCE`: 26 exact tests pass,
zero fail. The host build takes 121.60s and tests 134.47s with actual
`RUST_MIN_STACK=8388608`. Final guards match and all children are reaped.
The host is
`/big/temp/codec-hex-member-uniqueness-build-20261206-r1/target/debug/deps/new_java2rust-affbe52b4ff7c278`,
SHA256 `32a1cda935fdf3d792c11540d453ec016ccea60cb3f75c359e5a329903116bca`.
This verifies the compiler library and focused contracts, not a new normal
producer, native probe or corpus acceptance. No broad corpus run was repeated
for this conservative proof-gate change.

## Repeatable original-JDK constructor contract

Run:

```sh
python3 scripts/prepare-charset-state-original.py --probe constructor \
  --jdk-home /usr/lib/jvm/java-19-openjdk-amd64 --out /tmp/charset-constructor-fresh
```

The default `--probe state` preserves the previous eight-row state probe.
The constructor probe covers 52 original-only rows: literal identity fast paths,
dynamic equal names, invalid canonical names and aliases (including raw UTF-16),
nulls, exact exception messages/causes/name identity, argument evaluation and failed
super-construction timing. Diagnostics encode UTF-16 units instead of depending
on console encoding. Exact messages are pinned JDK19 observations, not universal
Java-language guarantees.

Constructor receipt `/tmp/codec-charset-constructor-preparation-20261206-r2/RESULT.json`,
SHA256 `fa17b0e4e9e7f32e174faa63aabe6ce7d65ecb73578a63e2777fa344fe55e800`,
passes `PASS_ORIGINAL_JAVA_ONLY_NOT_NATIVE`. Its 52-row stdout SHA256 is
`14785958a6f9d23368d78a523628f420bed0a46f47118b09b49284bae690b293`.
Default-state receipt `/tmp/codec-charset-state-preparation-20261206-r2/RESULT.json`,
SHA256 `d0c77913f48ec8b047e32e522ce60bc136b3da6d0015cb70f14a9699415f247e`,
passes its eight original-only rows. Both retain equal final guards and complete
child reaping. The harness guards completed stdout/stderr as well as observer,
script, helper, JDK/tool bytes and exact compiled-class content/census.

Observer SHA256 `2227005ec12d116a061bc1d0ed0b5f39600c85cb30698c058db33a6595252f9f`;
harness SHA256 `27e4517a5ec46b83fd1f288fb5212ade439d1f79516eab2e246cda77f66e3222`.
R1 is retained as a javac fixture failure: outer probe helper names collided with
inherited Charset methods; R2 qualifies those helpers. No production Java changed.

## Implementation consequences

Null constructor names/aliases throw NPE at the original String.length call; registry
lookup's IllegalArgumentException for a null name cannot implement this constructor.
IllegalCharsetNameException retains the same offending String as its charset name
and message, and leaves cause initialization open. Both super arguments evaluate
once in order before validation; invalid base state prevents source field initializer
and constructor-body effects.

All nine alias-set mutation probes throw UOE with null message and null cause,
including no-op mutations and iterator removal before next(). Current native
collection policy checks have non-null diagnostic messages. The membership-filter
helper also lacks an entry unmodifiable check; callers and null/callback ordering
need a whole-path audit before it can implement aliases wrappers. These are native
repair tasks, not inherently unsupported Java semantics. No runtime fix is claimed.

Keep Charset out of the generic embedded-carrier predicate until its conversions
are certified. That predicate also authorizes payload-only source upcasts, which
would lose source identity and factories. A construction batch needs a distinct
physical base schema, actual finite initialization behavior and certified inherited
name/text consumers; source-owning local/synchronized reference carriers and factory
consumers follow. See commons-codec-hex-charset-base-entry-plan.md. Hex remains
incomplete; XXHash32 remains the requested next corpus after clearing the old goal.
