import java.util.Properties;
import java.util.Enumeration;

class NamesParent<T> {
    int count(Properties properties, Runnable between) {
        if (properties == null) return 71;
        Enumeration<?> names = properties.propertyNames();
        Enumeration<?> alias = names;
        between.run();
        int count = 0;
        while (alias.hasMoreElements()) {
            String name = alias.nextElement().toString();
            if (!"before".equals(name)) return 72;
            count++;
        }
        if (names.hasMoreElements()) return 73;
        return count;
    }
    int reject(Properties properties, Runnable between) {
        try {
            Enumeration<?> names = properties.propertyNames();
            between.run();
            names.hasMoreElements();
            return 74;
        } catch (ClassCastException expected) { return 75; }
    }
}
class NamesLeft extends NamesParent<String> {}
class NamesRight extends NamesParent<Integer> {}

public class InheritedPropertiesNamesProbe {
    static int calls;
    public static int run() {
        Properties first = new Properties();
        first.setProperty("before", "one");
        Runnable mutate = () -> { calls++; first.clear(); first.setProperty("after", "two"); };
        NamesLeft left = new NamesLeft();
        if (left.count(first, mutate) != 1 || calls != 1 || !first.containsKey("after")) return 1;
        Properties second = new Properties();
        second.setProperty("before", "two");
        Runnable clear = () -> { calls++; second.clear(); };
        NamesRight right = new NamesRight();
        if (right.count(second, clear) != 1 || calls != 2 || second.size() != 0) return 2;
        if (left.count(null, mutate) != 71 || calls != 2) return 3;
        Properties bad = new Properties();
        bad.put(Integer.valueOf(1), "value");
        if (right.reject(bad, mutate) != 75 || calls != 2) return 4;
        return 0;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
