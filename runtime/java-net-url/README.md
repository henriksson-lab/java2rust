# Native URL constructor component

This crate implements `URL(String)` parsing and retained allocation identity for explicitly selected default handlers from the pinned Linux JDK 19 profile. It preserves UTF-16 code units, nullable components, signed Java ports, original path spelling and malformed-exception causes. It contains no JVM, JNI, Java process launch or table of example URL results.

The caller supplies a handler resolver and IP-literal policy. `ClosedBuiltinHandlers` describes an explicitly closed, unmodified default-handler world; it is not an implementation of Java's process-global factory, service-provider or property selection. An incomplete resolver returns `Unproved`, and unavailable Java handler code produces a distinct capability error. Neither becomes a fabricated unknown-protocol exception.

Cloning `JavaUrl` retains the same allocation. Successful construction creates a fresh owner; parsing failures publish no owner. Input text and the resolver can be dropped after construction. Parser-produced text nodes retain field-reference relationships, including authority/host and path/file sharing, private protocol nodes and the shared literal-empty state. Equal text does not merge private nodes. These are alias-provenance nodes, not an admission to the translator's actual JavaString transport; the bridge must materialize one header per node and retain it. An allocation address alone does not retain identity: caches must retain an owner.

This component is **not registered with the translator**. Java equality/hash/DNS, handler customization, connections, original-reference metadata and generic Object/SAM transport remain separate work. There is no placeholder `Default` or payload-derived `Eq`/`Hash`. The existing translator URL wrappers remain unaccepted and unchanged until their producers and required operations can migrate together.

The character asset contains fixed JDK properties, not URL observations. Pinned native ROOT case conversion comes from the sibling `java-text-case` crate. The fixture oracle invokes the original `java.net.URL` API independently. The implementation library does not include its expected URL rows.

Run the repeatable frozen verification from the repository root:

```
python3 -B scripts/verify-native-url-runtime.py --out .tmp/native-url-checkpoint
```

It checks 201 original constructor cases under both IP startup policies and 201 getter outcomes (98 successful field-node alias vectors), regenerates all 65,536 character-property rows, builds and authenticates the native library/test host, and executes the host with an empty `PATH` and unavailable `JAVA_HOME`. Its result is component evidence, never full Commons CLI acceptance.
