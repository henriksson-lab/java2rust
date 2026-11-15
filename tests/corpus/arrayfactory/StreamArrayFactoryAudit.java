package arrayfactory;
import java.util.function.IntFunction;
import java.util.stream.Stream;
public class StreamArrayFactoryAudit {
    static int calls;
    static String[] saved;
    static String[] row;
    static String[][] matrix;
    static String[][] makeRows(int size) { matrix = new String[size][]; return matrix; }
    static String[] make(int size) { calls++; saved = new String[size]; return saved; }
    static String[] fail(int size) { calls++; throw new IllegalStateException("generator"); }
    static String[] collect(IntFunction<String[]> generator, String[] input) {
        return Stream.of(input).toArray(generator);
    }
    public static int run() {
        String[] input = { "first", null, "third" };
        String[] values = Stream.of(input).toArray(String[]::new);
        if (values == input || values.length != 3 || values[0] != input[0] || values[1] != null || values[2] != input[2]) return 1;
        IntFunction<String[]> generator = StreamArrayFactoryAudit::make;
        String[] actual = collect(generator, input);
        if (calls != 1 || actual != saved || actual[0] != input[0]) return 2;
        String[] empty = Stream.of(new String[0]).toArray(String[]::new);
        if (empty == null || empty.length != 0) return 3;
        try { Stream.of(input).toArray(StreamArrayFactoryAudit::fail); return 4; }
        catch (IllegalStateException expected) { }
        if (calls != 2) return 5;
        Object[] live = { "before", null };
        Stream<Object> captured = Stream.of(live);
        String replacement = "after";
        live[0] = replacement;
        String[] transferred = captured.toArray(String[]::new);
        if (transferred.length != 2 || transferred[0] != replacement || transferred[1] != null) return 9;
        Object[] incompatible = { new Object() };
        try { Stream.of(incompatible).toArray(String[]::new); return 6; }
        catch (ArrayStoreException expected) { }
        row = new String[] { "old" };
        String[][] rows = { row };
        String[][] copied = Stream.of(rows).toArray(StreamArrayFactoryAudit::makeRows);
        if (copied != matrix || copied[0] != row) return 7;
        copied[0][0] = "new";
        if (!row[0].equals("new")) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
