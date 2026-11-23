# Pinned Java date locale observations

This pure-std crate decodes functional observations from OpenJDK 19.0.2 under
`CLDR,COMPAT`, exported by `scripts/export-java-date-data.py`. It is data only:
there is no SimpleDateFormat parser, calendar calculation, timezone rule engine,
default-locale/timezone service, Java object adapter or provider admission here.
No JDK implementation source is copied. The JDK's accompanying CLDR and Unicode
data notices are retained in `licenses/`; exact input hashes are in the manifest.

`DateData::bundled()` exposes the immutable dataset. `exact_locale(tag)` accepts
only an unambiguous exact available-locale language tag. `exact_java_locale_key`
uses the original `Locale.toString()` key, including the empty ROOT key. The
original `no_NO_NY` and `nn_NO` entries both report `nn-NO`; both are retained and
tag-only lookup returns None. Unknown tags, arbitrary extensions and provider
fallbacks are deliberately not synthesized. None means unsupported lookup, not
that the JVM rejects a locale or a date. A future locale resolver must establish
its own complete Java-compatible profile selection contract.

The 1,034 original locale entries share 202 ordered zone tables and 74,178 rows.
All seven original zone-name columns are retained as exact UTF-16. The six symbol
arrays preserve original shapes, empty slots and order. Calendar kind and zero
digit are per original locale. The original table ordering matters: ambiguous
names such as CST cannot be put into a single name-to-zone map. Parsing also
depends on the formatter's timezone, the live default timezone and legacy zone
rules, none of which this table decoder supplies. Java's legacy TimeZone rules
are not interchangeable with public java.time historical rules. This bundle
contains no timezone offsets or transitions and makes no such claim.

`data/manifest.json` records locale keys, per-locale original symbol/ordered-zone
SHA256, provider launch profile, pinned JDK runtime/vendor, tool/module/tzdb/data
notice/exporter hashes, counts, format version and final binary SHA256. Export
receipts separately record command/environment/process-reaping and before/after
guards. The committed manifest excludes temporary paths and timing.

Reproduce (JDK 19.0.2 required):

```sh
python3 scripts/export-java-date-data.py --receipt /tmp/java-date-export.json
python3 scripts/export-java-date-data.py --check --receipt /tmp/java-date-check.json
```

In an exported standalone bundle, run the same commands with `--standalone`.
That mode regenerates or checks the same data, manifest and notices, but does not
read or write the translator-only `src/java_date_assets.rs` inventory. It needs
only this exported bundle and the specified pinned JDK, not a source checkout.
The default repository mode continues to generate/check the producer inventory.

The exporter fingerprints its inputs before and after each child, sets the
provider and launch locale explicitly, interns deterministic ordered pools,
reconstructs every original ordered zone table byte-for-byte, and generates
`src/java_date_assets.rs`. `--check` changes no data or inventory. The standalone
`dump_observations` example reconstructs all decoded UTF-16 profiles for an
independent original/decoder comparison. Bundle integration should export these
producer-owned bytes to a fresh directory, following the existing runtime asset
contract; reading a developer checkout from generated applications is unnecessary.

## Binary schema JDATE001

Integers are unsigned big-endian u32; UTF-16 code units are big-endian u16.

1. Eight-byte ASCII magic `JDATE001`.
2. String pool: count, then unit count and units for each string.
3. Zone row pool: count, then seven string-pool indices per row.
4. Ordered zone tables: count, then row count and row-pool indices per table.
5. Locale entries: count, then language-tag, original-key, calendar-kind string
   indices; zero-digit u16; six arrays (length and string-pool indices), in order
   months/short months/weekdays/short weekdays/eras/AMPM; zone-table index.

Locale entries sort by (language tag, original key). Strings/rows/tables are
interned on first encounter, never sorted within their original arrays. Data
strings are not decoded through replacement characters. Only metadata keys are
converted to Rust String, strictly. Decoder lengths and all indices are checked;
malformed/trailing data is rejected rather than assigned default profiles.
