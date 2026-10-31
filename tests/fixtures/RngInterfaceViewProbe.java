import java.util.function.LongSupplier;
public class RngInterfaceViewProbe {
    interface ReadonlySource {
        long read();
        default long pair() { return Support.pair(this); }
    }
    interface BaseSource {
        long step();
        default long twice() { return Support.twice(this); }
        default LongSupplier later() { return this::step; }
    }
    interface JumpSource extends BaseSource {
        void skip();
        default long roundTrip() { return Support.twice(this); }
    }
    static class State implements JumpSource {
        long count;
        public long step() { return ++count; }
        public void skip() { count += 10; }
    }
    static class Support {
        static long pair(ReadonlySource source) { return source.read() + source.read(); }
        static long twice(BaseSource source) { return source.step() + source.step(); }
    }
    public static int run() {
        State state = new State();
        JumpSource child = state;
        BaseSource parent = child;
        LongSupplier later = child.later();
        if (state.count != 0) return 1;
        if (parent.twice() != 3 || state.count != 2) return 2;
        if (later.getAsLong() != 3 || state.count != 3) return 3;
        child.skip();
        if (child.twice() != 29 || state.count != 15) return 4;
        if (child.roundTrip() != 33 || state.count != 17) return 5;
        if (later.getAsLong() != 18 || state.count != 18) return 6;
        ReadonlySource fixed = () -> 7;
        if (fixed.pair() != 14) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
