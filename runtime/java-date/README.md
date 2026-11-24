# Pinned Java date observations and legacy timezone offsets

This pure-std crate contains locale observations and a separate immutable legacy
timezone offset engine, pinned to OpenJDK 19.0.2. Locale observations use
`CLDR,COMPAT`, exported by `scripts/export-java-date-data.py`. There is no
SimpleDateFormat parser, default-locale/timezone service, Java object adapter or
provider admission here.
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
are not interchangeable with public java.time historical rules. `date-data.bin`
contains no timezone offsets or transitions. Those belong to separate legacy
data and the `legacy_zone` module.

`legacy_zone::LegacyZoneData` decodes the pinned ZoneInfo profiles and aliases.
Exact lookup never substitutes UTC for an unknown ID. `LegacyZone::offsets`
takes an explicit UTC, standard-time or wall-time query and returns separate
raw/daylight offsets. It preserves the legacy before-table base, packed
transition boundaries and recurring SimpleTimeZone tail rules. These immutable
profiles do not admit Java timezone setters, custom SOURCE subclasses or default
selection. Numeric GMT offsets in date text remain parser work.

`format_profile::FormatProfileData` separately retains actual fixed-formatter
integer affixes/flags, the nullable Calendar YEAR display map, and Japanese era
selection inputs. All text is UTF16. Exact locale lookup supplies no resource
fallback; a matching symbol table does not imply identical calendar/number
policy. The Japanese era rows supply dates and names, not a frozen current era
or initialization clock. These profiles do not implement a parser.

`data/manifest.json` records locale keys, per-locale original symbol/ordered-zone
SHA256, provider launch profile, pinned JDK runtime/vendor, tool/module/tzdb/data
notice/exporter hashes, counts, format version and final binary SHA256. Export
receipts separately record command/environment/process-reaping and before/after
guards. The committed manifest excludes temporary paths and timing.

Reproduce (JDK 19.0.2 required):

```sh
python3 scripts/export-java-date-data.py --receipt /tmp/java-date-export.json
python3 scripts/export-java-date-data.py --check --receipt /tmp/java-date-check.json
python3 scripts/export-java-legacy-zone-data.py --receipt /tmp/java-zone-export.json
python3 scripts/export-java-legacy-zone-data.py --check --receipt /tmp/java-zone-check.json
python3 scripts/export-java-date-profile-data.py --receipt /tmp/java-format-export.json
python3 scripts/export-java-date-profile-data.py --check --receipt /tmp/java-format-check.json
python3 scripts/java_date_asset_inventory.py --check
```

In an exported standalone bundle, run the three exporter scripts with
`--standalone` (with or without `--check`). The inventory helper is
repository-only: do not run it in an exported bundle, where the translator's
`src/java_date_assets.rs` is deliberately absent.
That mode regenerates or checks the same data, manifest and notices, but does not
read or write the translator-only `src/java_date_assets.rs` inventory. It needs
only this exported bundle and the specified pinned JDK, not a source checkout.
The default locale-export repository mode continues to generate/check the
producer inventory. The legacy exporter checks its own data/manifest only.

The exporter fingerprints its inputs before and after each child, sets the
provider and launch locale explicitly, interns deterministic ordered pools,
reconstructs every original ordered zone table byte-for-byte, and generates
`src/java_date_assets.rs` through the shared inventory helper. `--check` changes
no data or inventory. The helper can update the source list after adding package
files without regenerating observations. Neither runtime decoder launches a JVM.
The standalone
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
