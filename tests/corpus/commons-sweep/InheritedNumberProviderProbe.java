public class InheritedNumberProviderProbe {
    public static class Generic<T> extends java.lang.Number {
        private T payload;
        protected int value;
        protected int reads;
        Generic(T payload, int value) { this.payload = payload; this.value = value; }
        public int intValue() { reads++; return value; }
        public long longValue() { return intValue(); }
        public float floatValue() { reads++; return value; }
        public double doubleValue() { reads++; return value; }
    }
    public static class Leaf extends Generic<String> {
        Leaf(int value) { super("payload", value); }
        public int intValue() { return super.intValue() + 3; }
    }
    public static <T> Generic<T> generic(T payload) {
        Generic<T> owner = new Generic<T>(payload, 17);
        Generic<T> alias = owner;
        alias.value = 19;
        return owner;
    }
    public static Leaf leaf() {
        Leaf owner = new Leaf(5);
        Leaf alias = owner;
        alias.value = 7;
        return owner;
    }
    public static <T> int genericReads(Generic<T> owner) { return owner.reads; }
    public static int leafReads(Leaf owner) { return owner.reads; }
}
