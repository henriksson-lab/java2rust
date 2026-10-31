import java.util.HashMap;
import java.util.Map;

public class ClassKeyProbe {
    static <T> String find(Map<Class<?>, String> values, Class<T> type) { return values.get(type); }
    static <T> boolean typed(Class<T> type) {
        Map<Class<T>, String> values = new HashMap<>();
        values.put(type, "typed");
        return values.containsKey(type) && values.get(type).equals("typed");
    }
    public static int run() {
        Map<Class<?>, String> values = new HashMap<>();
        values.put(String.class, "text");
        values.put(Object[].class, "array");
        values.put(null, "nil");
        if (!find(values, String.class).equals("text")) return 1;
        if (!find(values, Object[].class).equals("array")) return 2;
        if (!values.get(null).equals("nil")) return 3;
        if (find(values, Integer.class) != null) return 4;
        if (!typed(Object[].class)) return 5;
        if (!values.remove(String.class).equals("text") || values.containsKey(String.class)) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
