# Hex native invalid-value entry audit, 2026-12-05

This entry-stage audit is historical. The batch now passes all compiler/native
checks, full closure compilation and 15,935-row diagnostic parity. Source-cause
virtual text has an executed failure. See the [current checkpoint](commons-codec-hex-native-value-checkpoint.md).

This audit follows committed ByteBuffer checkpoint e648c6a. Hex remains incomplete.
The prior full closure compiles and V4 matches 12,249 rows, but selected native
invalid Object inputs were not covered. The new batch below is not yet verified.

## Confirmed boundary and smallest correct rewrites

Thin original Java and Rust callers invoke actual pinned Hex Object encode/decode
both concretely and through Encoder/Decoder. The Rust caller uses the unchanged
whole generated Hex closure, not a rewritten Hex algorithm. On authenticated
producer e1c7b75677f074a2f555253c9c3b8497390048ce9a4b2f482b238f3fddec5c37:

| Actual input | Original Java | Native baseline | Required general repair |
|---|---|---|---|
| IllegalArgumentException | Source Codec exception wrapping genuine enhanced CCE | UnknownClassOrigin(java.lang.IllegalArgumentException) | Guarded finite native Throwable origin rows |
| Date | Same wrapper/cause contract | UnknownClassOrigin(java.util.Date) | Origin from current complete native Date provider |
| StandardCharsets.UTF_8 | Same wrapper/cause contract, actual class sun.nio.cs.UTF_8 | Original runtime Class unknown, before cast/type-test completion | Concrete implementation metadata and complete native Charset Object provider |

All twelve native cases reach an explicit native capability failure. No fake Java
CCE, success, placeholder or JVM fallback is accepted. Original Java completes
all twelve observations. Guarded diagnostic evidence is
`/big/temp/java2rust-codec-hex-invalid-native-baseline-20261205-r3/RESULT.json`.
R1/R2 are preserved failed thin-Rust-caller preparations (incorrect use of logical
String's scalar/display API), not translator regressions. R3 uses explicit
get_class/get_name and checked scalar projection of the ASCII diagnostics.

These are finite native runtime/provider gaps. The current framework can express
the correct repair: retain descriptor identity, implement Object equality/hash/text,
register actual class and complete ancestry, and independently select formatting
origin under the native deployment profile. The existing ByteBuffer finite-class
policy is reusable. This is a cross-function provider contract batch, not a new
algorithm framework or an inherently untranslatable Java feature.

## Authenticated original metadata preparation

The exact 173-profile installed registry was independently observed twice under
JDK19.0.2, with Java source, compiled oracle, class files, tools/modules/release,
registry and producer roles guarded. All 173 profiles have distinct actual classes:
63 java.base/bootstrap and 110 jdk.charsets/platform. The same packet observes all
78 names from the existing native Throwable catalogue, Date, and complete ancestry,
interfaces and class-byte hashes (261 class declarations).

Original-only R2 receipt:
`/tmp/codec-native-class-metadata-preparation-20261205-r2/RESULT.json`, SHA256
`f20bcebc5186edeefa01728d8179e4a2d7a2c4c8351dd7504b37e3cffd0c8b69`.
The reusable preparation tool reproduces the observation rows:
`/tmp/codec-native-class-metadata-preparation-20261205-r3-reusable/RESULT.json`,
SHA256 `6736eff3ddbfbd124ec43473ebf758392a3efd9e915eb9fa17549231bdbf498d`.
Promoted data `runtime/java-charset/data/original-classes.tsv` has SHA256
`113762db538c050784a1f1b6adbca5568c6f2059d7750cc7587724df0358d7f8`.
This establishes metadata observations only. It grants no executable loading,
initialization, constructor access, provider dispatch or class absence inference;
it does not widen owned javac observations or prove native translation.

## Implementation and verification state

Pending implementation adds a validated metadata packet with exact registry and
Throwable census, complete ancestry checks and finite module/loader roles. A native
Charset provider uses the actual selected executable ABI, preserves its descriptor
allocation across Object erasure/recovery, compares/hashes canonical names, and
retains the cached name String for Object.toString. Native origin selection consumes
current carrier/provider authority; it never invents module roles from prefixes.
Known compiled provider gaps remain repair work; future untranslated Java SPI code
is outside the previously documented finite native deployment.

V5 adds all-profile Charset Object identity/class/equality/hash/cached-text checks
and concrete/interface wrong-input calls, plus Throwable and Date inputs. Original
Java emits 15,935 rows and preserves every previous V4 row unchanged as an ordered
subsequence. Current V5 observer SHA256:
`77815c63ad311a132fdb8a6b19c2eabce39990d95b38a455d82833b960b2b068`.
This is original-only preparation until authenticated native parity passes.

The first frozen compiler lane is FAIL_PRESERVED (17/19 pass), with equal final
guards and all children reaped. It caught an unsafe raw ParsedSource namespace
assumption and a Date positive test missing the lossless String profile required
by its existing provider. Both have proposed corrections: ambiguous raw leaves
veto native authority; qualified foreign positives require bound/prepared/resolved
source evidence. Native scope checks remain strict. A fresh compiler/producer/native
run is required; no normal producer was built from the failed lane.

## Separate source-Throwable virtual-text work

A thin original caller using both untouched Codec cause-only constructors and a
known source cause overriding toString passes its Java checks. Source-only emission
on the previous frozen producer succeeds and retains the actual source owner and
its override body, but the cause constructor invokes native stored-state text
instead of the override. Evidence and full-path plan:

- `/tmp/codec-cause-override-baseline-20261205-r1/DIRECT-RESULT.json`, SHA256
  `4a5685a4f2e72d3fd50e676644daefd9458601fb62af4540320c410defbc12f6`.
- `/tmp/codec-hex-buffer-original-intrinsics-20261205/THROWABLE-VIRTUAL-TEXT-REPAIR-PLAN.md`,
  SHA256 `e16284f7036bcecf83b7e3a0983b165ee76917abe7c8c5dfab6b9c20b95e7609`.

At this note's creation native compilation/execution remains pending. Predicted
message/counter differences are not reported as observed runtime parity failures.
The repair needs three checked virtual text operations with distinct native/super
fallbacks, exact constructor-signature selection and Result propagation through
super/this/new, constructors, callers and catches. Null text, throwing/reentrant
callbacks and deferred exactly-once effects must be preserved. Native diagnostic
formatters must stay separate. Do not precompute virtual text while converting or
transporting a cause: explicit-message constructors must not invoke toString.

Preserve every declaration, all raw/behavioral gates, accepted-corpus regressions,
and the unrelated unverified array-erasure experiment. Never mark Hex complete
merely because current selected observers pass or to switch the service goal.
