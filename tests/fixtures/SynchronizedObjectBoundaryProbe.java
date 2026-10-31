class SharedErasedPayload {
    int calls;
    public int hashCode() { calls++; return calls; }
}
public class SynchronizedObjectBoundaryProbe {
    static Object owner = new SharedErasedPayload();
    static Object pass(Object value) { return value; }
    static Object retained() { return owner; }
    static int run() {
        Object first = retained();
        Object second = pass(first);
        if (first != second || second != retained()) return 1;
        if (first.hashCode() != 1 || second.hashCode() != 2) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
