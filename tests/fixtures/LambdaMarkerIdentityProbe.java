import java.util.function.Supplier;

public class LambdaMarkerIdentityProbe {
    interface Marker {}
    static final class State implements Marker {}
    static Supplier<Marker> factory() { return () -> new Marker() {}; }
    static void restore(Marker value) {
        if (value == null) throw new NullPointerException("state");
        if (!(value instanceof State)) throw new IllegalArgumentException("state");
    }
    static int wrong(Marker value) {
        try { restore(value); return 1; }
        catch (IllegalArgumentException expected) { return 0; }
    }
    public static int run() {
        Supplier<Marker> factory = factory();
        Marker first = factory.get();
        Marker alias = first;
        Marker second = factory.get();
        if (first == second || first != alias) return 1;
        Object erased = first;
        if (!erased.equals(alias) || erased.equals(second)) return 2;
        if (first.getClass() != second.getClass()) return 3;
        int hash = erased.hashCode();
        if (hash != alias.hashCode() || hash != erased.hashCode()) return 4;
        if (first instanceof State) return 5;
        restore(new State());
        if (wrong(first) != 0) return 6;
        try { restore(null); return 7; }
        catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
