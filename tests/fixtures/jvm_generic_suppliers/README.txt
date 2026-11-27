Generic Supplier and scoped type-parameter fixture.
Original source has nine callbacks and four functional bodies. The separate Java
oracle/Rust caller observe factory creation, null and String-bounded null results,
generic conditional transport, a concrete value and exactly-once state mutation
when invoking an escaped generic Supplier. Expected seven rows. No original
production/oracle classes may be available on the generated runtime classpath.

Fresh replay:
python3 scripts/verify-jvm-component-delivery.py --root "$PWD" --workspace "$PWD/.tmp/generic-suppliers-fresh" --cargo-home "$CARGO_HOME" --jdk-home "$JAVA_HOME" --fixture "$PWD/tests/fixtures/jvm_generic_suppliers" --oracle-class genericprobe.GenericSupplierOracle --expected-callbacks 9 --expected-functional-bodies 4 --expected-rows 7
This bounded fixture does not prove full Commons CLI converter closure.
