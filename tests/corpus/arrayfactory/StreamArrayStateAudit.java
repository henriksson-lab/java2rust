package arrayfactory;
import java.util.function.IntFunction;
import java.util.stream.Stream;
public class StreamArrayStateAudit {
    static int visits;
    static int factories;
    static IntFunction<String[]> factory() { factories++; return String[]::new; }
    static String visit(String value) { visits++; return value; }
    static String[] nullArray(int size) { return null; }
    public static int run() {
        IntFunction<String[]> missing = null;
        Stream<String> sized = Stream.of("a", "b").map(StreamArrayStateAudit::visit);
        try { sized.toArray(missing); return 1; } catch (NullPointerException expected) { }
        if (visits != 0) return 2;
        try { sized.count(); return 3; } catch (IllegalStateException expected) { }
        Stream<String> filtered = Stream.of("a", "b").map(StreamArrayStateAudit::visit).filter(value -> true);
        try { filtered.toArray(missing); return 4; } catch (NullPointerException expected) { }
        if (visits != 2) return 5;
        try { filtered.count(); return 6; } catch (IllegalStateException expected) { }
        visits = 0;
        Stream<String> returningNull = Stream.of("a", "b").map(StreamArrayStateAudit::visit);
        try { returningNull.toArray(StreamArrayStateAudit::nullArray); return 7; } catch (NullPointerException expected) { }
        if (visits != 0) return 8;
        try { returningNull.count(); return 9; } catch (IllegalStateException expected) { }
        Stream<String> absent = null;
        try { absent.toArray(factory()); return 10; } catch (NullPointerException expected) { }
        if (factories != 1) return 11;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
