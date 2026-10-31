public class OwnedInterfaceSelfProbe {
    interface Base {
        int step();
        default Holder hold() { return new Holder(this); }
        default Base identity() { return this; }
        default Base choose(Base other) { return other == null ? this : other; }
        default boolean same(Base other) { return this == other; }
    }
    interface Child extends Base {
        default Holder direct() { return new Holder(this); }
        default Base parent() { return this; }
        default boolean staged() { return same(this); }
        default boolean stagedAfter(int first) { return first == 0 && same(this); }
    }
    static class Holder {
        final Base source;
        Holder(Base source) { this.source = source; }
        int draw() { return source.step(); }
    }
    static class Counter implements Child {
        int count;
        public int step() { return ++count; }
    }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        Holder held = child.direct();
        if (counter.count != 0 || held.source != child) return 1;
        if (held.draw() != 1 || counter.count != 1) return 2;
        Base parent = child.parent();
        if (parent != child || parent.step() != 2 || counter.count != 2) return 3;
        Holder root = parent.hold();
        if (root.source != child || root.draw() != 3 || counter.count != 3) return 4;
        Base own = child.identity();
        if (own != child || own.step() != 4 || counter.count != 4) return 5;
        if (!child.staged() || !child.stagedAfter(0)) return 7;
        if (child.choose(null) != child || child.choose(parent) != child) return 8;
        child = null;
        if (held.draw() != 5 || counter.count != 5) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
