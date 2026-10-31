import java.util.function.Supplier;

class FirstErasedFlowPayload {
    int calls;
    public String toString() { return Integer.toString(calls); }
    public int hashCode() {
        calls++;
        return SynchronizedObjectFlowProbe.readCounter(this);
    }
}
class SecondErasedFlowPayload {
    int calls;
    public int hashCode() { calls++; return 100 + calls; }
}
public class SynchronizedObjectFlowProbe {
    static Object stored;
    static Object through(Object value) { return value; }
    static <T> T generic(T value) { return value; }
    static <Object> Object scopedIdentity(Object value) { return value; }
    static void store(Object value) { stored = value; }
    static Object makeErased() { return new FirstErasedFlowPayload(); }
    static FirstErasedFlowPayload makeTyped() { return new FirstErasedFlowPayload(); }
    static int readCounter(Object value) { return ((FirstErasedFlowPayload) value).calls; }
    static int run() {
        Object first = generic(through(makeErased()));
        store(first);
        if (stored != first || first.hashCode() != 1 || stored.hashCode() != 2) return 1;
        if (!stored.toString().equals("2") || !stored.getClass().getName().equals("FirstErasedFlowPayload")) return 7;
        if (!stored.equals(first) || stored.equals(Integer.valueOf(2))) return 8;
        Object second = makeTyped();
        store(generic(scopedIdentity(second)));
        if (stored != second || second.hashCode() != 1) return 2;
        Supplier<Object> callback = () -> new SecondErasedFlowPayload();
        Object captured = callback.get();
        store(through(captured));
        if (stored != captured || stored.hashCode() != 101) return 3;
        Object next = callback.get();
        if (next == captured || next.hashCode() != 101 || captured.hashCode() != 102) return 4;
        store(null);
        if (stored != null || first.hashCode() != 3) return 5;
        store(new SecondErasedFlowPayload());
        if (stored.hashCode() != 101) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
