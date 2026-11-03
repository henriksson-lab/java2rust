public class SourceFormalAliasProbe {
    interface Source { int next(); }
    interface Factory { Source make(Source value); }
    static final class Counter implements Source, Factory {
        int state;
        int same;
        Counter(int value) { state = value; }
        public int next() { return ++state; }
        public Source make(Source value) {
            if (value == this) same++;
            return new Counter(value.next());
        }
    }
    public static int run() {
        Counter counter = new Counter(10);
        Factory factory = counter;
        Source alias = counter;
        Source child = factory.make(alias);
        if (counter.state != 11 || counter.same != 1 || child.next() != 12) return 1;
        try { factory.make(null); return 2; } catch (NullPointerException expected) {}
        if (counter.state != 11 || counter.same != 1) return 3;
        if (alias.next() != 12) return 4;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
