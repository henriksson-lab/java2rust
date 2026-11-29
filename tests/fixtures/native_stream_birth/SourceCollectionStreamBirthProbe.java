import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

public class SourceCollectionStreamBirthProbe {
    static class Node {
        int value;
        Node(int value) { this.value = value; }
    }
    static List<Node> values;
    static Node original;
    static Node observed;
    static int sourceCalls;
    static int mapCalls;
    static int nullCalls;
    static IllegalStateException sourceFailure;

    static List<Node> source() {
        sourceCalls++;
        if (sourceFailure != null) throw sourceFailure;
        return values;
    }
    static Stream<Node> born() { return source().stream(); }

    public static int run() {
        sourceCalls = 0;
        mapCalls = 0;
        nullCalls = 0;
        sourceFailure = null;
        observed = null;
        original = new Node(10);
        values = new ArrayList<>();
        values.add(null);
        values.add(original);
        values.add(original);

        Stream<Node> stored = born();
        if (sourceCalls != 1 || mapCalls != 0 || nullCalls != 0) return 1;
        int maximum = stored.map(node -> {
            mapCalls++;
            if (node == null) { nullCalls++; return -100; }
            observed = node;
            node.value++;
            return node.value;
        }).max(Integer::compareTo).orElse(-200);
        if (maximum != 12 || mapCalls != 3 || nullCalls != 1 || sourceCalls != 1)
            return 2;
        if (observed != original || original.value != 12 || values.get(1) != original || values.get(2) != original)
            return 3;

        int inline = source().stream().map(node -> {
            mapCalls++;
            if (node == null) { nullCalls++; return -100; }
            observed = node;
            node.value++;
            return node.value;
        }).max(Integer::compareTo).orElse(-200);
        if (inline != 14 || sourceCalls != 2 || mapCalls != 6 || nullCalls != 2 || observed != original || original.value != 14)
            return 4;

        Stream<Node> raw = born();
        if (sourceCalls != 3 || mapCalls != 6) return 5;
        Stream<Integer> pending = raw.map(node -> {
            mapCalls++;
            return node.value;
        });
        if (sourceCalls != 3 || mapCalls != 6) return 6;
        try {
            pending.max(Integer::compareTo).orElse(-200);
            return 7;
        } catch (NullPointerException expected) {
            if (sourceCalls != 3 || mapCalls != 7 || original.value != 14) return 8;
        }

        values = new ArrayList<>();
        Stream<Node> empty = born();
        if (sourceCalls != 4 || mapCalls != 7) return 9;
        int fallback = empty.map(node -> {
            mapCalls++;
            return node.value;
        }).max(Integer::compareTo).orElse(-321);
        if (fallback != -321 || sourceCalls != 4 || mapCalls != 7) return 10;

        values = null;
        try {
            Stream<Node> absent = born();
            return 11;
        } catch (NullPointerException expected) {
            if (sourceCalls != 5 || mapCalls != 7) return 12;
        }
        IllegalStateException sentinel = new IllegalStateException("source-before-stream");
        sourceFailure = sentinel;
        try {
            Stream<Node> failed = born();
            return 13;
        } catch (IllegalStateException actual) {
            if (actual != sentinel || sourceCalls != 6 || mapCalls != 7) return 14;
        }
        sourceFailure = null;
        return observed == original && original.value == 14 ? 0 : 15;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
