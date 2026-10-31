import java.util.Objects;
import java.util.function.IntConsumer;
public class OuterStaticStringConstantProbe {
    static final String MESSAGE = "action must not be null";
    static final String WIDE = "éλ";
    static void outer(Object value) { Objects.requireNonNull(value, MESSAGE); }
    static class Nested {
        static void object(Object value) { Objects.requireNonNull(value, MESSAGE); }
        static void nativeAction(IntConsumer value) { Objects.requireNonNull(value, MESSAGE); }
        static void qualified(Object value) { Objects.requireNonNull(value, OuterStaticStringConstantProbe.MESSAGE); }
        static void wide(Object value) { Objects.requireNonNull(value, WIDE); }
    }
    public static int run() {
        int failures=0;
        try { Nested.object(null); failures++; } catch(NullPointerException e) { if(e.getMessage()!=MESSAGE || !e.getMessage().equals(MESSAGE)) failures++; }
        try { Nested.nativeAction(null); failures++; } catch(NullPointerException e) { if(e.getMessage()!=MESSAGE || !e.getMessage().equals(MESSAGE)) failures++; }
        try { Nested.qualified(null); failures++; } catch(NullPointerException e) { if(e.getMessage()!=MESSAGE || !e.getMessage().equals(MESSAGE)) failures++; }
        try { Nested.wide(null); failures++; } catch(NullPointerException e) { if(e.getMessage()!=WIDE || !e.getMessage().equals(WIDE)) failures++; }
        return failures;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
