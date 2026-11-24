# Original JDK 19 legacy-zone boundaries

This fixture was queried independently from OpenJDK 19.0.2 / tzdb 2022f before
comparing the Rust engine. `LegacyZoneBoundaries.java` and `original.stdout` are
byte-identical to that original run. `expected.tsv` retains precisely the
`query\t` lines, in their original order. No Rust result supplies expectations.
`provenance.json` records their hashes, column meanings and acceptance split;
`original-receipt.json` records tools/modules/tzdb/source/controller bookends,
actual commands/environment and successful child reaping.

There are **816 immutable acceptance rows** and **3 diagnostic mutation rows**.
Consumers must explicitly skip the exact label `mutated-rawdiff-diagnostic` and
assert both counts. Those three original `TimeZone.setRawOffset` results document
a JDK tail/raw-difference interaction; they do not admit a mutable TimeZone API
or change immutable profile expectations. Duplicate queried instants are retained
because they represent independently labelled UTC/standard/wall boundary paths.

The corpus covers signed first/last transition keys at -1/0/+1 milliseconds in
UTC, standard and wall modes; fixed EST; 2021 New York gap/fold; and 2100 tails
for all eight rule/time-mode combinations present in the pinned snapshot.
Lord Howe has half-hour daylight saving; Sydney/Auckland/Santiago exercise
southern seasons; CET/Auckland/Sydney use standard-time rules, while London and
Santiago use UTC-time rules. The original inventory has DOW_IN_MONTH and
DOW_GE_DOM tail rules. DOM and DOW_LE_DOM are not proved by these observations.
This fixture establishes no Date/SDF parser, runtime defaults or compiler support.

Reproduce with the pinned JDK, using a fresh scratch directory for class files:

```sh
JDK=/usr/lib/jvm/java-19-openjdk-amd64
"$JDK/bin/javac" -encoding UTF-8 -d "$SCRATCH/classes" LegacyZoneBoundaries.java
"$JDK/bin/java" --add-opens java.base/sun.util.calendar=ALL-UNNAMED \
  -Djava.locale.providers=CLDR,COMPAT -Duser.language=en -Duser.country=US \
  -Duser.timezone=UTC -cp "$SCRATCH/classes" LegacyZoneBoundaries > "$SCRATCH/original.stdout"
```

The original launcher used `LANG=LC_ALL=C.UTF-8`, `TZ=UTC` and recorded
`RUST_MIN_STACK=8388608`. `java.time` in the Java oracle only encodes Gregorian
civil values into epoch-like query numbers; all zone/rule/offset answers come
from the original legacy `sun.util.calendar.ZoneInfo` operations. Reflection
opens that original JDK module; the Rust runtime needs no JVM or reflection.
