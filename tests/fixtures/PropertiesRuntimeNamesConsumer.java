import java.util.Properties;
import java.util.Enumeration;
public class PropertiesRuntimeNamesConsumer {
    public static int run() {
        Properties value = PropertiesRuntimeFactory.create();
        value.setProperty("key", "value");
        Enumeration<?> names = value.propertyNames();
        if (!names.hasMoreElements()) return 1;
        names.nextElement();
        if (names.hasMoreElements()) return 2;
        return 0;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
