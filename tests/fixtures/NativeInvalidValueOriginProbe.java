package nativevalue;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Date;
public class NativeInvalidValueOriginProbe {
    static byte[] bytes(Object value) { return (byte[]) value; }
    static char[] chars(Object value) { return (char[]) value; }
    static int check(Object value, String expectedClass, String clause) {
        if (!value.getClass().getName().equals(expectedClass)) return 1;
        try { bytes(value); return 2; }
        catch (ClassCastException expected) {
            if (!expected.getMessage().equals("class " + expectedClass + " cannot be cast to class [B (" + clause + ")")) return 3;
        }
        try { chars(value); return 4; }
        catch (ClassCastException expected) {
            String targetClause = clause.replace("[B", "[C");
            if (!expected.getMessage().equals("class " + expectedClass + " cannot be cast to class [C (" + targetClause + ")")) return 5;
        }
        return 0;
    }
    static int charset(String name, String expectedClass, boolean platform) {
        Charset value = Charset.forName(name);
        Object first = value;
        Object again = Charset.forName(name);
        if (first != again || first != value || (Charset) again != value) return 6;
        if (!first.equals(again) || first.equals(null) || first.equals(new Object())) return 7;
        if (first.hashCode() != value.name().hashCode()) return 8;
        if (first.toString() != value.name()) return 9;
        String clause;
        if (platform) clause = expectedClass + " is in module jdk.charsets of loader 'platform'; [B is in module java.base of loader 'bootstrap'";
        else clause = expectedClass + " and [B are in module java.base of loader 'bootstrap'";
        return check(first, expectedClass, clause);
    }
    public static int run() {
        if (bytes(null) != null || chars(null) != null) return 10;
        byte[] array = new byte[] {7};
        if (bytes(array) != array) return 11;
        int result = check(new IllegalArgumentException("bad"), "java.lang.IllegalArgumentException",
            "java.lang.IllegalArgumentException and [B are in module java.base of loader 'bootstrap'");
        if (result != 0) return 20 + result;
        result = check(new Date(0L), "java.util.Date", "java.util.Date and [B are in module java.base of loader 'bootstrap'");
        if (result != 0) return 30 + result;
        result = charset("utf8", "sun.nio.cs.UTF_8", false); if (result != 0) return 40 + result;
        result = charset("US-ASCII", "sun.nio.cs.US_ASCII", false); if (result != 0) return 50 + result;
        result = charset("ISO-8859-1", "sun.nio.cs.ISO_8859_1", false); if (result != 0) return 60 + result;
        result = charset("UTF-16", "sun.nio.cs.UTF_16", false); if (result != 0) return 70 + result;
        result = charset("UTF-16BE", "sun.nio.cs.UTF_16BE", false); if (result != 0) return 80 + result;
        result = charset("UTF-16LE", "sun.nio.cs.UTF_16LE", false); if (result != 0) return 90 + result;
        result = charset("x-IBM1381", "sun.nio.cs.ext.IBM1381", true); if (result != 0) return 100 + result;
        Object utf8 = StandardCharsets.UTF_8;
        if (utf8 != Charset.forName("UTF-8")) return 111;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
