This is an original JDK19 diagnostic fixture for the fixed Apache Commons CLI Date pattern. It preserves the measured Java source and stdout byte for byte. It does not implement a Rust zone backend or establish translator/Date acceptance.

The measured environment was OpenJDK 19.0.2+7 Ubuntu, tzdb 2022f, `TZ=UTC`, `LC_ALL=C.UTF-8`, with the normal legacy alias policy (`EST` is a fixed-offset zone). Exact executable, `lib/modules`, `lib/tzdb.dat`, source and expected hashes are in [provenance.json](provenance.json). Original command/environment/hash/lifecycle receipts retain their original scratch paths for provenance.

From the repository root, reproduce with the authenticated JDK:

```sh
export JAVA_HOME=/usr/lib/jvm/java-19-openjdk-amd64
legacy_zone_work=$(mktemp -d "${TMPDIR:-/tmp}/legacy-zone-oracle.XXXXXX")
LC_ALL=C.UTF-8 TZ=UTC "$JAVA_HOME/bin/javac" \
  -d "$legacy_zone_work" tests/fixtures/legacy_zone/LegacyZoneOracle.java
LC_ALL=C.UTF-8 TZ=UTC "$JAVA_HOME/bin/java" \
  --add-opens java.base/sun.util.calendar=ALL-UNNAMED \
  -cp "$legacy_zone_work" LegacyZoneOracle \
  "$legacy_zone_work/legacy-zone-observed.bin" > "$legacy_zone_work/actual.stdout"
cmp tests/fixtures/legacy_zone/expected.stdout "$legacy_zone_work/actual.stdout"
```

Check the JDK hashes before and after execution against `provenance.json`. JVM options injected through `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS` or `_JAVA_OPTIONS`, another tzdb, or a different legacy alias policy are different producer environments. Retain the compiler/runtime exit statuses and reap both processes. The Java program explicitly selects its locale and timezone; it uses `java.time` only to construct Gregorian UTC millisecond query values, never to obtain zone rules or offsets.

The output contains 12 offset cases and 17 fixed-pattern parse cases, followed by alias/profile/export metadata. They demonstrate the pre-1900 raw-offset fallback, Shanghai's historical seconds and first-transition wall boundary, DST gap/fold selection, explicit standard/daylight name overrides, and future last-rule behavior. Named daylight savings of zero means “unset override” in relevant parser cases; it does not always mean zero historical DST.

The fixture exports decoded, unmodified `sun.util.calendar.ZoneInfo` arrays for all 630 available IDs and 266 alias entries. This requires the explicit `--add-opens` flag. The resulting 405459-byte binary is a **temporary diagnostic**, not a committed runtime asset or a substitute for a separately versioned exporter/decoder. Do not commit it or the generated `.class` files. `decode-validation.json` records the original bounded schema validation; it is not a Rust decoder test.

Reproduce the read-only bytecode inspection with `"$JAVA_HOME/bin/javap" -p -c` for `sun.util.calendar.ZoneInfo`, `sun.util.calendar.ZoneInfoFile`, `java.util.SimpleTimeZone`, `java.text.SimpleDateFormat` and `java.util.GregorianCalendar`. The installed JDK's source ZIP was unavailable; the plan derives its algorithm from those actual bytecodes and the original queries.

See [the bounded backend plan](../../../docs/commons-cli-legacy-zone-backend-plan.txt) for the binary schema, signed packed-transition lookup, wall/standard/UTC modes and SimpleTimeZone tail algorithm. No custom SOURCE TimeZone, mutable TimeZone API, alternate alias policy or full `java.time` behavior is admitted by this evidence.
