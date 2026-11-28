# Native URL component

This crate implements `URL(String)` parsing and retained allocation identity for explicitly selected default handlers from the pinned Linux JDK 19 profile. It preserves UTF-16 code units, nullable components, signed Java ports, original path spelling and malformed-exception causes. It contains no JVM, JNI, Java process launch or table of example URL results.

The caller supplies a handler resolver and IP-literal policy. `ClosedBuiltinHandlers` describes an explicitly closed, unmodified default-handler world; it is not an implementation of Java's process-global factory, service-provider or property selection. An incomplete resolver returns `Unproved`, and unavailable Java handler code produces a distinct capability error. Neither becomes a fabricated unknown-protocol exception.

Cloning `JavaUrl` retains the same allocation. Successful construction creates a fresh owner; parsing failures publish no owner. Input text and the resolver can be dropped after construction. Parser-produced text nodes retain field-reference relationships, including authority/host and path/file sharing, private protocol nodes and the shared literal-empty state. Equal text does not merge private nodes. These are alias-provenance nodes, not an admission to the translator's actual JavaString transport; the bridge must materialize one header per node and retain it. An allocation address alone does not retain identity: caches must retain an owner.

This component is **not registered with the translator**. Native platform resolver/text services, handler customization, connections, original-reference metadata and generic Object/SAM transport remain separate work. There is no placeholder `Default` or payload-derived `Eq`/`Hash`. The existing translator URL wrappers remain unaccepted and unchanged until their producers and required operations can migrate together.

The Object-operation kernel implements ordered handler equality/sameFile/hash dispatch for all eight builtin handlers, successful-address and sentinel hash caches, and one shared reentrant monitor. `UrlServices` supplies native resolution and exact Java text operations. Unknown-host/security outcomes differ from unavailable capabilities. This crate does not yet supply the real deployment resolver, Unicode case service or default-locale bridge. The tests use an explicitly bounded native numeric/hosts-file world. `synchronized` shares the URL monitor; Java wait/notify and production monitor admission remain unfinished. Typed JAR null-dereference sites carry pinned original messages for a future genuine throwable adapter.

The character asset contains fixed JDK properties, not URL observations. Pinned native ROOT case conversion comes from the sibling `java-text-case` crate. The fixture oracle invokes the original `java.net.URL` API independently. The implementation library does not include its expected URL rows.

Run the repeatable frozen verification from the repository root:

```
python3 -B scripts/verify-native-url-runtime.py --out .tmp/native-url-checkpoint
```

It checks 201 original constructor cases under both IP startup policies and 201 getter outcomes (98 successful field-node alias vectors), regenerates all 65,536 character-property rows, builds and authenticates the native library/test hosts, compares 32 original Object-operation cases (192 scalar results including exception messages), and executes 25 runtime contracts plus two compile-fail contracts with an empty `PATH` and unavailable `JAVA_HOME`. Its result is component evidence, never full Commons CLI acceptance.

The concrete adapter in `src/java_net_url_native.rs` uses the actual emitted JavaString carrier, materializes retained headers from parser nodes once, binds each owner to its supplied service world and delegates the kernel monitor. Its native text services reuse pinned Unicode case comparison and locale-sensitive casing, reading a supplied generic-default locale snapshot at operation time. The verifier compiles that actual adapter and actual String/case leaves in a separate authenticated bridge host. It checks all 201 getter outcomes/98 successful actual String identity vectors and scalar getter values, plus 19 original text/locale observations. The bridge has nine contracts; the combined suite has 34 runtime contracts plus two compile-fail contracts. Production process-locale wiring, native platform resolver, throwable adapters and provider admission remain unfinished.
