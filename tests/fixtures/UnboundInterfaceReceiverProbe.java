import java.util.function.ToIntFunction;
import java.io.IOException;
public class UnboundInterfaceReceiverProbe {
    interface Base { int read(); int checked() throws IOException; }
    interface Checked { int apply(Child child) throws IOException; }
    interface Child extends Base { default int adjusted() { return read() + 10; } }
    static class Counter implements Child {
        int count;
        public int read() { return ++count; }
        public int checked() throws IOException { ++count; throw new IOException("checked draw"); }
    }
    static ToIntFunction<Child> escaped() { return Base::read; }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        ToIntFunction<Child> inherited = Base::read;
        ToIntFunction<Child> returned = escaped();
        if (counter.count != 0) return 1;
        if (inherited.applyAsInt(child) != 1 || counter.count != 1) return 2;
        if (returned.applyAsInt(child) != 2 || counter.count != 2) return 3;
        ToIntFunction<Child> local = Child::adjusted;
        if (local.applyAsInt(child) != 13 || counter.count != 3) return 4;
        try { inherited.applyAsInt(null); return 5; }
        catch (NullPointerException expected) { }
        if (counter.count != 3) return 6;
        Base parent = child;
        if (parent.read() != 4 || counter.count != 4) return 7;
        Checked checked = Base::checked;
        try { checked.apply(child); return 8; }
        catch (IOException expected) { if (!"checked draw".equals(expected.getMessage())) return 9; }
        if (counter.count != 5 || parent.read() != 6 || counter.count != 6) return 10;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
