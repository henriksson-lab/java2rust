import java.util.function.DoubleSupplier;
public class InheritedHandleProbe {
    static final class Counter extends inheritedapi.Root {
        int calls;
        protected double next(double x) {
            calls++;
            if (x < 0) { throw new IllegalStateException("negative"); }
            return calls + x;
        }
    }
    public static int run() {
        Counter concrete = new Counter();
        inheritedapi.Root alias = concrete;
        DoubleSupplier saved = alias.make(2);
        if (saved.getAsDouble() != 3 || saved.getAsDouble() != 4 || concrete.calls != 2) { return 1; }
        if (alias.evaluate(3) != 6 || concrete.calls != 3) { return 2; }
        alias = new Counter();
        if (saved.getAsDouble() != 6 || concrete.calls != 4) { return 3; }
        try { concrete.make(-1).getAsDouble(); return 4; }
        catch (IllegalStateException expected) { if (concrete.calls != 5) { return 5; } }
        if (saved.getAsDouble() != 8 || concrete.calls != 6 || alias.evaluate(1) != 2) { return 6; }
        if (concrete.plain(7) != 8) { return 7; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
