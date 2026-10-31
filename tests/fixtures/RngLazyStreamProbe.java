import java.util.function.IntSupplier;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.DoubleStream;
public class RngLazyStreamProbe {
    interface Source {
        int next();
        default IntStream ints() { return IntStream.generate(this::next).sequential(); }
    }
    static class Counter implements Source {
        int count;
        int failAt;
        public int next() {
            int value = ++count;
            if (value == failAt) throw new IllegalStateException("draw failed");
            return value;
        }
    }
    static IntStream escaped(int[] draws) {
        Source source = () -> ++draws[0];
        return source.ints();
    }
    public static int run() {
        Counter counter = new Counter();
        Source source = counter;
        int size = 3;
        IntStream stream = source.ints().limit(size);
        IntStream alias = stream;
        if (counter.count != 0) return 1;
        if (source.next() != 1) return 2;
        int[] values = stream.toArray();
        if (values.length != 3 || values[0] != 2 || values[1] != 3 || values[2] != 4 || counter.count != 4) return 3;
        try { alias.count(); return 4; } catch (IllegalStateException expected) { }
        if (source.ints().limit(0).toArray().length != 0 || counter.count != 4) return 5;
        try { source.ints().limit(-1); return 6; } catch (IllegalArgumentException expected) { if (!"-1".equals(expected.getMessage())) return 16; }
        if (counter.count != 4) return 7;
        try { IntStream.generate((IntSupplier) null); return 8; } catch (NullPointerException expected) { if (expected.getMessage() != null) return 17; }
        Counter failing = new Counter();
        failing.failAt = 2;
        try { failing.ints().limit(4).toArray(); return 9; }
        catch (IllegalStateException expected) { if (!expected.getMessage().equals("draw failed")) return 10; }
        if (failing.count != 2) return 11;
        int[] draws = new int[1];
        IntStream returned = escaped(draws).limit(2);
        if (draws[0] != 0) return 12;
        int[] result = returned.toArray();
        if (result.length != 2 || result[0] != 1 || result[1] != 2 || draws[0] != 2) return 13;
        IntStream closed = source.ints();
        closed.close();
        try { closed.count(); return 14; } catch (IllegalStateException expected) { }
        if (counter.count != 4) return 15;
        long[] longDraws = {Long.MAX_VALUE};
        long[] large = LongStream.generate(() -> ++longDraws[0]).limit(2).toArray();
        if (large.length != 2 || large[0] != Long.MIN_VALUE || large[1] != Long.MIN_VALUE + 1 || longDraws[0] != Long.MIN_VALUE + 1) return 18;
        double[] exact = DoubleStream.generate(() -> -0.0).limit(1).toArray();
        if (exact.length != 1 || Double.doubleToRawLongBits(exact[0]) != Long.MIN_VALUE) return 19;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
