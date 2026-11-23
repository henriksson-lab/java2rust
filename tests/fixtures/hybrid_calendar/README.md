# Default hybrid-calendar original oracle

`CalendarEntryProbe.java` is the original Java program used to obtain
`expected-jdk19.txt`. It parses the actual Commons CLI Date pattern,
`EEE MMM dd HH:mm:ss zzz yyyy`, through JDK `SimpleDateFormat`. It explicitly
sets FORMAT locale to US and the default timezone to UTC. Inputs retain their
explicit UTC or numeric offsets. Each row records exact epoch milliseconds,
normalized hybrid-calendar fields, and parsed-prefix length.

`PROVENANCE.json` records the original OpenJDK 19.0.2 version, executable and
fixture hashes, commands, successful exits, unchanged source/tool bookends, and
reaped children. The Java source is byte-identical to that measured source.
These are original Java observations, not generated Rust corrections.

From the repository root, reproduce with the pinned JDK:

```sh
hybrid_probe_dir=$(mktemp -d)
/usr/lib/jvm/java-19-openjdk-amd64/bin/javac -d "$hybrid_probe_dir" tests/fixtures/hybrid_calendar/CalendarEntryProbe.java
LANG=C.UTF-8 LC_ALL=C.UTF-8 /usr/lib/jvm/java-19-openjdk-amd64/bin/java -cp "$hybrid_probe_dir" CalendarEntryProbe > "$hybrid_probe_dir/actual.txt"
diff -u tests/fixtures/hybrid_calendar/expected-jdk19.txt "$hybrid_probe_dir/actual.txt"
```

The 23 observed cases cover the epoch, literal year 24, astronomical year zero
and -1, Julian/Gregorian leap differences, cutover gaps, day/time overflow, and
offset application near the cutover. The Rust tests also check ordinary signed
millisecond/minute carry and algebraic month normalization; those extra checks
are mathematical kernel invariants, not additional JDK observations.

The kernel uses wide arithmetic and explicitly narrows the final result to the
low 64 bits. That is its numeric policy; compatibility with Java's intermediate
Calendar/parser behavior for extreme i32 fields has **not** been established.
This fixture does not verify locale or timezone databases, arbitrary calendar
cutovers, parser errors, Date objects, or the complete Date translation path.
