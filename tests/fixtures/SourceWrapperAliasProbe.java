public class SourceWrapperAliasProbe {
    static final StringBuilder order = new StringBuilder();
    static Resource published;
    static final class Resource implements AutoCloseable {
        int value;
        Resource() { published = this; }
        public void close() { order.append("A"); value++; }
    }
    static final class Wrapper implements AutoCloseable {
        final Resource held;
        Wrapper(Resource held) { this.held = held; }
        public void close() { if (held != published) throw new AssertionError(); held.value += 7; order.append("B"); }
    }
    public static void main(String[] args) {
        try (Resource first = new Resource(); Wrapper second = new Wrapper(first)) { }
        if (!order.toString().equals("BA") || published.value != 8) throw new AssertionError(order.toString());
        System.out.println("source-wrapper-alias=ok");
    }
}
