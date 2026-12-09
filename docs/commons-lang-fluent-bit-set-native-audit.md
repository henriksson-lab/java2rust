# Commons Lang 3.17.0 FluentBitSet Native audit

The source selection uses the ISO-8859-1 `FluentBitSet.java` and
`package-info.java` files at commit
`29ccc7665f3bc5d84155a3092ab2209a053324e6`. No runtime resources
or third-party libraries are in the closure.

Both complete translations compiled using authenticated CLI
`7bb1cd203d857eb26c31acb2ba5dc3af827eb6cdd97046b4ae26f3aa49f1bc0f`
and regular library
`b44065144ac485d04620589f4bf31e95b2685230c92ff274ae05d884cb2537d6`.
The original Java witnesses used JDK 19.0.2 with Java 8 source compatibility.
The translated observer matched all 19 Java rows at stdout SHA-256
`640a3a39aa9b25440b7ce6d3246ca044712b7f524be38af00eacd351cb92c555`.
The standalone Rust observer called the production crate directly and matched six
null-ingress rows at SHA-256
`ece3bce3c5074b68bb1c582b456f2b7ed2b0c7ece48ac8e68cd13cc9f92e709c`.
Both had empty stderr and used `RUST_MIN_STACK=8388608`. Their native
executables linked the system C runtime and unwind support.

The selected observer is available as `lang-fluent-bit-set` in
`scripts/verify-commons-statistics-ranking.py`. For the standalone ingress
probe, compile `FluentBitSetNullOracle.java` with the exact production sources,
then build `lang_fluent_bit_set_ingress.rs` with the exact standalone generated
crate as its `translated` dependency. The standalone probe also checks all
five source peer overloads, constructor null, empty packs and fluent identity.

The stock Native BitSet handle retains shared aliases. Clone and range
extraction allocate independent sets. The stream retains its source and reads
the traversal fence at terminal evaluation. Cloneable and Serializable are
class ancestry metadata. `serialVersionUID = 1L` is Java serialization
metadata. Java object-stream encoding requires a serialization provider.
An untranslated BitSet subclass can override methods reached through the
constructor, `bitSet()`, and logical operations. Use a stock BitSet or deploy
a linked Native provider implementing the required virtual operation set.

## Original declaration dispositions

The package file retains its namespace and documentation metadata.
The table accounts for all 47 explicit declarations in the source class.

| Source line | Java declaration | Original erased descriptor | Native disposition |
| --- | --- | --- | --- |
| 31 | `FluentBitSet` | `Lorg/apache/commons/lang3/util/FluentBitSet;` | emitted reference facade with class metadata |
| 33 | `serialVersionUID` | `J` | Java serialization metadata |
| 38 | `bitSet` | `Ljava/util/BitSet;` | Instance field `bit_set` |
| 43 | `<init>` | `()V` | `FluentBitSet::new` |
| 52 | `<init>` | `(Ljava/util/BitSet;)V` | `FluentBitSet::new_bit_set` |
| 63 | `<init>` | `(I)V` | `FluentBitSet::new_int` |
| 75 | `and` | `(Ljava/util/BitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::and_bit_set_with_outer` |
| 88 | `and` | `(Lorg/apache/commons/lang3/util/FluentBitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::and_fluent_bit_set_with_outer` |
| 99 | `andNot` | `(Ljava/util/BitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::and_not_bit_set_with_outer` |
| 110 | `andNot` | `(Lorg/apache/commons/lang3/util/FluentBitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::and_not_fluent_bit_set_with_outer` |
| 120 | `bitSet` | `()Ljava/util/BitSet;` | `FluentBitSet::bit_set` |
| 129 | `cardinality` | `()I` | `FluentBitSet::cardinality` |
| 138 | `clear` | `()Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::clear_with_outer` |
| 150 | `clear` | `([I)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::clear_int_array_varargs_with_outer` |
| 164 | `clear` | `(I)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::clear_int_with_outer` |
| 179 | `clear` | `(II)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::clear_int_int_with_outer` |
| 191 | `clone` | `()Ljava/lang/Object;` | `FluentBitSet::clone` |
| 196 | `equals` | `(Ljava/lang/Object;)Z` | `FluentBitSet::equals_with_outer` |
| 215 | `flip` | `(I)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::flip_int_with_outer` |
| 230 | `flip` | `(II)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::flip_int_int_with_outer` |
| 243 | `get` | `(I)Z` | `FluentBitSet::get_int` |
| 257 | `get` | `(II)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::get_int_int` |
| 261 | `hashCode` | `()I` | `FluentBitSet::hash_code` |
| 273 | `intersects` | `(Ljava/util/BitSet;)Z` | `FluentBitSet::intersects_bit_set` |
| 284 | `intersects` | `(Lorg/apache/commons/lang3/util/FluentBitSet;)Z` | `FluentBitSet::intersects_fluent_bit_set` |
| 293 | `isEmpty` | `()Z` | `FluentBitSet::is_empty` |
| 303 | `length` | `()I` | `FluentBitSet::length` |
| 314 | `nextClearBit` | `(I)I` | `FluentBitSet::next_clear_bit` |
| 339 | `nextSetBit` | `(I)I` | `FluentBitSet::next_set_bit` |
| 351 | `or` | `(Ljava/util/BitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::or_bit_set_with_outer` |
| 364 | `or` | `([Lorg/apache/commons/lang3/util/FluentBitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::or_fluent_bit_set_array_varargs_with_outer` |
| 379 | `or` | `(Lorg/apache/commons/lang3/util/FluentBitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::or_fluent_bit_set_with_outer` |
| 392 | `previousClearBit` | `(I)I` | `FluentBitSet::previous_clear_bit` |
| 414 | `previousSetBit` | `(I)I` | `FluentBitSet::previous_set_bit` |
| 425 | `set` | `([I)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_int_array_varargs_with_outer` |
| 439 | `set` | `(I)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_int_with_outer` |
| 452 | `set` | `(IZ)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_int_boolean_with_outer` |
| 467 | `set` | `(II)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_int_int_with_outer` |
| 483 | `set` | `(IIZ)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_int_int_boolean_with_outer` |
| 498 | `setInclusive` | `(II)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::set_inclusive_with_outer` |
| 509 | `size` | `()I` | `FluentBitSet::size` |
| 526 | `stream` | `()Ljava/util/stream/IntStream;` | `FluentBitSet::stream` |
| 545 | `toByteArray` | `()[B` | `FluentBitSet::to_byte_array` |
| 564 | `toLongArray` | `()[J` | `FluentBitSet::to_long_array` |
| 568 | `toString` | `()Ljava/lang/String;` | `FluentBitSet::to_string` |
| 586 | `xor` | `(Ljava/util/BitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::xor_bit_set_with_outer` |
| 604 | `xor` | `(Lorg/apache/commons/lang3/util/FluentBitSet;)Lorg/apache/commons/lang3/util/FluentBitSet;` | `FluentBitSet::xor_fluent_bit_set_with_outer` |
