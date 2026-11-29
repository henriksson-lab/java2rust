import java.util.function.Consumer;

public class NativeCallbackCaptureArrayProbe {
    static class Node {
        int value;
        Node(int value) { this.value = value; }
    }
    static class Line {
        Consumer<Node> handler;
        int reads;
        Line(Consumer<Node> handler) { this.handler = handler; }
        int read() { reads++; return reads; }
        void fire(Node node) { handler.accept(node); }
        static Builder builder() { return new Builder(); }
        static class Builder {
            static final Consumer<Node> DEFAULT = node -> { };
            Consumer<Node> handler = DEFAULT;
            Builder setHandler(Consumer<Node> handler) { this.handler = handler; return this; }
            Line build() { return new Line(handler); }
        }
    }
    public static int run() {
        Line[] line = {null};
        int[] calls = {0};
        Node original = new Node(10);
        IllegalStateException sentinel = new IllegalStateException("retained callback");
        line[0] = Line.builder().setHandler(node -> {
            calls[0]++;
            if (node != original) throw new AssertionError("identity");
            node.value++;
            if (line[0].read() != calls[0]) throw new AssertionError("reentry");
            throw sentinel;
        }).build();
        Line alias = line[0];
        for (int i = 0; i < 2; i++) {
            try { alias.fire(original); return 1; }
            catch (IllegalStateException actual) { if (actual != sentinel) return 2; }
        }
        if (alias != line[0] || calls[0] != 2 || alias.reads != 2 || original.value != 12) return 3;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
