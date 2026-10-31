interface CaseRule { boolean same(String left, String right); }
class ComparisonShadow {
    int compareTo(ComparisonShadow other) { return 17; }
    boolean equalsIgnoreCase(ComparisonShadow other) { return other == null; }
}
class ComparisonBox {
    String left;
    String right;
    void set(String left, String right) { this.left = left; this.right = right; }
}
public class CliTextComparisonProbe {
    static int calls;
    static ComparisonBox box = new ComparisonBox();
    static String argument() { calls++; return "a"; }
    static String changingArgument() { String saved = box.right; box.left = "changed"; return saved; }
    static String throwingArgument() { throw new IllegalStateException("argument"); }
    static CaseRule rule() { return (left, right) -> equal(left, right); }
    static boolean equal(String left, String right) { return left.equalsIgnoreCase(right); }
    static int insensitive(String left, String right) { return left.compareToIgnoreCase(right); }
    public static int run() {
        if (!equal("yes", "YES") || equal("yes", null)) return 1;
        if (!equal("\u03A3", "\u03C2") || !equal("\u0130", "\u0131") || !equal("\u017F", "s")) return 2;
        if (equal("\u00DF", "SS")) return 3;
        if (!equal("\uD801\uDC00", "\uD801\uDC28")) return 4;
        String high = new String(new char[] {'\uD800'});
        String low = new String(new char[] {'\uDC00'});
        if (!equal(high, high) || equal(high, low)) return 5;
        if (insensitive("\u03A3", "\u03C2") != 0 || insensitive("A", "c") != -2) return 6;
        if (insensitive("aa", "a") != 1 || insensitive(high, low) != -1024) return 7;
        if ("\uD800".compareTo("\uDC00") != -1024) return 8;
        try { insensitive("a", null); return 9; } catch (NullPointerException expected) { }
        String absent = null;
        calls = 0;
        try { absent.equalsIgnoreCase(argument()); return 10; } catch (NullPointerException expected) { }
        if (calls != 1) return 11;
        if (insensitive("\uD801\uDC00", "\uD801") != 1 || insensitive("\uD801", "\uD801\uDC00") != -1) return 12;
        if (insensitive("\uD801\uDC00", "\uD801x") != 66480) return 13;
        ComparisonShadow shadow = new ComparisonShadow();
        if (shadow.compareTo(null) != 17 || !shadow.equalsIgnoreCase(null)) return 14;
        CaseRule compare = rule();
        if (!compare.same("\u03A3", "\u03C2") || compare.same("yes", null)) return 15;
        box.set("before", "BEFORE");
        if (!box.left.equalsIgnoreCase(changingArgument()) || !equal(box.left, "changed")) return 16;
        box.set("yes", null);
        if (box.left.equalsIgnoreCase(box.right)) return 17;
        try { absent.equalsIgnoreCase(throwingArgument()); return 18; } catch (IllegalStateException expected) { }
        String retained = "YES";
        String alias = retained;
        if (!retained.equalsIgnoreCase("yes") || retained.compareToIgnoreCase("yes") != 0 || retained != alias) return 19;
        try { retained.compareTo(null); return 20; } catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
