// 😀 é: original UTF-16/UTF-8 offsets differ before every initializer TYPE.
import java.util.HashSet;
public class InitializerTypeProbe {
    static int trace;
    int count;
    {
        Object java = null;
        String text = String.valueOf(12);
        Object erased = text;
        String alias = (String) erased;
        HashSet<String> values = new HashSet<>();
        values.add(text);
        values.add(alias);
        values.add("12");
        count = values.size() * 100 + alias.length() * 10;
        Class<?> type = String.class;
        if (type == null) throw new IllegalStateException("missing class");
        trace = trace * 10 + 1;
    }
    InitializerTypeProbe() { this(3); trace = trace * 10 + 3; }
    InitializerTypeProbe(int extra) { count += extra; trace = trace * 10 + 2; }
    static class Implicit {
        int length;
        { String text = "abc"; length = text.length(); }
    }
    public static int run() {
        trace = 0;
        InitializerTypeProbe value = new InitializerTypeProbe();
        if (value.count != 123 || trace != 123) return 1;
        if (new Implicit().length != 3 || trace != 123) return 2;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
