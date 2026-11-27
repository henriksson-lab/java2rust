Reference-returning JVM lambda / Source SAM fixture

Two untouched Java fixture production sources contain ten executable callbacks
and five functional bodies. The separate Java oracle and Rust caller only observe
production APIs and state. Expected nine rows cover creation laziness, dispatch,
mutation, null, named expression return, static-field parameter identity and thrown exception behavior.

Fresh replay (JDK19, established offline Cargo cache and enough disk required):
python3 scripts/verify-jvm-component-delivery.py --root "$PWD" --workspace "$PWD/.tmp/reference-lambdas-fresh" --cargo-home "$CARGO_HOME" --jdk-home "$JAVA_HOME" --fixture "$PWD/tests/fixtures/jvm_reference_lambdas" --oracle-class refprobe.ReferenceLambdaOracle --expected-callbacks 10 --expected-functional-bodies 5 --expected-rows 9

The maintained runner builds/authenticates a normal CLI/regular-rlib producer,
independently compiles original Java and the whole generated Rust fixture crate,
then compares stdout. This bounded fixture is not full Commons CLI acceptance.
Use static field access for calls/NORMAL in the Rust observer. Never substitute
original production classes on the generated runtime classpath.
