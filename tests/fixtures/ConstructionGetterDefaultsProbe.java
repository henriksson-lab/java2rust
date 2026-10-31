import java.util.Optional;
public class ConstructionGetterDefaultsProbe {
    static Node saved;
    static int observations;
    static class Node {
        Node alias;
        Optional<Node> optional;
        Node(boolean fail) {
            saved = this;
            inspect(this);
            if (fail) throw new IllegalStateException("before-required-writes");
            alias = this;
            optional = Optional.empty();
        }
        Node readAlias() { return alias; }
        Optional<Node> readOptional() { return optional; }
        Node localAlias() { Node local = alias; return local; }
    }
    static void inspect(Node node) {
        Node alias = node.readAlias();
        Node local = node.localAlias();
        Optional<Node> optional = node.readOptional();
        if (alias != null || local != null || optional != null) throw new AssertionError("partial-getter-defaults");
        observations++;
    }
    public static void main(String[] args) {
        Node complete = new Node(false);
        if (observations != 1 || complete.readAlias() != complete || complete.localAlias() != complete || complete.readOptional().isPresent())
            throw new AssertionError("completed-getters");
        boolean caught = false;
        try { new Node(true); } catch (IllegalStateException expected) { caught = true; }
        if (!caught || observations != 2 || saved == complete) throw new AssertionError("published-failure");
        inspect(saved);
        if (observations != 3) throw new AssertionError("postfailure-getter-defaults");
        System.out.println("construction-getter-defaults=0");
    }
}
