import java.util.regex.Pattern;
import java.util.regex.Matcher;
import java.util.function.BooleanSupplier;
public class MatcherStateProbe {
    static final Pattern A = Pattern.compile("(a)");
    static final Pattern EMPTY = Pattern.compile("");
    static BooleanSupplier escaped(Matcher value) { return value::find; }
    public static int run() {
        String text = new String(new char[]{'a'});
        Matcher matcher = A.matcher(text);
        Matcher alias = matcher;
        if (!matcher.find() || matcher.groupCount() != 1 || matcher.group() != text || matcher.group(1) != text) return 1;
        if (alias.find()) return 2;
        try { matcher.group(0); return 3; }
        catch (IllegalStateException expected) { if (!expected.getMessage().equals("No match found")) return 4; }
        matcher.reset();matcher.find();
        try { matcher.group(9); return 5; }
        catch (IndexOutOfBoundsException expected) { if (!expected.getMessage().equals("No group 9")) return 6; }
        Matcher callbacks = A.matcher("aba");
        BooleanSupplier first = escaped(callbacks);
        BooleanSupplier second = escaped(callbacks);
        if (!first.getAsBoolean() || !second.getAsBoolean() || first.getAsBoolean()) return 7;
        StringBuilder value = new StringBuilder("ab");
        Matcher live = A.matcher(value);
        if (!live.find() || live.find()) return 8;
        value.setCharAt(1, 'a');
        if (!live.find() || live.start() != 1 || live.end() != 2) return 9;
        byte index = 0;
        if (!live.find(index) || live.start(index) != 0 || live.end(index) != 1) return 10;
        Matcher empty = EMPTY.matcher(text);
        if (!empty.find() || !empty.find() || empty.find() || empty.group() != null || empty.start() != 1) return 11;
        if (!A.matcher("a").replaceFirst("$1$1").equals("aa")) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
