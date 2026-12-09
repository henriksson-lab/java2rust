# Commons Lang 3.17.0 MutableObject Native audit

The selected closure contains the ISO-8859-1 `Mutable.java`,
`MutableObject.java` and `package-info.java` files at
`29ccc7665f3bc5d84155a3092ab2209a053324e6`. The inputs require no
runtime resources or third-party libraries.

| Java declaration | Native disposition |
| --- | --- |
| `org.apache.commons.lang3.mutable` | Package metadata on the pinned sources |
| `Mutable<T>` | Generic reference interface with a shared allocation |
| `Mutable.getValue()` | Interface dispatch with a nullable payload result |
| `Mutable.setValue(T)` | Interface dispatch with a nullable payload argument |
| `MutableObject<T>` | Compiled source class with mutable storage and class metadata |
| `MutableObject.serialVersionUID` | Original serialization constant, `86241875189L` |
| `MutableObject.value` | Nullable field in the original allocation |
| `MutableObject()` | Default-initialized nullable field |
| `MutableObject(T)` | Retains the nullable argument in the original allocation |
| `MutableObject.equals(Object)` | Reference identity, null and runtime class checks, followed by virtual payload equality |
| `MutableObject.getValue()` | Retained field reference |
| `MutableObject.hashCode()` | Virtual payload hash from a field snapshot |
| `MutableObject.setValue(T)` | Updates the shared field |
| `MutableObject.toString()` | Preserves null and the virtual payload string result |

The wildcard equality check reads the field as declared on
`MutableObject`. It snapshots the reference before Java payload
callbacks, including callbacks that mutate the owning object.
The erasure boundary keeps the original allocation and the runtime
class on both a root instance and a compiled subclass.

The `java.io.Serializable` marker is carried by class metadata
and inherited by compiled subclasses. The closure declares no
serialization methods. Serializing arbitrary Java object graphs
requires a separately implemented Native stream protocol and a
deployment with compiled payload classes. Arbitrary Java payload
implementations supplied at runtime have no executable method bodies
in the Native binary. Code calling `equals`, `hashCode` or
`toString` on such payloads must supply their compiled source implementation
or a selected Native provider for the corresponding operations.

The separate Native ingress caller compiled directly against the
production-only crate. Its four output rows match JDK 19.0.2 with
`--release 8`, with SHA-256
`777e17417c1fca27f7bc654306206f3a47bd852c85d413663e72c16bef57a415`
and empty stderr. The standalone run used `RUST_MIN_STACK=8388608`.
The original source bytes and both producer roles matched before
and after translation.

The compiled Java observer matched ten rows at SHA-256
`b2930e3b4c9be2841be06682f34e77c01a0654324ae464f8f237d6dc06ea2e2f`
with empty stderr. Both runs used candidate CLI
`455fb82bb556c0804202cece694ccdc077b5d15c2c4abd49182ea7bcb6263b04`
and regular library
`a93d1d88f4fc2bc4467e626a5aa58ff59b9bb336d93c4f3af81cd0402cd828b0`.
The selected full observer is available as `lang-mutable-object`
in the parity runner.
