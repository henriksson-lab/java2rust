# Fixed-pattern zone selection contract

`FixedZoneOracle.java` records28 independent original OpenJDK19 full parses,
including exact UTF16 input, consumed/error position and the formatter's retained
calendar timezone ID. `expected.stdout` is untouched original output; commands,
JDK/modules/tzdb/source hashes and lifecycle are in `original-receipt.json`.

`zone_contracts.rs` checks the actual zone context independently of the scanner.
It verifies numeric GMT/RFC prefixes and failure positions, captured/live/ordered
name priority, and immediate timezone-ID mutation when a named prefix succeeds
but a later literal or year fails. Numeric zones never query the live default.
It also composes17 previously measured named-zone cases with actual legacy wall
rules, including historical Shanghai and New York standard/daylight overrides.
Explicit wall fields in that latter test are fixture materialization, not a
replacement Java parser. No scanner implementation is included by this host.

Every zone-name row in all1034 locale profiles is checked for an exact legacy
rule profile and nonempty matching columns. All600 unique zone IDs are present.
The English-only ASCII case leaf in these fixtures makes no general Unicode
case/digit capability claim.

Example standalone checks from repository root (scratch output only):

```sh
mkdir -p /tmp/fixed-date-zone
/usr/lib/jvm/java-19-openjdk-amd64/bin/javac -J-Xss8m -encoding UTF-8 -d /tmp/fixed-date-zone tests/fixtures/fixed_date_zone/FixedZoneOracle.java
/usr/lib/jvm/java-19-openjdk-amd64/bin/java -Xss8m -Dsun.timezone.ids.oldmapping=false -Djava.locale.providers=CLDR,COMPAT -Duser.language=en -Duser.country=US -Duser.timezone=UTC -cp /tmp/fixed-date-zone FixedZoneOracle > /tmp/fixed-date-zone/original.stdout
cmp tests/fixtures/fixed_date_zone/expected.stdout /tmp/fixed-date-zone/original.stdout
rustc --edition=2024 --crate-type=rlib --crate-name=java_date_runtime runtime/java-date/src/lib.rs -o /tmp/fixed-date-zone/libjava_date_runtime.rlib
rustc --edition=2021 --test tests/fixtures/fixed_date_zone/zone_contracts.rs --extern java_date_runtime=/tmp/fixed-date-zone/libjava_date_runtime.rlib -o /tmp/fixed-date-zone/zone-tests
RUST_MIN_STACK=8388608 /tmp/fixed-date-zone/zone-tests --nocapture
```

This is a zone-context contract, not admission of a public SDF/TimeZone facade or
proof of the whole parser/default/owner integration.
