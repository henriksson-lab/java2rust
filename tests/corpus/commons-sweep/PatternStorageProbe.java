import java.util.regex.Pattern;
import java.util.function.Supplier;
public class PatternStorageProbe {
    static final String TEXT = new String(new char[]{'(', 'a', ')'});
    static final Pattern FIXED = Pattern.compile(TEXT);
    static final Pattern LITERAL_STATIC = Pattern.compile("a");
    static int order;
    Pattern stored;
    PatternStorageProbe(Pattern pattern) { stored = pattern; }
    Pattern get() { return stored; }
    static Pattern pass(Pattern pattern) { return pattern; }
    static Supplier<Pattern> escaped(PatternStorageProbe holder) { return holder::get; }
    static String argument() { order = order * 10 + 1; return null; }
    static int flags() { order = order * 10 + 2; return 0x40000000; }
    enum Mode {
        A("a"), B("a");
        final Pattern value;
        Mode(String expression) { value = Pattern.compile(expression); }
        Pattern pattern() { return value; }
    }
    public static int run() {
        String text = new String(new char[]{'a'});
        Pattern first = Pattern.compile(text);
        Pattern alias = first;
        if (first != alias || pass(first) != first || first == Pattern.compile(text)) return 1;
        if (first.pattern() != text || first.toString() != text) return 2;
        if (first.matcher("a").pattern() != first) return 3;
        PatternStorageProbe holder = new PatternStorageProbe(first);
        if (holder.get() != first || holder.stored != first) return 4;
        Supplier<Pattern> supplier = escaped(holder);
        if (supplier.get() != first) return 16;
        Pattern next = Pattern.compile("b");
        holder.stored = next;
        if (supplier.get() != next) return 17;
        Object erased = first;
        if (erased.toString() != text) return 18;
        if (FIXED != FIXED || FIXED.pattern() != TEXT || !FIXED.matcher("a").matches()) return 5;
        if (LITERAL_STATIC != LITERAL_STATIC || !LITERAL_STATIC.matcher("a").matches()) return 19;
        if (Mode.A.pattern() != Mode.A.pattern() || Mode.A.pattern() == Mode.B.pattern()) return 6;
        if (!Mode.A.pattern().matcher("a").matches()) return 7;
        try { Pattern.compile(argument(), flags()); return 8; }
        catch (IllegalArgumentException expected) {
            if (order != 12 || !expected.getMessage().equals("Unknown flag 0x40000000")) return 9;
        }
        try { Pattern.compile((String)null); return 10; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"String.isEmpty()\" because \"this.pattern\" is null")) return 11;
        }
        Pattern insensitive = Pattern.compile("a", Pattern.CASE_INSENSITIVE);
        if (insensitive.flags() != Pattern.CASE_INSENSITIVE || !insensitive.matcher("A").matches()) return 12;
        if (Pattern.compile("a", Pattern.UNICODE_CHARACTER_CLASS).flags() != 320) return 13;
        String raw = new String(new char[]{'\ud800'});
        Pattern rawPattern = Pattern.compile(raw);
        if (rawPattern.pattern() != raw || rawPattern.toString() != raw || !rawPattern.matcher(raw).matches()) return 14;
        Pattern literal = Pattern.compile("a.b", Pattern.LITERAL);
        if (!literal.matcher("a.b").matches() || literal.matcher("axb").matches()) return 15;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
