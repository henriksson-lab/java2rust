import java.util.List;
import java.util.stream.Stream;
import java.util.stream.Collectors;
public class GenericStreamSupplierProbe {
    static class Value { final int id; Value(int id) { this.id = id; } }
    interface Source {
        Value jump();
        default Stream<Value> jumps() { return Stream.generate(this::jump).sequential(); }
    }
    static class Counter implements Source {
        int count;
        int failAt;
        public Value jump() {
            ++count;
            if (count == failAt) throw new IllegalStateException("jump failed");
            return count == 3 ? null : new Value(count);
        }
    }
    public static int run() {
        Counter counter = new Counter();
        Source source = counter;
        Stream<Value> stream = source.jumps().limit(4);
        if (counter.count != 0) return 1;
        if (source.jump().id != 1) return 2;
        List<Value> values = stream.collect(Collectors.toList());
        if (values.size() != 4 || values.get(0).id != 2 || values.get(1) != null || values.get(2).id != 4 || values.get(3).id != 5) return 3;
        if (counter.count != 5 || values.get(0) == values.get(2)) return 4;
        Source alias = counter;
        Stream<Value> returned = alias.jumps();
        alias = null;
        if (source.jump().id != 6 || counter.count != 6) return 5;
        if (returned.limit(1).collect(Collectors.toList()).get(0).id != 7 || counter.count != 7) return 6;
        if (!source.jumps().limit(0).collect(Collectors.toList()).isEmpty() || counter.count != 7) return 7;
        counter.failAt = 9;
        try { source.jumps().limit(4).collect(Collectors.toList()); return 8; }
        catch (IllegalStateException expected) { if (!"jump failed".equals(expected.getMessage())) return 9; }
        if (counter.count != 9) return 10;
        try { Stream.<Value>generate(null); return 11; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 12; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
