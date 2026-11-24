# Original Linux/JDK 19 boot defaults

This fixture preserves **35 successful original boot cases**, the byte-identical
Java source and stdout, three actual JDK bytecode dumps, and original guarded
receipts. `case-index.json` contains portable launch options/environment and each
expected stdout hash. No expectations come from the Rust coordinator.
`BOOT-POLICY-PLAN.txt` records verified policy and remaining support gates.

These observations target the recorded Ubuntu/OpenJDK 19.0.2 installation.
`en_US` and `sv_SE` are installed; `fr_FR` is not. Environmental French fallback
therefore differs from explicit `-Duser.language=fr -Duser.country=FR` selection.
The receipts retain filesystem **hash/symlink provenance**, not copied `/etc`
configuration files. Reproduction on another host can legitimately differ when
its installed locales or timezone configuration differ.

Two optional tracing attempts failed because kernel ptrace was denied. Their
stderr is retained separately under `provenance/`; they are not successful Java
cases and do not prove native timezone filesystem lookup precedence. All required
original Java queries/bytecodes succeeded, hashes matched and children were reaped.

Reproduce in a fresh scratch directory, without changing host configuration:

```sh
JDK=/usr/lib/jvm/java-19-openjdk-amd64
mkdir -p "$SCRATCH/classes"
"$JDK/bin/javac" -encoding UTF-8 -d "$SCRATCH/classes" LinuxBootDefaults.java
env -i PATH="$JDK/bin:/usr/bin:/bin" JAVA_HOME="$JDK" \
  LANG=en_US.UTF-8 LC_CTYPE=sv_SE.UTF-8 TZ=UTC \
  "$JDK/bin/java" -Djava.locale.providers=CLDR,COMPAT \
  -cp "$SCRATCH/classes" LinuxBootDefaults > "$SCRATCH/actual.stdout"
cmp cases/r1-LANG-en-LCTYPE-sv.stdout "$SCRATCH/actual.stdout"
```

For each other case, use its exact `java_options`, `program_arguments` and
`environment` in `case-index.json`; a null environment value means **unset**.
Begin with an otherwise sanitized environment as in the original receipts;
inherited Java option variables must not inject additional properties. Original
launchers recorded `RUST_MIN_STACK=8388608` and scratch `TMPDIR`. For fresh audited
runs, fingerprint the JDK tools/modules/tzdb/native libraries, source, locale
archive and relevant host timezone metadata before and after, and retain child
exit/reaping receipts. Preserve these historical outputs when writing new evidence.

This fixture does not admit a Linux bootstrap adapter, public Locale/TimeZone
facades, Date, SimpleDateFormat or a parser. In particular, internal environment
test seams must not be described as automatic native JVM-equivalent defaults.
