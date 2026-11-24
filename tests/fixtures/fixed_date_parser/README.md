Fixed CLI date-pattern scanner observations

This fixture supports the internal scanner in src/java_fixed_date_parser.rs for
EEE MMM dd HH:mm:ss zzz yyyy. It is not native Java Date/SDF admission, a generic
pattern interpreter, locale fallback, calendar normalization or TimeZone identity.

cases.tsv mechanically combines the retained original22 entry, lexical38 and
calendar-profile81 cases. Input is exact UTF16 hex (including lone surrogates).
Columns: group, label, original selected Java locale key, inputunits, status,
ParsePosition index (or '-' when the original did not record one), error index,
epoch millis (or '-'). NULL rows are intentionally left to the Java invocation
wrapper. Japanese requested ja-JP-u-ca-japanese selects the equivalent retained
ja_JP_JP_#u-ca-japanese data profile here; this explicit test choice does not
implement resource fallback. Exact original source/stdout/receipts are under
originals, with SHA256/original-path records in PROVENANCE.json.

numbers.tsv has32 original NumberFormat prefix/intValue observations (27 base
plus5 Arabic exponent/affix cases). exponent-diagnostics.tsv has9 independently
labelled numeric-range diagnostics; they remove an arbitrary implementation
limit, not add an extreme-calendar acceptance requirement. The scanner reproduces
DecimalFormat Long-fit/narrowing, signed localized exponent prefix and wrapping
DigitList.decimalAt semantics. It never turns Long narrowing into parse failure.
The original DecimalFormat bytecode fingerprint and command receipt are retained;
the full diagnostic dump stays in scratch at the PROVENANCE.json paths.

Reproduce original Java queries using pinned JDK19.0.2 and receipt hashes:
  JAVA_HOME=/usr/lib/jvm/java-19-openjdk-amd64
  fixed_date_work=$(mktemp -d "${TMPDIR:-/tmp}/fixed-date-original.XXXXXX")
  "$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$fixed_date_work" \
    tests/fixtures/fixed_date_parser/originals/FixedNumberOracle.java
  LC_ALL=C.UTF-8 TZ=UTC "$JAVA_HOME/bin/java" \
    -Djava.locale.useOldISOCodes=false -cp "$fixed_date_work" FixedNumberOracle

Run the exponent and localized-exponent variants separately because each has
its own public FixedNumberOracle source. Lexical probe reflection additionally
requires --add-opens java.base/java.text=ALL-UNNAMED. Other original launch
arguments/environments are preserved in their receipts. Hash tools/lib/modules
and source before and after, retain both exit statuses, and reap all children.

contracts.rs is the maintained cfg(test) module for the actual scanner source.
Its finite digit/ASCII-ignorecase and explicit UTC/PST/PDT/numeric-zone test
capabilities isolate scanner behavior; production integration must supply the
actual Java digit/case leaves and stateful ordered zone resolver. No universal
Unicode matching/default-zone/zone-owner claim follows from those test leaves.
The existing independently tested hybrid helper checks ordinary Gregorian
entry/lexical compositions; Japanese/Buddhist calendar joining belongs to the
separate integration layer. Nine exponent diagnostics do not assert Calendar
agreement for extreme years. Tests use only repository fixtures, never scratch
paths. Standalone compiler/result receipts are in .tmp/a880-fixed-date-parser.
