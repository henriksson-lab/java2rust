/** Concrete SOURCE storage retains its owner when a use returns an interface. */
public final class ConcreteFieldProbe {
    interface I {
        long next();
    }

    static final class P implements I {
        P child;
        long value;
        P(long value) { this.value = value; }
        public long next() { return value++; }
        I make(long value) {
            child = new P(value);
            return child;
        }
        I peek(boolean present) {
            if (present) return child;
            return null;
        }
        void clear() { child = null; }
    }

    static void check(boolean value) {
        if (!value) throw new AssertionError();
    }
    static I retained(P owner) { return owner.peek(true); }

    public static int run() {
        P root = new P(0);
        check(root.child == null && root.peek(true) == null && root.peek(false) == null);
        I first = root.make(10);
        P concrete = root.child;
        I alias = retained(root);
        check(first == alias && first == concrete && concrete == root.child);
        check(first.next() == 10 && concrete.value == 11);
        check(concrete.next() == 11 && root.child.value == 12);
        check(alias.next() == 12 && concrete.value == 13);

        // Clearing the concrete field does not invalidate retained views.
        root.clear();
        check(root.child == null && retained(root) == null);
        check(first == alias && first.next() == 13 && concrete.value == 14);
        I second = root.make(20);
        check(second != first && root.child != concrete);
        check(second == retained(root) && second == root.child);
        check(second.next() == 20 && root.child.value == 21 && concrete.value == 14);
        check(root.peek(false) == null && root.child.value == 21);
        return 0;
    }

    public static void main(String[] args) { System.out.println(run()); }
}
