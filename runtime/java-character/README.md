# Native Java char identifier property

`data/jdk19-identifier-part-char.bin` records all 65,536 results of the pinned JDK19 `Character.isJavaIdentifierPart(char)` overload. Bit `unit & 7` of byte `unit >> 3` represents one UTF16 code unit. The provenance records the development oracle and JDK class hashes.

Production uses the identical bitmap embedded in `src/java_text.rs`; it performs no Java execution or resource lookup. This table does not implement the separate `int` code-point overload.

Run `python3 scripts/update-java-identifier-char-data.py --check` to verify the immutable data and embedded Rust without Java. Regeneration is development preparation only: pass `--regenerate --jdk-home /path/to/pinned/jdk19`. It checks the original class hashes before and after the oracle, then requires the exact pinned data hash before updating the embedded constant.
