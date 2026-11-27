package concatprobe;
public class ConcatProbe {
    private static int order;
    private static String record(int digit, String value) { order = order * 10 + digit; return value; }
    private static String fail() { order = order * 10 + 1; throw new IllegalArgumentException("stop"); }
    public static String message() { return "error:" + new IllegalArgumentException("bad").getMessage(); }
    public static String local(String input) { final String padding = input.trim(); String ch = String.valueOf('x'); return padding + ":" + ch; }
    public static String nullable() { final String value = null; return "left:" + value; }
    public static String utf16(String input) { String value = input; return "[" + value + "]"; }
    public static boolean fresh(String input) { String value = "" + input; return value == input; }
    public static boolean constant() { final String value = "ab"; return ("p:" + value) == "p:ab"; }
    public static String sequence() { order = 0; String text = record(1, "a") + record(2, "b"); return text + ":" + String.valueOf(order); }
    public static String exceptionOrder() { order = 0; try { String ignored = fail() + record(2, "b"); return ignored; } catch (IllegalArgumentException error) { return String.valueOf(order) + ":" + error.getMessage(); } }
}
