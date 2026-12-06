# Charset base entry after the Number reference repair

The [unmodifiable membership checkpoint](commons-codec-hex-unmodifiable-membership-checkpoint.md)
now verifies the retained alias-wrapper mutation prerequisite and native String
child-copy contracts. Base construction and owning factory dispatch below remain
unimplemented; synchronized runtime preparation is not production admission.

Latest evidence (2026-12-06): see the
[constructor effects checkpoint](commons-codec-hex-charset-effects-checkpoint.md).
The effects-only portion of step 1 now propagates Result consistently. It grants
no constructor execution or access permission; the base-state/readiness and owning
dispatch work below remains necessary. The current known-Charset measurement has
five compile errors, while ordinary Hex compiles and passes 15,935 parity rows.

The framework can express retained Charset state, but it requires a coordinated
base-construction, storage and dispatch batch. Adding Charset to a superclass
whitelist would lose an argument and would not implement the required behavior.
Hex remains incomplete. No native Charset subclass success is claimed here.

Constructor behavior now has a separate 52-row guarded original-only probe,
including exact exception identity/messages and initialization timing. See the
[construction preparation checkpoint](commons-codec-hex-construction-preparation-checkpoint.md).
The probe also identifies native unmodifiable-collection message/filtering repairs
needed before using the existing wrappers for aliases. Keep construction admission
separate from `external_superclass_uses_embedded_carrier`: its current consumers
also advertise and emit payload-only source upcasts, which would discard factories.

## Audited entry boundaries

Current verified ordinary producer is
`/big/temp/codec-hex-number-domain-build-20261206-r4/target/debug/new-java2rust`,
SHA256 `630111d09013588b1416ac2c6b6e1adc097d7eaf9ec2caf52eabbbb4f3d82e83`.
Independent reviewers checked its hash before/after their read-only audits.
The Number repair checkpoint records its eight compiler and six native cases.
It does not prove Charset support or provide a current whole-Hex measurement.

The actual known-Charset compilation failure remains historical evidence from
`/big/temp/codec-hex-known-charset-baseline-20261206-r4`, using the different
`6bd42a...` initialization producer. Its generated owner has no embedded Charset
state. Errors include unsupported super construction and upcast, unproved native
initialization, duplicate to_string and constructor Result disagreement.

Concrete current paths:

- `external_superclass_uses_embedded_carrier` excludes Charset. The modeled
  external-super state helper consumes only the first argument; the actual
  protected constructor has two. Simply admitting its name would discard aliases.
- `constructor_delegation_plan` consequently refuses the protected super call;
  inherited-member planning cannot emit a genuine `__java_super` base.
- Source external-super conversions currently copy the embedded external carrier.
  Copying a profile descriptor cannot export the SOURCE owner, identity or factories.
- InitializationEffects now obtains the correct owned superclass edge, but native
  readiness still refuses Charset. JDK19's initializer is not empty: it constructs
  the standard provider and empty alias array. Finite native readiness needs an
  actual startup contract under the documented provider deployment envelope.
- The emitted inherited-facade surfaces and generic Object text fallback do not
  consume a Charset base-entry receipt; neither may be suppressed by spelling alone.
- `JavaNioCharsetCharset` is a Copy handle to a pooled builtin descriptor, with
  static canonical name and can-encode flag. Original-reference operations assume
  Copy, while String consumers resolve a profile by name. SOURCE objects need
  retained owner/factory contracts instead.
- `java_charset_emission::install_snapshot_support` currently ignores
  constructor/name/aliases-only programs. Support installation must follow the
  selected base operation too, not only conversion/registry/writer use.

## Repeatable original-Java preparation

Run the committed thin caller with authenticated JDK and process receipts:

```sh
python3 scripts/prepare-charset-state-original.py \
  --jdk-home /usr/lib/jvm/java-19-openjdk-amd64 \
  --out /tmp/charset-state-original-fresh
```

Observer `scripts/corpus-observers/CharsetStateOriginalProbe.java` SHA256:
`f4a13db9fd406eb6c412aba769b1af7862b26568d860fb3b95c583e55e2e1c11`.
It invokes original JDK constructor/state operations; its encoder/decoder factories
throw if unexpectedly requested. It implements no replacement encoding algorithm.

Preparation `/tmp/codec-charset-state-preparation-20261206-r1/RESULT.json` passes
`PASS_ORIGINAL_JAVA_ONLY_NOT_NATIVE`, with equal guards and all children reaped.
Receipt SHA256 is `1c61903998ee74df5eadab805dda24dc36cf6cfd303851b1f4b7bf643d46e637`.
The recipe checks exact eight-row output, guards Java source, helper/tool bytes,
JDK modules/release/native libraries and compiled class census/content. It also
retains javap output. It does not emit Rust, grant native body admission or widen
an owned javac observation profile.

Original behavior is now demonstrated rather than inferred from a name table:

- Identity with the three interned names ISO-8859-1, US-ASCII and UTF-8 skips both
  name and alias validation. An equal newly allocated String does not; UTF-16's
  literal does not use this fast path either.
- Otherwise validate the canonical name first, then aliases in index order.
  Null causes NPE; illegal/empty names cause IllegalCharsetNameException. The first
  UTF-16 unit allows ASCII letters/digits; later units also allow `-+:_.`.
- Retain the supplied name String and aliases array. Null aliases become shared
  empty storage. name() and final toString() return that original String header.
- aliases() lazily snapshots the retained array into a case-sensitive unmodifiable
  set and caches its identity. Pre-call mutations appear; later mutations do not.
  Null/invalid entries introduced by mutation are not revalidated. A/a stay distinct.
- equals compares names case-sensitively; hash uses String hash; compareTo ignores
  case. X and x are unequal but compare as zero.

This probe does not establish exact constructor exception messages/causes, all set
mutator paths, races, factory execution or successful coder transport. Those still
need focused coverage in their implementing batches.

## Smallest consumed native batch

1. Select the actual owned protected java.base Charset `<init>(String,String[])V`
   super-chain operation, using the existing constructor publication/selection
   authority. Guard current body/header/census, ancestry, access and backend
   contracts. Share checked effects with lowering so ctor and caller Result ABIs
   agree. A public new-Charset or arity/name match is not this permission.
2. Implement genuine local/synchronized base state: retained JavaString name,
   retained nullable-String array view and optional cached unmodifiable set.
   Existing JavaString uses an immutable Arc header; cloning preserves identity.
   JavaReferenceArrayView and JavaSyncReferenceArrayView can retain actual local
   or synchronized arrays; their short loans must end before conversion/callbacks.
   Existing JavaNativeCollection set and unmodifiable views provide the cache
   machinery, including nullable entries.
3. Emit the real SOURCE base field with a distinct physical base schema, not the
   builtin Charset profile schema. Evaluate arguments once left-to-right, finish
   checked base construction before SOURCE field initializers/body, and carry the
   base through descendants. Implement actual finite native initialization readiness.
4. Install support on the selected constructor/accessor path. Emit certified
   inherited name/final-toString operations and replace only their obsolete facade
   and Object fallbacks. Preserve source class/identity and unrelated overrides.
5. Exercise a genuinely generated typed SOURCE caller immediately: dynamic name
   identity, argument effects, errors, alias-array/cache timing and descendants.
   This consumes the base state rather than leaving unused runtime preparation.

Full Known/Hex delivery additionally needs Clone-only local/synchronized Charset
reference carriers and canonical owner caps. Existing JavaLocalNativeRef projections
from Rc/Arc and JavaSyncNativeRef projections from Arc can retain original owners.
The embedded base must not own that cap, which would form a cycle. Extend the
verified reference-domain/provider planning before allocation; never copy Rc
payloads to Arc, move Java statics to TLS or use unsafe Send as a repair.

Upcasts must remain explicitly unsupported until the owning cap and factory
dispatch are certified; exporting only base data would lose dynamic behavior.
Replace profile-only String consumers with real checked builtin/SOURCE operations.
Keep builtin fast paths identity-based, preserve empty-input/failure ordering and
Error identity, and release payload loans before invoking SOURCE companions.
Successful encoders/decoders need genuine state/loop protocols. Throwing factories
are useful boundary evidence, not permission for placeholder coders or whole-class
completion. Arbitrary future untranslated provider code remains a separate missing
executable-input capability; no JVM fallback is authorized.
