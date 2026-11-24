# Native Date owner and text contract

`DateTextOracle.java` observes the original pinned OpenJDK19.0.2, with tzdb2022f,
CLDR,COMPAT providers and oldmapping=false. It deliberately changes FORMAT and
DISPLAY locales away from English: Date text still uses English weekday/month
and timezone SHORT names from Locale.US. `expected.stdout` is its untouched
output. Forty text/hash rows cover epoch fractions, BCE/unpadded era years,
Julian/Gregorian cutover with five zones, signed-long endpoints and New York DST.
Two additional lines establish alias, Java clone, fresh String and mutation
behavior. The UTC offset and English short name columns are original timezone
leaf observations, not substitutes for a default/timezone runtime.

`owner_contracts.rs` compiles the actual owner and calendar source. It supplies
only the recorded leaf offset/name to check Date composition, and separately
checks retained mutation, a fresh Java clone, current-zone refresh, fresh text,
UTF16 preservation, failure propagation and reentry outside the state lock.
This does not admit arbitrary SOURCE Date subclasses or a public Date facade.

From the repository root, using scratch output paths:

```sh
mkdir -p /tmp/java-util-date-oracle
/usr/lib/jvm/java-19-openjdk-amd64/bin/javac -J-Xss8m -encoding UTF-8 -d /tmp/java-util-date-oracle tests/fixtures/java_util_date_core/DateTextOracle.java
/usr/lib/jvm/java-19-openjdk-amd64/bin/java -Xss8m -Dsun.timezone.ids.oldmapping=false -Djava.locale.providers=CLDR,COMPAT -Duser.language=en -Duser.country=US -Duser.timezone=UTC -cp /tmp/java-util-date-oracle DateTextOracle > /tmp/java-util-date-oracle/observed.stdout
cmp tests/fixtures/java_util_date_core/expected.stdout /tmp/java-util-date-oracle/observed.stdout
rustc --edition=2021 --test tests/fixtures/java_util_date_core/owner_contracts.rs -o /tmp/java-util-date-oracle/owner-tests
RUST_MIN_STACK=8388608 /tmp/java-util-date-oracle/owner-tests --nocapture
```

The measured environment, exact source/tool/modules/tzdb hashes and reaped-child
receipt are in `original-receipt.json`; `provenance.json` links expected hashes.
No compiled Java/Rust artifacts or JDK implementation source are committed.

Date's verified calendar selector compares epoch milliseconds with
`-12219292800000 - currentZone.getOffset(epoch)`. Thus selection follows the local
cutover, not UTC midnight alone. The owner reuses the shared inverse and weekday
helpers; it does not duplicate calendar arithmetic or guess default zones.
