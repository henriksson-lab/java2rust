package acceptance;

import java.io.Serializable;
import java.util.Arrays;
import java.util.BitSet;
import java.util.stream.IntStream;
import org.apache.commons.lang3.util.FluentBitSet;

public final class LangFluentBitSetOracle {
    private static void aliases() {
        BitSet backing = new BitSet(130);
        backing.set(63);
        FluentBitSet owner = new FluentBitSet(backing);
        boolean fluent = owner.set(0).setInclusive(63, 65).flip(64).set(129, true) == owner;
        System.out.println("alias|" + fluent + "|" + (owner.bitSet() == backing)
                + "|" + backing.get(65) + "|" + owner.cardinality() + "|" + owner.length() + "|" + owner.size());
        owner.bitSet().set(64);
        FluentBitSet copy = (FluentBitSet) owner.clone();
        FluentBitSet range = owner.get(63, 66);
        System.out.println("copies|" + owner.equals(copy) + "|" + (owner.hashCode() == copy.hashCode())
                + "|" + (owner != copy) + "|" + (copy.bitSet() != backing)
                + "|" + (range.bitSet() != backing) + "|" + range);
        copy.clear(64).set(130);
        range.flip(1);
        System.out.println("independent|" + owner.get(64) + "|" + owner.get(130)
                + "|" + copy.get(130) + "|" + range.get(1) + "|" + owner.get(64));
        System.out.println("indices|" + owner.nextSetBit(1) + "|" + owner.nextClearBit(63)
                + "|" + owner.previousSetBit(128) + "|" + owner.previousSetBit(-1)
                + "|" + owner.previousClearBit(65));
        System.out.println("bytes|" + Arrays.toString(owner.toByteArray()));
        System.out.println("longs|" + Arrays.toString(owner.toLongArray()));
    }

    private static void operations() {
        FluentBitSet first = new FluentBitSet(0).set(1, 3, 5);
        FluentBitSet second = new FluentBitSet().set(3, 4, 6);
        BitSet mask = new BitSet();
        mask.set(3, 6);
        System.out.println("logical-and|" + first.intersects(second) + "|" + first.intersects(mask)
                + "|" + (first.and(mask) == first) + "|" + first);
        System.out.println("logical-or|" + (first.or(second, new FluentBitSet().set(7)) == first)
                + "|" + first);
        System.out.println("logical-xor|" + (first.xor(second) == first) + "|" + first);
        System.out.println("logical-and-not|" + (first.andNot(second) == first) + "|" + first);
        System.out.println("logical-clear|" + (first.clear(5, 7) == first)
                + "|" + (first.clear(0, 7, 9) == first) + "|" + first.isEmpty());
        System.out.println("marker|" + (((Object) first) instanceof Cloneable)
                + "|" + (((Object) first) instanceof Serializable)
                + "|" + (((Object) null) instanceof Serializable));
    }

    private static void boundaries() {
        FluentBitSet set = new FluentBitSet().set(1);
        try {
            set.setInclusive(0, Integer.MAX_VALUE);
        } catch (IndexOutOfBoundsException error) {
            System.out.println("inclusive-overflow|" + set);
        }
        try {
            set.get(8, 7);
        } catch (IndexOutOfBoundsException error) {
            System.out.println("invalid-range|" + set);
        }
        try {
            set.flip(-1);
        } catch (IndexOutOfBoundsException error) {
            System.out.println("negative-index|" + set);
        }
        try {
            new FluentBitSet((BitSet) null);
        } catch (NullPointerException error) {
            System.out.println("null-backing|" + error.getMessage());
        }
        try {
            new FluentBitSet(-1);
        } catch (NegativeArraySizeException error) {
            System.out.println("negative-capacity|threw");
        }
    }

    private static void stream() {
        BitSet backing = new BitSet();
        FluentBitSet set = new FluentBitSet(backing).set(2, 9, 64);
        IntStream pending = set.stream();
        backing.set(0);
        set.clear(9).set(63);
        System.out.println("stream|" + Arrays.toString(pending.toArray()));
        set.clear();
        System.out.println("empty-stream|" + Arrays.toString(set.stream().toArray()));
    }

    public static void main(String[] args) {
        aliases();
        operations();
        boundaries();
        stream();
    }
}
