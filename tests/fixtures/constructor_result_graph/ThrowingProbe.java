class ThrowingChain {
    static int calls;
    ThrowingChain() { this(1); }
    ThrowingChain(int value) { this((long) value); }
    ThrowingChain(long value) {
        calls++;
        if (value > 0) { throw new IllegalStateException("marker"); }
    }
}
public class ThrowingProbe {
    public static void main(String[] args) {
        try { new ThrowingChain(); }
        catch (IllegalStateException expected) { System.out.println(ThrowingChain.calls); }
    }
}
