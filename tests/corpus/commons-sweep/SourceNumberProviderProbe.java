import java.util.function.IntSupplier;

public class SourceNumberProviderProbe {
    public static class Mutable extends java.lang.Number {
        private int value;
        private int reads;
        private boolean fail;
        private IntSupplier hook;
        Mutable(int value) { this.value = value; }
        public int intValue() {
            reads++;
            if (fail) throw new IllegalStateException("numeric read");
            return value;
        }
        public long longValue() { reads++; return value; }
        public float floatValue() { reads++; return value; }
        public double doubleValue() { reads++; return value; }
        public byte byteValue() {
            reads++;
            return (byte) ((hook == null ? value : hook.getAsInt()) + 1);
        }
    }
    public static Mutable make(int value) {
        Mutable owner = new Mutable(value);
        Mutable alias = owner;
        alias.value = value;
        return owner;
    }
    public static void assign(Mutable owner, int value) { owner.value = value; }
    public static int reads(Mutable owner) { return owner.reads; }
    public static void reenter(Mutable owner) { owner.hook = () -> owner.intValue(); }
    public static void fail(Mutable owner) { owner.fail = true; }
}
