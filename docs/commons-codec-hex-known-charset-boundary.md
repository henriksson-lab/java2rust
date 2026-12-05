# Known compiled Charset boundary, 2026-12-05

Native support for directly constructed SOURCE Charset subclasses is not yet
proved. This is a reachable Hex input boundary, not arbitrary future provider
loading: Hex(Charset) retains the object and its encode/decode methods consume it.
The current native value is a Copy pooled builtin descriptor; String conversion
selects a native profile by name. No retained SOURCE owner/factory callbacks or
Charset external-super carrier exists. These are implementation gaps requiring a
representation change, not reasons to call the feature inherently untranslatable.

## Authenticated original-Java preparation

Reusable thin caller: `scripts/corpus-observers/CodecHexKnownCharsetOracle.java`,
SHA256 `dabd2fedf1c36cfce88e5ac77a7ba22e5299ff8607255f34a881d90348947ff4`.
It constructs a known compiled Charset subclass with `super("UTF-8", null)`;
both factories increment counters and throw the same Error sentinel. No encoder,
decoder or Hex production algorithm is substituted by this caller.

Original JDK19 run:
`/tmp/codec-hex-known-charset-preparation-20261205-r2/RESULT.json`, SHA256
`af28b05d7754ef8b03e3c33d8faf59a59122378503261b756e48aea8e66de38b`.
Original classes come from the authenticated R9 baseline; actual classpath bytes
were checked before and after. Source and census hashes, commands and output
hashes are retained. The renamed reusable caller exactly reproduces the initial
scratch caller's output. **This is original Java only, not native translation or
parity, and the caller is not registered as a passing native test.**

```text
identity=true
empty-decode=0,0
empty-encode=signal,1
byte-and-string-encode=signal,4
byte-decode=signal,1
buffer-decode=signal,2,2
buffer-encode=signal,5,1
```

Hex retains the exact custom object even though its canonical name is UTF-8.
Builtin JDK String fast paths test object identity; canonical-name substitution
would incorrectly skip custom factories. Empty decoding skips the decoder
factory, while empty encoding still invokes the encoder. On failure, ByteBuffer
input has already been consumed. The caller asserts exact Error identity.

Reproduce using the existing baseline's original classes:

```sh
JDK=/usr/lib/jvm/java-19-openjdk-amd64
BASE=/big/temp/java2rust-codec-hex-getter-super-baseline-20261205-r9
PROBE=/tmp/codec-hex-known-charset-replay
mkdir -p "$PROBE/classes"
"$JDK/bin/javac" -encoding UTF-8 -cp "$BASE/java-classes" -d "$PROBE/classes" scripts/corpus-observers/CodecHexKnownCharsetOracle.java
"$JDK/bin/java" -cp "$PROBE/classes:$BASE/java-classes" CodecHexKnownCharsetOracle
```

## Next native entry gate and whole-path plan

First pin this actual packet and establish current generation/admission behavior;
no native refusal, wrong-output execution or feasibility result is claimed yet.
Diagnose the first boundary before repairs and inspect generated failures once
available. Keep every SOURCE declaration, including contains and both factories.

Concrete protected base constructor is `(String,String[])V`; abstract operations
are contains(Charset), newEncoder() and newDecoder(). Newly introduced concrete
factory return erasures are java.nio.charset.CharsetEncoder and CharsetDecoder.
There are no lexical method/class type variables and no successful factory-return
value operands in this caller: both factories unconditionally throw. Their declared
return types still require census and admission. Before any owned observation
profile widening, census the complete actual packet and return operands, then run
authenticated protocol-only preparation. No widening has been performed here.

A correct native rewrite needs a builtin/SOURCE Charset reference carrier, genuine
base-constructor state, retained canonical SOURCE owner and checked factory
endpoints. String consumers must select builtin identity fast paths or invoke the
actual SOURCE factory before encoding/decoding, preserving null and empty ordering,
Error identity and buffer state. SOURCE casts/fields/arguments/returns and runtime
metadata must carry the same header; changing only the consumer or inserting a
name table does not supply executable dispatch. Successful custom coders additionally
need encoder/decoder state and loop protocols. Do not silently use the builtin
UTF-8 algorithm just because a custom object has that name.

Known compiled callbacks are native implementation work. Executing a new provider
whose Java implementation is supplied only after translation is a separate open
world capability with absent executable input. Neither boundary authorizes a JVM,
JNI, Java subprocess, fake original exception, successful no-op or placeholder.
Finite builtin profile evidence cannot certify this directly constructed subclass.

The completed getter/super batch and finite V5 parity are preserved in
`commons-codec-hex-getter-super-checkpoint.md`; whole-Hex completion remains open.
