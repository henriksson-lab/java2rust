public class SourceParameterMultiProbe {
    public static int run() {
        SourceParameterMultiCounter counter = new SourceParameterMultiCounter(10);
        SourceParameterMultiFactory factory = counter;
        SourceParameterMultiSource alias = counter;
        SourceParameterMultiSource child = factory.make(alias);
        if (counter.state != 11 || counter.same != 1 || child.draw() != 12) return 1;
        try { factory.make(null); return 2; } catch (NullPointerException expected) {}
        if (counter.state != 11 || counter.same != 1 || alias.peek() != 11) return 3;
        if (alias.draw() != 12) return 4;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
