public class SourceFormalSyncProbe {
    interface Source { long draw(); long peek(); }
    interface Factory { Source make(Source value); }
    static final class Counter implements Source, Factory {
        long state;
        int same;
        Counter(long value) { state = value; }
        public long draw() { return ++state; }
        public long peek() { return state; }
        public Source make(Source value) {
            if (value == this) same++;
            return new Counter(value.draw());
        }
    }
    static Counter shared;
    public static int run() {
        shared = new Counter(10);
        Counter counter = shared;
        Factory factory = counter;
        Source alias = counter;
        Source child = factory.make(alias);
        if (counter.state != 11 || counter.same != 1 || child.draw() != 12) return 1;
        try { factory.make(null); return 2; } catch (NullPointerException expected) {}
        if (counter.state != 11 || counter.same != 1 || alias.peek() != 11) return 3;
        if (alias.draw() != 12 || shared.state != 12) return 4;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
