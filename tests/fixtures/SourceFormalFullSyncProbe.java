public class SourceFormalFullSyncProbe {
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
    static Source sharedSource;
    public static int run() {
        Counter counter = new Counter(10);
        sharedSource = counter;
        Factory factory = counter;
        Source child = factory.make(sharedSource);
        if (counter.state != 11 || counter.same != 1 || child.draw() != 12) return 1;
        try { factory.make(null); return 2; } catch (NullPointerException expected) {}
        if (counter.state != 11 || counter.same != 1 || sharedSource.peek() != 11) return 3;
        if (sharedSource.draw() != 12 || counter.state != 12) return 4;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
