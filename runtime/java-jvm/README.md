# JVM runtime

This opt-in Linux/JDK 19+ crate supplies actual JNI global references and
declared fields, methods, constructors and authenticated callbacks for the
translator's selected JVM component mode. Its tests prove runtime contracts;
whole-corpus translation requires separate compiler and behavioral evidence.

```sh
JAVA2RUST_JVM_JDK=/usr/lib/jvm/java-19-openjdk-amd64 \
RUST_MIN_STACK=8388608 \
CARGO_TARGET_DIR=/tmp/java2rust-jvm-target \
cargo test --manifest-path runtime/java-jvm/Cargo.toml --offline --locked
```

The integration tests compile independent Java fixtures with the selected JDK,
start JVMs with `-Xcheck:jni -Xss8m`, and check field shadowing,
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
Static field access initializes its actual declaring owner at the active use.
Final-field writes remain refused. No native
object payload, peer identifier or field-value cache is maintained.

These APIs are low-level mechanics. They grant no Java caller access, executable
SOURCE constructor, or backend representation authority. Public zero-argument
construction uses real Java reflection; the public void-call helper performs
low-level JNI dispatch and does not reproduce reflective caller access checks.
Explicit system-loader class lookup does not model arbitrary or caller-sensitive
loading. Constructor phases and callback execution require independent compiler
authority. Other primitive value lanes, monitors and broader access/caller
contracts remain separate work. This crate's tests do
not establish Commons CLI translation or unrestricted JVM interoperability.

The selected JDK's `lib/server/libjvm.so`, JNI headers, C compiler and archiver
are required. The crate's test executables receive a local JVM library rpath.
An application depending on the crate must also arrange its JVM library search
path (for example an application rpath or `LD_LIBRARY_PATH`) and retain the JDK
runtime resources. The build exposes the library directory as Cargo links
metadata for dependent build scripts.

Public interface calls use a separate explicit path:
`Method::prepare_public_interface()` returns a method with a shared, immutable
fixed-arity MethodHandle callsite; `invoke_interface(receiver, args)` uses it.
Preparation validates the actual public interface/public nonstatic reflected
method and publicLookup access without acquiring an interface method ID or
initializing that interface. Legacy virtual/nonvirtual calls still refuse
interface methods. Operand evaluation and Java conversions belong to the caller;
transport supports int, boolean, UTF16 char, void and actual references, preserves
aliases and target Throwable identity, and performs no generic result-use cast.
Lookup access failures remain errors. These mechanics grant neither Source
caller access nor compiler eligibility; the compiler requires its own exact
original-selection receipt.
