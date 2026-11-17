import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

public class ComparatorEqualsPublicationProbe {
    static final List<Object> values = new ArrayList<>();
    static class IdentityComparator implements Comparator<String> {
        public int compare(String left, String right) { return left.compareTo(right); }
    }
    static class Parent {
        int calls;
        boolean fail;
        Parent() { }
        public boolean equals(Object other) {
            calls++;
            if (values.size() != 1) throw new IllegalArgumentException("reentry");
            if (fail) throw new IllegalStateException("equals");
            return other != null;
        }
    }
    static class InheritedComparator extends Parent implements Comparator<String> {
        InheritedComparator() { super(); }
        public int compare(String left, String right) { return left.compareTo(right); }
    }
    enum Flag { ONE, TWO }
    public static int run() {
        values.clear();
        IdentityComparator first = new IdentityComparator();
        IdentityComparator second = new IdentityComparator();
        values.add(first);
        if (!values.contains(first) || values.contains(second) || values.contains(null)) return 1;
        InheritedComparator query = new InheritedComparator();
        if (!values.contains(query) || query.calls != 1) return 2;
        query.fail = true;
        boolean caught = false;
        try { values.contains(query); } catch (IllegalStateException expected) { caught = true; }
        if (!caught || query.calls != 2) return 3;
        values.clear();
        values.add(Flag.ONE);
        if (!values.contains(Flag.ONE) || values.contains(Flag.TWO)) return 4;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
