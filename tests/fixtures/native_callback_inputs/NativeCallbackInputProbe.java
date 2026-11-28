import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

public final class NativeCallbackInputProbe {
    static final class Node {
        int value;
        Node(int value) { this.value = value; }
        int read() { return value; }
    }
    static final class Sentinel extends RuntimeException {
        Sentinel() { super("source-sentinel"); }
    }
    static int maps;
    static int calls;
    static int reads;
    static int referenceCalls;
    static Node observed;
    static Node captureOwner;
    static Consumer<Node> retained;
    static Consumer<Node> reference;
    static Sentinel sentinel;

    static void check(boolean condition) {
        if (!condition) throw new AssertionError("native callback input");
    }
    static int read(Node node) { reads++; return node.read(); }
    static void install() {
        Node captured = captureOwner;
        retained = node -> {
            check(captured == captureOwner);
            captured.value++;
            calls++;
            if (node == null) { observed = null; return; }
            observed = node;
            node.value++;
            check(read(observed) == node.value);
            if (node.value == 3) throw sentinel;
        };
    }
    static void consumeReference(Node node) {
        referenceCalls++;
        if (node != null) node.value += 10;
    }
    public static int run() {
        maps = 0;
        calls = 0;
        reads = 0;
        referenceCalls = 0;
        observed = null;
        sentinel = new Sentinel();
        List<Node> values = new ArrayList<Node>();
        values.add(null);
        Node streamed = new Node(6);
        values.add(streamed);
        int maximum = values.stream().map(node -> {
            maps++;
            return node == null ? -7 : node.value;
        }).max(Integer::compareTo).orElse(-100);
        if (maximum != 6 || maps != 2 || streamed.value != 6) return 1;

        maps = 0;
        boolean nullFailure = false;
        try {
            values.stream().map(node -> {
                maps++;
                return node.value;
            }).max(Integer::compareTo).orElse(-100);
        } catch (NullPointerException expected) { nullFailure = true; }
        if (!nullFailure || maps != 1 || streamed.value != 6) return 2;

        captureOwner = new Node(100);
        install();
        Consumer<Node> alias = retained;
        if (alias != retained) return 8;
        retained.accept(null);
        if (calls != 1 || observed != null || reads != 0) return 3;
        Node node = new Node(0);
        Node same = node;
        alias.accept(node);
        retained.accept(same);
        if (calls != 3 || reads != 2 || observed != node || same.value != 2) return 4;
        boolean sameFailure = false;
        try { alias.accept(node); }
        catch (Sentinel actual) { sameFailure = actual == sentinel; }
        if (!sameFailure || calls != 4 || reads != 3 || observed != same || same.value != 3) return 5;
        retained.accept(null);
        if (calls != 5 || reads != 3 || observed != null || captureOwner.value != 105) return 6;

        reference = NativeCallbackInputProbe::consumeReference;
        Consumer<Node> referenceAlias = reference;
        referenceAlias.accept(null);
        reference.accept(same);
        if (referenceCalls != 2 || same.value != 13 || node != same) return 7;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
