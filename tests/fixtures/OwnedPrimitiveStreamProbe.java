import java.util.Arrays;
import java.util.function.DoubleToLongFunction;
import java.util.function.ToLongFunction;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class OwnedPrimitiveStreamProbe {
    interface Draw { long next(); }
    static class Counter implements Draw {
        long count;
        public long next() { return ++count; }
        long map(Draw value) { return value.next(); }
    }
    static Stream<Draw> escaped(Counter value) {
        return Stream.<Draw>generate(() -> value).limit(2);
    }
    static class Shadow {
        static class Arrays {
            static int calls;
            static LongStream stream(long[] ignored) { calls++; return LongStream.generate(() -> 9L).limit(1); }
        }
        static long check() { return Arrays.stream(new long[]{1, 1, 2}).distinct().count(); }
    }
    static LongStream mapped(Stream<Draw> source) { return source.mapToLong(Draw::next); }
    static long sum(LongStream source) { return source.sum(); }
    static long[] array(LongStream source) { return source.toArray(); }
    public static int run() {
        double[] values = {-0.0, Double.longBitsToDouble(0x7ff8000000000042L), 1.25};
        DoubleStream doubles = Arrays.stream(values);
        LongStream bits = doubles.mapToLong(Double::doubleToRawLongBits);
        long[] raw = array(bits);
        if (raw.length != 3 || raw[0] != Long.MIN_VALUE || raw[1] != 0x7ff8000000000042L || raw[2] != Double.doubleToRawLongBits(1.25)) return 1;
        long[] rawAlias = raw;
        rawAlias[1] = 9;
        if (raw[1] != 9) return 23;
        try { doubles.count(); return 2; } catch (IllegalStateException expected) { }
        long[] arraySource = {6, 7};
        LongStream arrayStream = Arrays.stream(arraySource);
        long[] returned = array(arrayStream);
        long[] returnedAlias = returned;
        returnedAlias[0] = 99;
        if (returned[0] != 99 || arraySource[0] != 6) return 24;
        arraySource[1] = 55;
        if (returned[1] != 7) return 25;
        try { array(arrayStream); return 26; } catch (IllegalStateException expected) { }
        long[] emptyFirst = array(LongStream.generate(() -> 3L).limit(0));
        long[] emptySecond = array(LongStream.generate(() -> 3L).limit(0));
        if (emptyFirst.length != 0 || emptySecond.length != 0) return 27;
        if (emptyFirst == emptySecond) return 28;
        Counter counter = new Counter();
        Stream<Draw> source = escaped(counter);
        LongStream numbers = mapped(source);
        if (counter.count != 0) return 3;
        counter.next();
        if (sum(numbers) != 5 || counter.count != 3) return 4;
        try { source.count(); return 5; } catch (IllegalStateException expected) { }
        Counter closeCounter = new Counter();
        Stream<Draw> middle = escaped(closeCounter);
        LongStream linked = middle.mapToLong(Draw::next);
        middle.close();
        if (linked.sum() != 3 || closeCounter.count != 2) return 6;
        Stream<Draw> closed = Stream.<Draw>generate(() -> counter);
        LongStream rootChild = closed.limit(2).mapToLong(Draw::next);
        closed.close();
        try { rootChild.sum(); return 7; } catch (IllegalStateException expected) { }
        if (counter.count != 3) return 22;
        Stream<Draw> valid = escaped(counter);
        ToLongFunction<Draw> absent = null;
        try { valid.mapToLong(absent); return 8; } catch (NullPointerException expected) { }
        if (valid.count() != 2 || counter.count != 3) return 9;
        Counter missing = null;
        Stream<Draw> bound = escaped(counter);
        try { bound.mapToLong(missing::map); return 10; } catch (NullPointerException expected) { }
        if (bound.count() != 2) return 11;
        int[] calls = {0};
        Counter failingCounter = new Counter();
        try {
            escaped(failingCounter).mapToLong(value -> {
                if (++calls[0] == 2) throw new IllegalArgumentException("mapper");
                return value.next();
            }).sum();
            return 12;
        } catch (IllegalArgumentException expected) { }
        if (calls[0] != 2 || failingCounter.count != 1) return 13;
        long[] changing = {1, 1, 2};
        LongStream unique = Arrays.stream(changing).distinct();
        changing[2] = 1;
        if (unique.count() != 1) return 14;
        long[] duplicate = {4, 4, -2, 4, -2, 8};
        long[] distinct = Arrays.stream(duplicate).distinct().toArray();
        if (distinct.length != 3 || distinct[0] != 4 || distinct[1] != -2 || distinct[2] != 8) return 15;
        int[] ints = {1, 1, 2};
        if (Arrays.stream(ints).distinct().map(value -> value + 1).sum() != 5) return 16;
        long[] wrapping = {Long.MAX_VALUE, 1};
        if (Arrays.stream(wrapping).map(value -> value).sum() != Long.MIN_VALUE) return 17;
        DoubleToLongFunction absentPrimitive = null;
        DoubleStream primitive = DoubleStream.generate(() -> -0.0).limit(1);
        try { primitive.mapToLong(absentPrimitive); return 18; } catch (NullPointerException expected) { }
        if (primitive.mapToLong(Double::doubleToRawLongBits).sum() != Long.MIN_VALUE) return 19;
        if (Shadow.check() != 1 || Shadow.Arrays.calls != 1) return 20;
        try { array(null); return 21; } catch (NullPointerException expected) { }
        final long[] callbackValues = {1, 2, 3};
        LongStream callbackStream = Arrays.stream(callbackValues).map(value -> {
            if (value == 1) callbackValues[2] = 9;
            return value;
        });
        if (callbackValues[2] != 3) return 29;
        if (callbackStream.sum() != 12) return 30;
        long[] originalArray = {2, 3};
        long[] originalAlias = originalArray;
        LongStream retainedArray = Arrays.stream(originalArray);
        originalArray = new long[]{100, 200};
        originalAlias[1] = 7;
        if (retainedArray.sum() != 9 || originalArray[1] != 200) return 31;
        final int[] sizedDraws = {0};
        final long[] sizedSource = {1, 2, 3};
        LongStream sizedArray = Arrays.stream(sizedSource).map(value -> {
            sizedDraws[0]++;
            return value + 1;
        });
        sizedSource[0] = 9;
        if (sizedArray.count() != 3 || sizedDraws[0] != 0) return 32;
        int[] changingInts = {1, 2};
        IntStream retainedInts = Arrays.stream(changingInts).map(value -> value);
        changingInts[1] = 7;
        if (retainedInts.sum() != 8) return 33;
        double[] changingDoubles = {1.0, 2.0};
        LongStream retainedDoubles = Arrays.stream(changingDoubles).mapToLong(value -> (long)value);
        changingDoubles[1] = 7.0;
        if (retainedDoubles.sum() != 8) return 34;
        long[] nullArray = null;
        try { Arrays.stream(nullArray); return 35; } catch (NullPointerException expected) { }
        final long[] throwingSource = {1, 2, 3};
        final int[] throwingDraws = {0};
        LongStream throwingArray = Arrays.stream(throwingSource).map(value -> {
            throwingDraws[0]++;
            if (value == 2) throw new IllegalArgumentException("array mapper");
            return value;
        });
        if (throwingDraws[0] != 0) return 36;
        try { throwingArray.sum(); return 37; } catch (IllegalArgumentException expected) { }
        if (throwingDraws[0] != 2) return 38;
        throwingSource[2] = 9;
        if (throwingSource[2] != 9) return 39;
        try { throwingArray.count(); return 40; } catch (IllegalStateException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
