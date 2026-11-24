
import java.util.Date;
import java.util.function.Supplier;
public class NativeClassSuperclassProbe {
    static int calls;
    static Class<?> root() { calls++; return Object.class; }
    static String chained() { return root().getSuperclass().getName(); }
    static Supplier<String> plainCallback() throws Exception {
        return () -> Date.class.getSuperclass().getName();
    }
    static int run() throws Exception {
        if (Object.class.getSuperclass() != null) return 1;
        if (!Date.class.getSuperclass().equals(Object.class)) return 2;
        calls = 0;
        try { chained(); return 3; }
        catch (NullPointerException expected) { if (calls != 1) return 4; }
        if (!plainCallback().get().equals("java.lang.Object")) return 5;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
