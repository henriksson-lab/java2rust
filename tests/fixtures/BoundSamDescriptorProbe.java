import java.util.function.ToIntFunction;
public class BoundSamDescriptorProbe {
    static class Counter {
        int count;
        int read(int offset) { return ++count + offset; }
        int read(String text) { return ++count + text.length(); }
    }
    static ToIntFunction<Integer> escaped(Counter counter) { return counter::read; }
    public static int run() {
        Counter counter = new Counter();
        Counter receiver = counter;
        ToIntFunction<Integer> callback = escaped(receiver);
        receiver = null;
        if (counter.count != 0) return 1;
        if (callback.applyAsInt(5) != 6 || counter.count != 1) return 2;
        try { callback.applyAsInt(null); return 3; }
        catch (NullPointerException expected) { }
        if (counter.count != 1) return 4;
        if (callback.applyAsInt(7) != 9 || counter.count != 2) return 5;
        try { escaped(null); return 6; }
        catch (NullPointerException expected) { }
        if (counter.count != 2) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
