import java.io.IOException;
import java.util.function.Consumer;
import java.util.function.ToIntFunction;
import java.util.function.ToIntBiFunction;
import java.util.function.ToLongFunction;
public class UnboundReceiverEffectsProbe {
    interface Base {
        int read();
        int read(int offset);
        int read(String text);
        void touch();
        long wide();
        int checked() throws IOException;
    }
    interface Child extends Base { }
    interface Checked { int apply(Child child) throws IOException; }
    static class Counter implements Child {
        int count;
        public int read() { return ++count; }
        public int read(int offset) { return ++count + offset; }
        public int read(String text) { return ++count + text.length(); }
        public void touch() { ++count; }
        public long wide() { return ((long) ++count) << 33; }
        public int checked() throws IOException { ++count; throw new IOException("checked draw"); }
    }
    static ToIntBiFunction<Child, Integer> escaped() { return Base::read; }
    static ToIntBiFunction<Child, Integer> stored = Base::read;
    static int consume(ToIntBiFunction<Child, Integer> callback, Child child, Integer offset) {
        return callback.applyAsInt(child, offset);
    }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        ToIntBiFunction<Child, Integer> withInt = escaped();
        ToIntBiFunction<Child, String> withText = Base::read;
        Consumer<Child> touch = Base::touch;
        ToLongFunction<Child> wide = Base::wide;
        Checked checked = Base::checked;
        if (counter.count != 0) return 1;
        if (withInt.applyAsInt(child, 10) != 11 || counter.count != 1) return 2;
        if (withText.applyAsInt(child, "abc") != 5 || counter.count != 2) return 3;
        touch.accept(child);
        if (counter.count != 3) return 4;
        if (wide.applyAsLong(child) != (4L << 33) || counter.count != 4) return 5;
        try { checked.apply(child); return 6; }
        catch (IOException expected) { if (!"checked draw".equals(expected.getMessage())) return 7; }
        if (counter.count != 5) return 8;
        try { withInt.applyAsInt(child, null); return 9; }
        catch (NullPointerException expected) { }
        if (counter.count != 5) return 10;
        try { touch.accept(null); return 11; }
        catch (NullPointerException expected) { }
        if (counter.count != 5) return 12;
        ToIntFunction<Child> noArgs = Base::read;
        if (noArgs.applyAsInt(child) != 6 || counter.count != 6) return 13;
        ToIntBiFunction<Child, Integer> localInt = Base::read;
        if (localInt.applyAsInt(child, 1) != 8 || counter.count != 7) return 14;
        if (stored.applyAsInt(child, 2) != 10 || counter.count != 8) return 15;
        if (consume(Base::read, child, 3) != 12 || counter.count != 9) return 16;
        ToIntBiFunction<Child, Integer> castInt = (ToIntBiFunction<Child, Integer>) Base::read;
        if (castInt.applyAsInt(child, 4) != 14 || counter.count != 10) return 17;
        try { localInt.applyAsInt(child, null); return 18; }
        catch (NullPointerException expected) { }
        try { stored.applyAsInt(child, null); return 19; }
        catch (NullPointerException expected) { }
        try { consume(Base::read, child, null); return 20; }
        catch (NullPointerException expected) { }
        try { castInt.applyAsInt(child, null); return 21; }
        catch (NullPointerException expected) { }
        if (counter.count != 10) return 22;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
