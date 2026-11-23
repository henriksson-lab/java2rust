# ParseException inherited member-TYPE oracle

The original JDK19 reflection probe traverses `java.text.ParseException`, its
superclasses and interfaces. Its public/protected inherited member-type closure
is empty. Throwable's four declared nested classes are private and excluded.
The probe ran twice with byte-identical output. `PROVENANCE.json` records tool
and fixture hashes, exact commands, unchanged bookends and reaped processes.

Reproduce from the repository root:

```sh
parse_member_probe_dir=$(mktemp -d)
/usr/lib/jvm/java-19-openjdk-amd64/bin/javac -d "$parse_member_probe_dir" tests/fixtures/parse_exception_member_types/JdkMemberTypeProbe.java
/usr/lib/jvm/java-19-openjdk-amd64/bin/java -cp "$parse_member_probe_dir" JdkMemberTypeProbe > "$parse_member_probe_dir/actual.txt"
diff -u tests/fixtures/parse_exception_member_types/expected-jdk19.txt "$parse_member_probe_dir/actual.txt"
```

This supports only the exact native FQN's external inherited TYPE namespace.
Same-package requesters remain pending because package-private visibility was
not admitted. SOURCE owners and unknown/foreign parents retain their own
namespace rules. This is no constructor, Class, storage or provider receipt.
