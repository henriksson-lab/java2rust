# Original Date and parse-error observations

This independent OpenJDK 19 probe records Date identity, mutable aliases,
English text under locale changes, live default timezone changes, and native
`java.text.ParseException` offsets and malformed UTF16 messages. The expected
file is original Java output. It does not establish a translated Date/parser.

From the repository root:

```sh
date_probe_dir=$(mktemp -d)
/usr/lib/jvm/java-19-openjdk-amd64/bin/javac -d "$date_probe_dir" tests/fixtures/date_owner/DateOwnerOracle.java
TZ=UTC LC_ALL=C.UTF-8 /usr/lib/jvm/java-19-openjdk-amd64/bin/java -cp "$date_probe_dir" DateOwnerOracle > "$date_probe_dir/actual.txt"
diff -u tests/fixtures/date_owner/expected-jdk19.txt "$date_probe_dir/actual.txt"
```

The provenance file records executable/source hashes, environment, successful
exits and reaping. Rust parse-error tests verify the native payload and SOURCE
exception namespace separately. Date runtime integration remains future work.
