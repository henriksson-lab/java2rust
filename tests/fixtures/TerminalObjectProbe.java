import java.util.stream.Stream;

class TerminalObjectProbe {
    interface Provider { long nextLong(); }
    static class Counter implements Provider {
        int calls;
        public long nextLong() { calls++; return calls; }
    }
    static Stream<Provider> source(Stream<Provider> supplied) { return supplied; }
    static Object accept(Object value) { return value; }
    static int before(int[] order) { order[0] = order[0] * 10 + 1; return 0; }
    static int after(int[] order) { order[0] = order[0] * 10 + 3; return 0; }
    static Object ordered(int first, Object value, int last) { return value; }
    static int run() {
        Counter counter = new Counter();
        Object first = accept(source(Stream.<Provider>generate(() -> counter).limit(2)).mapToLong(Provider::nextLong).sum());
        if (((Long) first).longValue() != 3 || counter.calls != 2) return 1;
        if (first != Long.valueOf(3)) return 2;
        int[] order = {0};
        Object second = ordered(before(order), source(Stream.<Provider>generate(() -> counter).limit(1)).mapToLong(value -> {
            order[0] = order[0] * 10 + 2;
            return value.nextLong();
        }).sum(), after(order));
        if (order[0] != 123 || ((Long) second).longValue() != 3 || counter.calls != 3) return 3;
        order[0] = 0;
        try {
            ordered(before(order), source(Stream.<Provider>generate(() -> counter).limit(2)).mapToLong(value -> {
                order[0] = order[0] * 10 + 2;
                throw new IllegalArgumentException("mapper");
            }).sum(), after(order));
            return 4;
        } catch (IllegalArgumentException expected) { }
        if (order[0] != 12 || counter.calls != 3) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
