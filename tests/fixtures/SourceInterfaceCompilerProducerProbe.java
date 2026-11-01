public class SourceInterfaceCompilerProducerProbe {
    public interface Parent { int touch(int delta); }
    public interface Child extends Parent { }
    static final class Node implements Child {
        int value;
        Node(int value) { this.value = value; }
        public int touch(int delta) { value += delta; return value; }
    }
    static int calls;
    public static Object eraseRequired(Child child) { return child; }
    public static Object eraseMaybe(Child child) { return child; }
    public static Object bounce(Object value) { return value; }
    public static Object fresh(int value) { return eraseRequired(new Node(value)); }
    public static Object forwarded(int value) { Object first = fresh(value); return bounce(first); }
    public static Object some(int value) { return eraseMaybe(new Node(value)); }
    public static Object none() { return eraseMaybe(null); }
    static Child produce(boolean fail) {
        calls++;
        if (fail) throw new IllegalStateException("producer");
        return new Node(31);
    }
    public static Object once(boolean fail) { return eraseRequired(produce(fail)); }
    public static int calls() { return calls; }
    public static void main(String[] args) {
        Child child = new Node(7);
        Parent parent = child;
        Object first = eraseRequired(child);
        if (first != child || bounce(first) != child) throw new AssertionError("identity");
        if (child.touch(4) != 11 || parent.touch(0) != 11) throw new AssertionError("alias-state");
        if (eraseMaybe(child) != first || eraseMaybe(null) != null) throw new AssertionError("nullable-input");
        if (some(19) == null || none() != null || forwarded(23) == null) throw new AssertionError("nullable-result");
        int before = calls();
        if (once(false) == null || calls() != before + 1) throw new AssertionError("success-once");
        boolean caught = false;
        try { once(true); } catch (IllegalStateException expected) { caught = true; }
        if (!caught || calls() != before + 2) throw new AssertionError("throw-once");
        System.out.println("source-interface-compiler=ok");
    }
}
