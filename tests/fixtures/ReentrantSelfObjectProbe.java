import java.util.function.Supplier;

public class ReentrantSelfObjectProbe {
    int calls;
    public int hashCode() { calls++; return 17; }
    public String toString() { calls++; return Integer.toString(bridge(this)); }
    Object reference() { return this; }
    Object castReference() { return (Object) this; }
    Supplier<Object> escaped() { return () -> this; }
    static int bridge(Object value) { return value.hashCode(); }
    static int run() {
        ReentrantSelfObjectProbe original = new ReentrantSelfObjectProbe();
        Object value = original;
        if (!value.toString().equals("17")) return 1;
        if (original.calls != 2) return 2;
        if (value.hashCode() != 17 || original.calls != 3) return 3;
        if (original.reference() != value || original.castReference() != value) return 4;
        Supplier<Object> callback = original.escaped();
        if (callback.get() != value || callback.get() != value) return 5;
        if (bridge(original.castReference()) != 17 || original.calls != 4) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
