# JVM field runtime

This opt-in Linux/JDK 19+ crate supplies actual JNI global references and
declared instance-field operations for a future JVM-backed translator mode.
The translator does not depend on it or activate that mode yet.

```sh
JAVA2RUST_JVM_JDK=/usr/lib/jvm/java-19-openjdk-amd64 \
RUST_MIN_STACK=8388608 \
CARGO_TARGET_DIR=/tmp/java2rust-jvm-target \
cargo test --manifest-path runtime/java-jvm/Cargo.toml --offline --locked
```

The single integration test compiles its independent Java fixture with the
selected JDK, starts a JVM with `-Xcheck:jni -Xss8m`, and checks field shadowing,
descriptor/receiver/value validation, null Throwable transport, UTF16, retained
aliases, Java mutations, class-initialization timing and scoped Rust workers.
Compile-fail examples cover VM owner and reference lifetimes.

`Jvm` remains on its creator thread and can be shared by reference. Its handles
borrow it, so Rust prevents shutdown while references or scoped workers remain
live. Each native operation uses that thread's JNI environment; it detaches only
an attachment it created. Use `Jvm::attach_thread` around multiple calls on a
Rust worker to retain one Java thread identity and its thread-local state.
Nested scopes may be dropped in any order. Without a scope, an otherwise
detached worker gets a temporary attachment for each operation. Native TLS
leases make shutdown wait for owned scope cleanup, including forgotten guards;
automatic Rust scope completion alone does not imply TLS cleanup is finished.
`JavaRef::clone` shares ownership of one actual global
reference; `try_duplicate_global` explicitly obtains another. Neither copies a
Java object. Identity uses `IsSameObject`.

Field metadata retains actual declaring/type Class and reflected Field objects.
Lookup checks the exact descriptor and performs no superclass search or class
initialization. JNI field-ID conversion is deferred until validated access.
Primitive int/boolean/char and reference operations act directly on JVM fields.
Static accesses and all final-field writes are refused by this API. No native
object payload, peer identifier or field-value cache is maintained.

These APIs are low-level mechanics. They grant no Java caller access, executable
SOURCE constructor, or backend representation authority. Public zero-argument
construction uses real Java reflection; the public void-call helper performs
low-level JNI dispatch and does not reproduce reflective caller access checks.
Explicit system-loader class lookup does not model arbitrary or caller-sensitive
loading. Callbacks, constructor phase generation, other primitive field kinds,
monitors and translator integration remain separate work. This crate's tests do
not establish Commons CLI translation or unrestricted JVM interoperability.

The selected JDK's `lib/server/libjvm.so`, JNI headers, C compiler and archiver
are required. The crate's test executables receive a local JVM library rpath.
An application depending on the crate must also arrange its JVM library search
path (for example an application rpath or `LD_LIBRARY_PATH`) and retain the JDK
runtime resources. The build exposes the library directory as Cargo links
metadata for dependent build scripts.
