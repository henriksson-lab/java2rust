import java.util.function.Supplier;
import java.util.stream.Stream;
import java.util.stream.Collectors;
import java.util.List;

public class StreamReferenceProbe {
    private static <T> T identity(T value) { return value; }
    private static <T> T supplied(Supplier<T> supplier) { return supplier.get(); }
    private static <T> List<T> materialize(Stream<T> stream) { return stream.collect(Collectors.toList()); }
    public static int run() {
        Stream<String> stream = supplied(() -> Stream.of("a", "b"));
        Stream<String> alias = identity(stream);
        if (stream != alias) return 1;
        Object erased = alias;
        if (erased != stream) return 2;
        List<String> values = materialize(alias);
        if (values.size() != 2 || !values.get(0).equals("a") || !values.get(1).equals("b")) return 3;
        try { stream.count(); return 4; } catch (IllegalStateException expected) { }
        Stream<String> source = Stream.of("x");
        Stream<String> mapped = source.map(value -> value + "!");
        if (mapped == source) return 5;
        Stream<String> mappedAlias = identity(mapped);
        mappedAlias.close();
        try { mapped.count(); return 6; } catch (IllegalStateException expected) { }
        try { source.count(); return 7; } catch (IllegalStateException expected) { }
        Stream<String> closed = Stream.of("z");
        try (Stream<String> resource = identity(closed)) { }
        try { closed.count(); return 8; } catch (IllegalStateException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
