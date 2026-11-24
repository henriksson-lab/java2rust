# Internal date boot/property adapter contracts

`contracts.rs` exercises the producer-owned `src/java_date_boot.rs` with the
retained Locale kernel and DateEnvironment. Its `Header` is a trusted internal
retained UTF-16 test header, not admission of Java System APIs. Integration must
implement `JavaDateBootText` for the real owning JavaString and connect selected
System property hooks to the same shared store. `System.getProperties` Map views
and Java Locale/TimeZone/SDF facades are not provided by this component.

`probe.rs` compares the actual GNU/Linux discovery and pure property policy with
the 35 independently preserved original cases in `../java_date_boot`. The recorded
comparison includes property null/empty state before/after default initialization,
Locale key and parts, original header-alias observations and selected timezone
ID/raw/savings. It does not compare a fabricated TimeZone owner: selections are
internal immutable configuration. Missing resource/extension profiles remain
explicit configuration errors; no ROOT/English/GMT fallback is invented merely
because an available-locale lookup failed.

Native discovery is Linux GNU 64-bit only. Private `newlocale` objects validate
installed category names and are freed; `nl_langinfo_l` reads their names. The
adapter never calls global `setlocale`, mutates process environment or calls
`tzset`. Current GMT fallback uses the actual process's `localtime_r` result and
clock, as the JDK oracle requires, so POSIX timezone interpretation is delegated
to the installed libc rather than reimplemented incorrectly. Process environment
is a boot input; concurrently changing `TZ`/locale environment is not admitted.
No non-JDK runtime executable, JVM process, package or network is used.

The current-target agreeing `/etc/timezone` and `/etc/localtime` ID case is
supported without copying their bytes into this fixture. Conflicting files,
copied/unknown localtime mappings, non-UTF8 names and unproved locale modifiers or
aliases produce explicit boot configuration errors. They are not date syntax
errors or a claim of complete Linux/JDK startup emulation.

The additional `original-sydney-fallback.stdout` demonstrates that an invalid
timezone property under `TZ=Australia/Sydney` fell back to **current GMT+11:00**
on the recorded clock, rather than standard GMT+10:00. Its original source is
the unchanged `../java_date_boot/LinuxBootDefaults.java`; receipt fingerprints
that source, compiled original class, JDK modules/native library and zonefile.
This is a clock-sensitive observation, not a timeless hardcoded offset expected
for every future Sydney date. The original 35-case comparison likewise targets
the recorded host/clock and installed-locale configuration.

These tests establish internal policy/discovery contracts only. A Linux bootstrap
integration and exact-profile-only lookup do not establish resource fallback,
Unicode locale factories, a Date owner or an admitted SimpleDateFormat parser.

The standalone Rust execution receipt is diagnostic evidence retained in scratch;
provenance.json records its location and fingerprint. Maintained source/contracts
and independent original observations remain in the repository.
