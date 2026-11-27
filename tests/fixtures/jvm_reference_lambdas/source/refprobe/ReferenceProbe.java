package refprobe;
import java.util.function.Supplier;
public class ReferenceProbe {
    public static int calls;
    public static final ReferenceOp IDENTITY = value -> value;
    public static Object identity(String value) { return IDENTITY.apply(value); }
    public static final ReferenceOp NORMAL = value -> {
        calls = calls + 1;
        if (value == null) return null;
        return value.trim();
    };
    public static final ReferenceOp FAIL = value -> { throw new IllegalArgumentException(value); };
    public static final Supplier<Object> NULL_VALUE = () -> null;
    public static Object invoke(String value) { return NORMAL.apply(value); }
    public static Object fail(String value) { return FAIL.apply(value); }
    public static Object nullable() { return NULL_VALUE.get(); }
    public static Supplier<String> create() { return () -> String.valueOf("value"); }
    public static String named() { return create().get(); }
}
