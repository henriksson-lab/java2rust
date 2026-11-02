public class PatternTypeScopeProbe {
    static int direct(Object value) {
        int some = 7;
        int __java_value_Some = 11;
        if (value instanceof java.lang.String Some) return Some.length() + some + __java_value_Some;
        return -1;
    }
    static int negation(Object value) {
        if (!(value instanceof java.lang.String Some)) { return -1; }
        else { return Some.length(); }
    }
    static boolean and(Object value) { return value instanceof java.lang.String Some && Some.length() == 3; }
    static boolean or(Object value) { return !(value instanceof java.lang.String Some) || Some.length() == 3; }
    static int loop(Object value) { while (value instanceof java.lang.String Some) { return Some.length(); } return -1; }
    static int ternary(Object value) { int some = 7; return value instanceof java.lang.String Some ? Some.length() + some : some; }
    static int run() {
        if (direct("abc") != 21 || direct(null) != -1 || negation("abc") != 3 || negation(null) != -1) return 1;
        if (!and("abc") || and("x") || and(null) || !or("abc") || or("x") || !or(null)) return 2;
        if (loop("abc") != 3 || loop(null) != -1 || ternary("abc") != 10 || ternary(null) != 7) return 3;
        return 0;
    }
    public static void main(String[] args) { if (run() != 0) throw new AssertionError(); System.out.println(0); }
}
