package genericprobe;
import java.util.function.Supplier;
public class GenericProbe {
    public static int calls = 0;
    public static <T> Supplier<T> empty() { return () -> null; }
    public static <T extends String> Supplier<T> boundedEmpty() { return () -> null; }
    public static <T> T choose(Supplier<T> value) { return value == null ? null : value.get(); }
    public static String value() { return choose(() -> String.valueOf("value")); }
    public static Object absent() { return choose(GenericProbe.<Object>empty()); }
    public static String boundedAbsent() { return choose(boundedEmpty()); }
    public static <T> Supplier<T> countedEmpty() { return () -> { calls = calls + 1; return null; }; }
    public static Object countedAbsent() { return choose(countedEmpty()); }
}
