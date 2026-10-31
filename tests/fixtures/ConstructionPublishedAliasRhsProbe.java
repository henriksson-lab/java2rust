public class ConstructionPublishedAliasRhsProbe {
    static Node published;
    static int calls;
    static class Node {
        Node alias;
        int value;
        Node() {
            published = this;
            alias = this;
            value = callback();
            value += compoundCallback();
        }
        int read() { return value; }
        void set(int value) { this.value = value; }
    }
    static int callback() {
        calls++;
        if (published.alias != published || published.read() != 0) throw new AssertionError("initial-state");
        published.set(7);
        return 9;
    }
    static int compoundCallback() {
        calls++;
        if (published.read() != 9) throw new AssertionError("old-field-read");
        published.set(12);
        return 4;
    }
    public static void main(String[] args) {
        Node node = new Node();
        if (node != published || node.alias != node || node.value != 13 || calls != 2)
            throw new AssertionError("rhs-reentry-and-compound-old-value");
        System.out.println("published-alias-rhs=0");
    }
}
