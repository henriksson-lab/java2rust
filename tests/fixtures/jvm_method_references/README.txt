Method-reference delivery fixture: ten original callbacks, seven compiled Source
language factories, zero Rust lambda body operations and nine independent rows.
Static parser boxing, String construction, bound String receiver/null creation,
unbound comparator, Paths.get empty varargs, Source caller/loader Class.forName,
missing-class exception and a bound Source callback mutating real JVM storage.
The Source target add(String) algorithm must be selected/lowered in Rust. The
focused reference-creation contract rejects its omission from the closure.

python3 scripts/verify-jvm-component-delivery.py --root "$PWD" --workspace "$FRESH" --cargo-home "$CARGO_HOME" --jdk-home "$JAVA_HOME" --fixture "$PWD/tests/fixtures/jvm_method_references" --oracle-class refprobe.ReferenceOracle --expected-callbacks 10 --expected-functional-bodies 0 --expected-rows 9

This bounded fixture is not whole Commons CLI acceptance. Caller adapters only
invoke translated endpoints/real SAMs/JDK observations; they contain no Source
algorithm or replacement implementation. Oracle classes never enter generated
runtime classpath/definition assets.
