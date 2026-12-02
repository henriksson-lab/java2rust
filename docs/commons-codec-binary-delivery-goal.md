# Commons Codec BinaryCodec native delivery

Selected 2026-12-03 after complete RNG client-api delivery (`0bff309`).

Translate the complete `BinaryCodec` class at Commons Codec 1.17.1 commit
`965109705c5236b05011e1c45f47d991abfa521e`, with its exact nine-file production
closure: `binary/BinaryCodec.java`, `BinaryEncoder.java`, `BinaryDecoder.java`,
`Encoder.java`, `Decoder.java`, `EncoderException.java`, `DecoderException.java`,
and the root and binary `package-info.java` files. Paths are relative to
`src/main/java/org/apache/commons/codec/` in the pinned Codec checkout.

This is an incremental slice. The outstanding whole-Codec obligation remains all
80 production files and 128 resources; slice acceptance must not replace it.
Hex, BaseN and other Codec algorithms are outside this goal.

Establish a fresh guarded baseline on an authenticated current normal native
producer and independently compile/census the original Java. Audit actual
generated failures and trace correct rewrites through producers, storage,
signatures and consumers before beginning repairs. Classify local, cross-contract
and representation changes; explain substantial redesign before expanding work.
Keep pinned sources and generated algorithm bodies untouched.

Acceptance requires all nine production files to generate and compile, a complete
declaration audit, no unsupported or placeholder production paths, and independent
original-Java/native-Rust parity. Cover every callable, typed/Object/interface
overloads, all 256 byte values, multiple-element ordering, deterministic randomized
arrays, byte/char/String conversions, incomplete groups, nonbinary characters,
null/empty/invalid types, returned array kinds/content/observable identity and
exception class/message/timing. Build-time Java analysis and a separate original
Java oracle are allowed; delivered programs use no JVM, JNI, Java subprocess or
untranslated Java execution.

Use parallel semantic reviews, focused regression tests and coherent repair
batches. Before widening owned javac observation profiles, perform the complete
newly eligible type census and authenticated protocol-only preparation. Run one
heavy build at a time, monitor disk space and use `/big/temp` for large outputs.
Standalone libtests require `RUST_MIN_STACK=8388608`. Preserve the existing
unverified array-erasure candidate unless independently reviewed and adopted.

Preserve accepted RNG client-api and Ranking behavior with justified checks of
affected contracts. Do not weaken existing correctness gates. Commit compiling,
verified coherent work and repeatable preparation/baseline/parity tooling, with
requirement evidence and explicit limitations. Complete only after the entire
nine-file scope is proved.
