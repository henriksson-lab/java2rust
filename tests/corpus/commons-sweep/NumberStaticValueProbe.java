import java.util.function.Supplier;

public class NumberStaticValueProbe {
    private static Number value;
    public static void publish(SourceNumberProviderProbe.Mutable owner) {
        Supplier<Number> factory = () -> owner;
        value = factory.get();
    }
    public static boolean same(SourceNumberProviderProbe.Mutable owner) { return value == owner; }
    public static Number peek() { return value; }
    public static Number take() {
        Number prior = value;
        value = null;
        return prior;
    }
    public static long consume() { return value.longValue(); }
}
