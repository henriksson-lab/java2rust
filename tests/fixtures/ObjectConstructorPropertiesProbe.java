import java.util.Properties;

public class ObjectConstructorPropertiesProbe {
    public static int run() {
        Properties values = new Properties();
        Object token = new Object();
        Object alias = token;
        if (values.put("key", token) != null) return 1;
        Object previous = values.put("key", "replacement");
        if (previous != token || previous != alias) return 2;
        if (!"replacement".equals(values.get("key"))) return 3;
        Object other = new Object();
        if (other == token || other == previous) return 4;
        if (values.put("key", other) == null || values.get("key") != other) return 5;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
