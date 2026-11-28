# Native URL runtime component

This crate implements the pinned Linux JDK19 `URL(String)` parsing and Object-operation kernel in native Rust. It preserves UTF16 units, nullable components, original path spelling, retained allocation identity and malformed causes. No JVM, JNI, Java subprocess or table of URL observations implements production algorithms.

Handler selection and IP-literal policy are explicit inputs. `ClosedBuiltinHandlers` describes a declared unmodified default-handler world. Unproved selection and untranslated Java handler code are capability errors, distinct from original malformed/unknown-protocol exceptions. This component does not infer a process's factories, Java service providers or properties from a partial catalogue.

Cloning a URL retains its owner. Parser text nodes preserve field aliases and private equal-content references. The actual adapter in `src/java_net_url_native.rs` materializes real emitted JavaString headers once per node, sharing only proved nodes and existing empty literals. Getters retain headers; external forms allocate fresh headers. It also binds each owner to its service Arc and delegates the same reentrant monitor. Different service worlds fail explicitly before cache mixing. No `Default` or payload-derived `Eq`/`Hash` grants a counterfeit URL object.

Ordered equality/sameFile/hash dispatch covers all eight builtin handlers, including File/FTP/JAR overrides. Successful URL addresses are retained separately from the shared resolver cache. Hash uses the original `-1` sentinel. Service callbacks run while the logical reentrant monitor is owned, without Rust payload/cache locks. Guards cannot cross threads. Java wait/notify and erased monitor admission remain unfinished.

The native resolver has numeric routing, mapped-literal rules, real named-scope validation, GNU/Linux LP64 libc `getaddrinfo` with pinned flags/family ordering, a configured UTF8 hosts-file provider and a reentrant positive/negative process cache. Failed native lookups differ from unavailable capabilities. Native AF_INET6 answers retain their actual family; numeric/hosts-file mapped values canonicalize. A hosts file replaces platform lookup; its Scanner line/token/strict-decoder boundaries are preserved, including malformed-read behavior. Native boot availability is an explicit retained snapshot. Startup classification uses genuine Java ignore-case behavior, including uppercase IPv4-stack suppression and Unicode property values.

`java_url_closed_native_services` binds frontend/backend/scope/parser policies from one supplied snapshot for a declared Linux UTF8 world with default handlers, no Java resolver SPI and no SecurityManager. It does not prove that declaration or capture process properties by itself. Native Unicode text operations reuse the actual pinned case leaves and a live generic-locale reader. Typed service failures are not fabricated Java exceptions.

Production translator/provider registration remains closed. Shared process property/security/Locale wiring, genuine throwable conversion, fallible canonical provider operations, all legacy URL births and nullable/generic/SAM consumers still need integration. The old string wrappers remain unaccepted. An arbitrary later untranslated Java provider has no executable implementation in this static native artifact; ordinary native resolution remains implementation work rather than a JVM requirement.

Run maintained frozen verification from a terminal with normal local socket access:

```
python3 -B scripts/verify-native-url-runtime.py --out .tmp/native-url-checkpoint
```

The agent sandbox blocks socket creation and changes Java's effective address policy; use the authorized execution outside that sandbox for dual-stack verification. The runner records effective original policy bits, regenerates original observations and authenticates source/tool/OS-library/configuration/artifact guards. Four native test hosts run with empty `PATH` and unavailable `JAVA_HOME`; the resolver test consumes fresh original platform/cache observations from `URL_NATIVE_ORACLE_DIR`, supplied by the runner. Dynamic linker evidence excludes Java runtime libraries.

The current suite contains 49 runtime contracts plus two compile-fail contracts. It covers 402 constructor observations, 201 getter outcomes/98 successful real String alias-and-value vectors, 32 Object cases/192 scalar results, 19 text/locale rows/36 scalar results, 476 address results across seven startup profiles, 70 fresh platform results, 52 malformed-file queries and 14 mutable-cache observations. The regular library excludes all golden observations. This is component evidence, never full Commons CLI acceptance.
