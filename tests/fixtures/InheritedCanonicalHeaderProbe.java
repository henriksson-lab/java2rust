public class InheritedCanonicalHeaderProbe {
    public interface Parent { long remaining(); }
    public interface Child extends Parent { long touch(long delta); }
    interface Action { void fire(); }
    static class State {
        long position;
        final long end;
        State(long start, long end) { position = start; this.end = end; }
        public long remaining() { return end - position; }
    }
    static final class Leaf extends State implements Child {
        final Action action;
        Leaf(long start, long end, Action action) {
            super(start, end);
            this.action = action;
        }
        public long touch(long delta) {
            position += delta;
            if (action != null) action.fire();
            return position;
        }
    }
    static final class Callback implements Action {
        Leaf owner;
        int calls;
        public void fire() {
            calls++;
            if (calls == 1) {
                if (owner.remaining() != 6) throw new AssertionError("committed state");
                if (owner.touch(1) != 4) throw new AssertionError("reentry");
            }
        }
    }
    public static Object erase(Child value) { return value; }
    public static Object fresh(long start, long end) {
        return erase(new Leaf(start, end, null));
    }
    public static int run() {
        Callback callback = new Callback();
        Leaf leaf = new Leaf(1, 9, callback);
        callback.owner = leaf;
        Child child = leaf;
        Parent parent = child;
        Object original = erase(child);
        if (original != leaf || erase(child) != original) throw new AssertionError("identity");
        if (original.getClass() != Leaf.class) throw new AssertionError("class");
        if (parent.remaining() != 8) throw new AssertionError("constructor replay");
        if (child.touch(2) != 4 || callback.calls != 2) throw new AssertionError("callback");
        if (parent.remaining() != 5 || leaf.remaining() != 5) throw new AssertionError("aliases");
        callback.owner = null;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError("exit");
        System.out.println("inherited-header=ok");
    }
}
