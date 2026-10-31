import java.util.HashMap;
import java.util.Map;

interface StaticProducer<T, E extends Throwable> {
    int[] CALLS = {0};
    StaticProducer<?, RuntimeException> DEFAULT = text -> { CALLS[0]++; return text; };
    StaticProducer<String, RuntimeException> TEXT = StaticProducer::echo;
    StaticProducer<Object, RuntimeException> OBJECT = text -> { CALLS[0]++; return text; };
    StaticProducer<Integer, NumberFormatException> NUMBER = text -> { CALLS[0]++; return Integer.valueOf(text); };
    StaticProducer<?, RuntimeException> EMPTY = text -> { CALLS[0]++; return null; };
    T apply(String text) throws E;
    private static String echo(String text) { CALLS[0]++; return text; }
    static <U> StaticProducer<U, RuntimeException> relay(StaticProducer<U, RuntimeException> value) { return value; }
    default int calls() { return CALLS[0]; }
}

class OverrideProducer implements StaticProducer<String, RuntimeException> {
    public String apply(String text) { return text; }
    public int calls() { return 41; }
}

public class InterfaceStaticsProbe {
    static int rights;
    static String right(String text) { rights++; return text; }
    static StaticProducer<?, RuntimeException> saved() { return StaticProducer.DEFAULT; }
    public static int run() throws Throwable {
        if (StaticProducer.CALLS[0] != 0) return 1;
        StaticProducer<?, ?> first = saved();
        StaticProducer<?, ?> second = StaticProducer.DEFAULT;
        if (first != second || StaticProducer.CALLS[0] != 0) return 2;
        StaticProducer<String, RuntimeException> textRelay = StaticProducer.relay(StaticProducer.TEXT);
        StaticProducer<Object, RuntimeException> objectRelay = StaticProducer.relay(StaticProducer.OBJECT);
        if (textRelay != StaticProducer.TEXT || objectRelay != StaticProducer.OBJECT || textRelay.calls() != 0) return 10;
        String input = new String("retained");
        if ((String) first.apply(input) != input) return 3;
        Map<Integer, StaticProducer<?, ? extends Throwable>> registry = new HashMap<>();
        registry.put(1, objectRelay);
        if (registry.get(1) != StaticProducer.OBJECT) return 4;
        if ((String) registry.get(1).apply(input) != input) return 5;
        if (StaticProducer.TEXT.apply(input) != input) return 6;
        if (StaticProducer.NUMBER.apply("7") != 7) return 7;
        boolean caught = false;
        try { StaticProducer.NUMBER.apply("bad"); }
        catch (NumberFormatException expected) { caught = true; }
        if (!caught || StaticProducer.EMPTY.apply(input) != null) return 8;
        if (StaticProducer.CALLS[0] != 6) return 9;
        registry.put(2, StaticProducer.NUMBER);
        try {
            boolean wrong = (String) registry.get(2).apply("11") == right(input);
            return 11;
        } catch (ClassCastException expected) { }
        if (rights != 0) return 12;
        if ((String) StaticProducer.EMPTY.apply(input) == right(input) || rights != 1) return 13;
        if (textRelay.calls() != 8) return 14;
        StaticProducer<String, RuntimeException> overrideTyped = new OverrideProducer();
        StaticProducer<?, RuntimeException> overrideErased = overrideTyped;
        @SuppressWarnings("unchecked")
        StaticProducer<String, RuntimeException> overrideRecovered = (StaticProducer<String, RuntimeException>) overrideErased;
        if (overrideErased.calls() != 41 || overrideRecovered.calls() != 41) return 15;
        if (StaticProducer.DEFAULT.apply(null) != null || textRelay.calls() != 9) return 16;
        return 0;
    }
    public static void main(String[] args) throws Throwable {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
