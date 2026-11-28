import java.util.function.Consumer;

public final class NativeObjectConsumerInputProbe {
    static final class Node {
        int value;
        Node(int value) { this.value = value; }
        int read() { return value; }
    }
    static final class Actor implements Consumer<Node> {
        Node observed;
        int calls;
        public void accept(Node node) {
            calls++;
            observed = node;
            if (node != null) {
                node.value++;
                if (read(shared.observed) != node.value) throw new AssertionError("same owner reentry");
            }
        }
    }
    static Actor shared;
    static Consumer<Node> callback;
    static int reads;
    static int read(Node node) { reads++; return node.read(); }
    public static int run() {
        shared = new Actor();
        reads = 0;
        callback = shared;
        Consumer<Node> alias = callback;
        if (alias != callback) return 1;
        alias.accept(null);
        if (shared.calls != 1 || shared.observed != null || reads != 0) return 2;
        Node node = new Node(10);
        callback.accept(node);
        alias.accept(node);
        if (shared.calls != 3 || shared.observed != node || node.value != 12 || reads != 2) return 3;
        callback.accept(null);
        if (shared.calls != 4 || shared.observed != null || node.value != 12 || reads != 2) return 4;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
