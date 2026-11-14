# Java charset core, S34 snapshots and S36/S37 native integration

This private Rust crate supplies UTF-16-unit/byte snapshot conversion for the
Apache Commons encoding work. The pinned authority is OpenJDK 19.0.2. It retains
all 173 canonical charset names, 790 aliases, default replacements, and encoder
capability flags. All 173 currently have snapshot implementations:

| Family | Profiles | Implementation |
| --- | ---: | --- |
| Single-byte | 104 | Generated complete BMP encoding and byte decoding tables |
| Unicode | 11 | UTF-8, CESU-8, UTF-16/32 endian and BOM protocol drivers |
| Stateless one/two-byte | 27 | Generated encoding tables and decoder token actions |
| HKSCS one/two-byte | 4 | Supplementary code point mappings and decoder tokens |
| JIS0213 one/two-byte | 2 | Supplementary mappings, sequence tokens and combining lookahead |
| EUC variable-width | 7 | Prefix graphs with terminal errors and one-to-four-byte mappings |
| GB18030 | 1 | Independent encoder/decoder ranges and observed suffix/error actions |
| Stateful EBCDIC | 6 | Explicit decoder next modes and encoder shift/replacement rules |
| Japanese ISO-2022 | 5 | Current/saved decoder modes and REPLACE encoder actions |
| Korean/Chinese ISO-2022 | 4 | Full post-token decoder state and encoder designation/line flags |
| ISCII | 1 | Learned byte-context transducer with terminal output |
| Japanese autodetection | 1 | Strict candidate probes, progress and ambiguous-text selection |

`Charset` identifies a codec profile. The translation boundary owns Java object
identity and exception objects. `lookup_units` validates raw UTF-16
names without dropping surrogates. Unknown valid names produce `UnsupportedName`.
`ProfileUnavailable` remains distinct from unsupported-name errors. The two
decoder-only charsets preserve `NoEncoder`, including encoding an empty string.

S36 translator emission uses this package for named and native-constant Charset
overloads of `String.getBytes`. It preserves raw UTF-16, replacement behavior,
fresh byte-array results, and named/null argument errors. Default-only UTF-8
encoding uses the translator's existing UTF-8 kernel without this dependency.
Generated crates receive producer-owned assets through the runtime-bundle export.
S37 adds builtin Charset factories, canonical name/toString results, capability
queries and cached native descriptor identity, separate from codec profile IDs.
The native boundary preserves all 173 provider names and 790 aliases, including
their observed object and canonical-name identities in the pinned JDK workload.
Byte-array String decoding constructors, the remaining Charset API, custom
providers/subclasses, and reader/writer charset behavior remain open.
The incremental `Encoder` session retains surrogate/JIS combining prefixes,
Unicode BOM state and stateful charset shifts across chunk boundaries. It has
replacement semantics and an explicit end-of-input operation. Its 7,697 pinned
original-Java writer observations cover all 173 registered charset names.
The session returns unbuffered byte chunks; it does not implement bounded output
consumption, sink errors, writer buffering or aliases. Reader/writer charset
integration remains open. Neither this session nor snapshot support implements
the NIO encoder/decoder lifecycle, custom error actions or replacement settings.
The separate raw `ReplacementEncoder` exposes bounded `encode_into(input,
output, end)` and retryable `finish_into(output)` operations. `EncodeStep` reports
exact consumed UTF-16 units, produced bytes and Underflow/Overflow. Unlike the
Vec session, a nonfinal trailing high surrogate remains caller-owned and
unconsumed; a JIS combining BMP prefix is consumed into the encoder. The caller
must retain/resubmit the unconsumed suffix, and must not submit nonfinal input
after requesting end. Final input Underflow permits finish; terminal output can
overflow and be retried, and completed finish emits nothing on repetition.

The bounded policy is measured against pinned JDK19 array-backed CharBuffer and
ByteBuffer calls: 136,658 original call observations with 1..8 output space plus
187,403 observations with 0..8 space and exact-fill cases, across all 171
encodable profiles (the other two names preserve NoEncoder). Unicode preambles,
Japanese designations and EBCDIC shifts can commit output before consuming the
character. CN/KR designation, single-shift and payload commit atomically instead.
Exhausted output takes priority over trailing-high underflow for 103 native
single-byte profiles (all single-byte profiles except the distinct US-ASCII
kernel); marked Unicode preambles account for four more initial-overflow cases.
This is native registry profile identity, not a Java source-name fallback. The
nonsurrogate BMP inventory found precisely 21 consumed-but-unemitted prefixes in
each JIS0213 encoder and none in the other encoders.

The UTF-8 byte mapping is a single allocation-free pure-std kernel in the
producer-owned `src/java_text.rs`: `java_utf8_encode_into` returns explicit
consumed/produced/status and retains no input or IO state. Both the raw bounded
UTF-8 profile and the existing Vec `JavaUtf8Encoder` session use this algorithm.
The Vec wrapper still owns its unfinished high surrogate and close state;
the raw kernel leaves nonfinal trailing input caller-owned. Its verified native
maximum is three bytes per UTF-16 input unit. A default writer can use this same
kernel without linking the full charset-profile crate; buffering, errors and
Writer lifecycle still belong to that writer, not the kernel.

These are bounded default-REPLACE codec operations, not an implementation of
arbitrary Java NIO buffers, reset/error-state contracts, custom actions,
replacement settings or Charset providers. No Writer byte/character buffer,
partial sink-error recovery, alias/monitor or source callback capability follows
from this API. In particular a Writer must stop at byte-buffer capacity before
sink failure and must keep ordinary flush distinct from encoder end/finish.

The latest preserved translator remains S24; accepted corpus count remains 2/8.

## Generation and validation

The generators query public JDK charset APIs. They emit observations and mappings;
the Rust drivers interpret those data. Host iconv/ICU converters are not used.

Run from the repository with the pinned `java` and `javac` on PATH:

```sh
CARGO_HOME=/tmp/java2rust-csv-cargo python3 scripts/verify-java-charset-runtime.py \
  --out .tmp/commons-sweep/s34/fresh-runtime-verification \
  --target-dir /tmp/java2rust-charset-runtime-target
```

Choose a fresh output directory. Cargo runs offline using an existing cache.
The runner regenerates and byte-compares every promoted mapping and oracle,
records commands/tool versions/input SHA-256 values, runs all core tests, and
checks that inputs stayed unchanged. Its report lists every pending profile and
explicitly leaves translator/stream verification open.

S34 verification passed at
`.tmp/commons-sweep/s34/runtime-verification/verification.json`: all 173 snapshot
profiles, 32 Rust tests, 138 unchanged input hashes and 202,568,109 digest-sweep
observations. No profile remains pending in this private snapshot core.

The single-byte generator checks all bytes and BMP units and 13,527,720 decoder
byte-pair/mappable-character-pair observations. The double-byte generator checks
every BMP encoding, all supplementary scalars under REPORT, every two-byte
snapshot, and 32,768 longer encoding/decoding contexts per profile. Its inventory
includes x-IBM834's custom encoder, which has a standard DBCS decoder; both sides
are checked through the public APIs. Successful one-byte prefixes must retain
the same first token for every following byte before they receive direct entries.
HKSCS generation also checks every supplementary encoding through both REPORT
and String snapshots, retaining valid mappings independently of decoding.
JIS0213 generation additionally discovers consumed-but-unemitted bases through
the public streaming encoder and queries every UTF-16 successor. The resulting
combined encodings are independent encoder observations, rather than inverses
of decoder mappings. Each profile has 21 such bases and 25 combined encodings.
The EUC generator learns bounded prefix actions and separate end-of-input
actions. It checks 34,353,704 decoder queries and 7,798,784 raw UTF-16/scalar
encoder inputs against String snapshots. Identical nodes share storage; all
seven profiles occupy about 3 MB. Encoder width does not determine decoder
error width: Linux still consumes some rejected three-byte sequences.
GB18030 generation checks 83,287,532 decoder grammar queries and all raw BMP/
supplementary encoder inputs. Its 209 decoder ranges and 207 independently
queried encoder ranges preserve preferred encodings. Data occupies about 801 KB.
EBCDIC generation checks 396,288 decoder mode/token observations and 13,369,344
two-mode encoder observations, including all BMP units and supplementary pairs.
Decoder next modes are probed after success and errors. Independent String checks
verify raw replacement in double-byte mode, shifts, final shift-in, all BMP
contexts, byte pairs in both modes and longer compositions. Data is about 2.2 MB.
Japanese ISO-2022 generation checks 854,979 decoder token/escape observations and
26,019,170 encoder mode/policy observations. It validates all current/saved mode
combinations, escape aliases, independent preferences and REPLACE transitions.
Interned escape nodes and encoder rows occupy about 3.9 MB across five profiles.
Korean/Chinese ISO-2022 generation checks 35,804,690 decoder state/token observations
and 3,342,336 encoder inputs, then verifies designation/shift/line contexts. Data
is about 5.8 MB. Decoder actions retain post-error state even when errors report
no consumed input. ISO-2022-CN supports decoding and preserves its no-encoder
exception; it is not counted as an available encoder.
ISCII inference learns 217 states and 224 output vectors from 28,554,458 context
observations, then checks every three-byte input, state continuations and longer
random strings. Independent encoder queries cover all raw BMP/supplementary
inputs. Data is about 656 KiB. Fresh decoder instances are required during
measurement because the pinned decoder retains context across reset().

Independent Java fixture callers provide individual replacement/encoding/
decoding cases for every registered provider. Additional Unicode boundaries
check BOMs, surrogate handling and malformed-sequence grouping. Deterministic
64-bit framed digest sweeps cover 184,928,715 snapshots across the 68 Unicode and
double-byte profiles: all one/two-byte inputs, all BMP units, supplementary
points at stride 17 for the original 38 profiles and every scalar for HKSCS/JIS0213/EUC/GB18030/EBCDIC/ISO-2022-JP,
and longer random raw units/bytes. HKSCS composition cases mix mapped pairs,
unmappable pairs, isolated surrogate units and ordinary BMP text.
Independent JIS0213 cases include all 2,752,512 candidate-base successors,
repeated/adjacent combined sequences, end-of-string bases and malformed UTF-16
neighbors, plus decoder sequence contexts and truncated leads.
Independent EUC prefix tests add 10,956,302 observations covering truncated
leads, 8E/8F three-byte prefixes with selected fourth bytes, and all fourth
bytes over sixteen plane markers and valid third-byte ranges.
GB18030 adds all 82,899,180 two/three/four-byte inputs beginning with each
four-byte lead pair, plus 64 composed encoding cases. This checks delayed third
byte errors and every assigned/unassigned four-byte pointer via String APIs.
EBCDIC state tests cover every byte pair in both modes with four continuation
contexts, every BMP unit surrounded by mode-setting text, and supplementary
replacement contexts. These snapshot drivers do not expose reusable NIO state.
Japanese ISO-2022 tests cover all current/saved modes, every two-byte payload and
escape suffix with continuation probes, all fourth bytes of extended escapes,
terminal prefixes and encoder contexts in each supported mode.
Separate name tests cover every UTF-16 unit at initial and subsequent positions.
Digest counts and values are generated from original Java String APIs and checked
by Rust; mapping-generator invariants provide further direct comparisons.

UTF-8 encoding reuses the repository's `src/java_text.rs` authority. This crate
currently depends on that source location. Packaging/emitting the shared module
and data into generated crates is part of integration work.

## Double-byte data format

`data/double-byte/double-byte.tsv`, `data/hkscs/double-byte.tsv`, and
`data/jis/double-byte.tsv` record the
complete selected profile census.
Each `.jdb` file uses little-endian 32-bit words:

1. ASCII `JDB1`, `JDB2`, or `JDB3`, unique-row count, and encoding count.
2. 256 terminal single-byte token actions.
3. 256 prefix entries: a row index, or a successful direct token with bit 31 set.
4. The unique rows, each containing 256 token actions indexed by second byte.
5. Sorted encoding pairs: code point, then `(byte_count << 16) | encoded_bytes`.

Token actions retain consumed length in bits 24–29. JDB1 success stores one
raw UTF-16 unit in bits 0–15; JDB2 stores a code point in bits 0–20. JDB2 encoding
keys also include supplementary code points. The Rust driver converts valid
input pairs to keys and expands supplementary decoding tokens into UTF-16 pairs.
Bit 31 marks an error, and bit 30 distinguishes unmappable
from malformed. Snapshot decoding applies the registered replacement to either
error and advances by its exact consumed length. Prefix-entry tags occupy a
separate table from token error flags. Successful one-byte tokens bypass row
lookup; multibyte and malformed paths retain second-byte-dependent consumption.

JDB3 adds a sequence-output flag at bit 23; the low 21 bits then index a
two-BMP-unit output pool. Its trailer contains the pool count and pairs of
32-bit unit values, followed by a combined-encoding count and sorted pairs of
`(first_unit << 16) | second_unit` and encoded bytes/count. The snapshot encoder
checks this independent pair table before scalar lookup. JDB1/2 remain unchanged.
This represents `82f5` decoding to U+304B/U+309A without conflating those units
with a surrogate pair. Stateful chunked JIS encoding remains a lifecycle task.

## Variable-width EUC data format

`data/euc/euc.tsv` records the seven-profile census and query counts. Each EUC1
file starts with ASCII magic, node count, root index and encoder mapping count,
using little-endian 32-bit words. Each node holds 257 actions: one end-of-input
action and 256 byte transitions. Error bits and consumed lengths follow the
double-byte convention; bit 22 marks a node reference in the low 21 bits.
Success stores a code point. Deduplicated nodes refer to earlier nodes, forming
an acyclic graph. Lookahead leaves the input position unchanged until a token
is selected; decoding advances by that token's exact consumed length.

Sorted encoder entries contain code point, byte count, and packed encoded bytes
as three words. Separate counts support one through four bytes. Supplementary
input/output preserves UTF-16 pairs. End actions distinguish incomplete input
from invalid complete sequences. Streaming lifecycle remains open.

## GB18030 data format

`data/gb18030/gb18030.tsv` records mapping/range/query counts. The GBR1 file has
ASCII magic followed by short-encoding count, decoder-range count, encoder-range
count and terminal two/three-byte actions, using little-endian 32-bit words.
It then stores 256 single-byte actions, 65,536 pair actions, 256 third-byte
actions and 65,536 third/fourth suffix actions. `0x400000` requests another byte
or range lookup. Other actions retain token output/error kind and consumed length.

The remaining three tables use three words per row: short encodings hold code
point/count/bytes; decoder and encoder ranges hold start/end-exclusive/value.
Decoder values contain either the starting scalar or a complete error action;
encoder values contain the starting four-byte pointer. Successful ranges advance
linearly. Decoder ranges cover every shaped pointer, including errors. Encoder
ranges are independently learned preferences and do not substitute inverse
decoder mappings. Rust performs exact range lookup and scalar/UTF-16 conversion.

Java can wait for a fourth byte even after an invalid third byte, then consume
only three bytes for the error. The stored suffix actions preserve that lookahead
and terminal behavior; eager third-byte replacement would change the output.

## EBCDIC data format

Each EBC1 file begins with ASCII magic and a little-endian mapping count. It holds
256 single-byte terminal actions for each mode, 65,536 double-byte-mode pair
actions, and sorted BMP-unit/encoded-value pairs. A decoder action retains exact
consumed length and error kind, uses bit 16 to mark one output unit and bit 17
for the next double-byte mode. Some actions coalesce shift consumption and a
following character/error; next mode includes effects before a REPORT boundary.

Encoder values hold a one/two-byte count and payload. The driver emits SO/SI when
the mapping's mode differs, inserts replacement bytes without changing mode, and
appends SI when a completed snapshot ends in double-byte mode. A valid surrogate
pair is one unmappable input; isolated units replace individually. This preserves
Java's raw replacement behavior even when the resulting bytes decode unusually.

## Japanese ISO-2022 data format

JJP1 starts with decoder/encoder masks, escape-node count/root and encoder-row
count. It stores five encoder-row indices, five unmappable actions, five malformed
actions, five single-byte decoder tables, two double-byte decoder tables,
interned escape-prefix nodes and interned 65,536-unit encoder rows. Words are
little endian. Encoder actions hold target mode in bits 24–31, payload length in
bits 16–23 and payload in bits 0–15. The driver emits the target escape only when
changing mode and restores ASCII at snapshot completion.

Surrogate pairs use the explicit unmappable action; isolated units use the
malformed action. Unreachable direct-row surrogate slots have a canonical value
for deduplication. Other slots are observed REPLACE actions. REPORT and REPLACE
have different unmappable shifts, while malformed replacement does not force
JIS mode. Decoder current/saved modes remain separate across SO, SI and escapes;
escape nodes retain incomplete/error consumption and ordinary tables raw units.

## Korean/Chinese ISO-2022 data format

ICK2 starts with Korean/encoder flags, escape-node count/root, encoder-kind mask,
and the primary designation byte. It stores four 256-entry single-byte tables,
two 65,536-entry pair tables, interned escape-prefix nodes and an optional BMP
encoder table. Decoder actions use two little-endian words: output/error kind and
consumed length, then the next state. Escape leaves instead hold a two-bit next
state for each source state. Literal U+FFFD output remains distinct from a coder
error. This retains invalid-escape effects such as resetting CNS designation to
GB while preserving shift-out, before reporting an error with input position zero.

Encoder words hold ASCII/G1/SS2/SS3 kind and payload. The driver keeps designation
flags and shift state, redefines sets after newline, inserts raw replacement in
the current mode and emits no final SI. Encoder tables are absent for ISO-2022-CN;
the public core throws NoEncoder before entering that path, including empty input.
All four decoders have independent String-oracle coverage, including bare byte
pairs and recovery contexts; full scalar encoding sweeps cover the three encoders.

## ISCII data format

ISC1 starts with state/output-vector/encoder-mapping counts. Each state contains
one terminal-output index and 256 transitions containing next state, output index
and REPORT kind/consumed-position diagnostics. The variable-length output pool
stores raw UTF-16 units. Sorted encoder entries contain BMP unit and packed
one/two-byte output. All words are little endian.

Decoding starts in state zero, appends each transition's observed default-REPLACE
output, and appends the final state's terminal output. This preserves deferred
vowels/danda, halant/joiner context and literal replacement characters. Encoder
mappings are independent; no Unicode normalization or inverse-table inference is
used. Snapshot calls start fresh. The observed reset() context-retention quirk
belongs to the still-unimplemented reusable NIO lifecycle.

## Next architectural boundaries

Japanese autodetection is decoder-only. The fresh snapshot selector probes
Shift-JIS, EUC-JP and ISO-2022-JP with REPORT/end=false, preserving incomplete
tokens and stopping before errors. ISO selection requires no error throughout
the probe; SJIS/EUC choice uses errors, consumed input and separate hiragana/
halfwidth-kana counts. ASCII-only or an unconsumed incomplete high byte can leave
detection unset. `detect_japanese_snapshot` exposes only fresh-buffer selection.
Independent Java evidence covers 17,639,394 buffers and 52,918,182 strict candidate
observations, including every input length 0..3 and longer ambiguous contexts.
Reusable decoders must retain selection across calls; independently detecting
each IO chunk would change behavior.

Integration must trace named/Charset overload selection, argument evaluation,
lookup-before-null/range error precedence, receiver null checks, fresh array/String
identity, and nullable/local/shared array roots through storage and consumers.
Reader/writer work additionally needs persistent codec state and short IO loans
across underlying Java callbacks. These remain requirements of the full sweep.
