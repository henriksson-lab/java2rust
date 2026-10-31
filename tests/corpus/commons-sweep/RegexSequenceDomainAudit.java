import java.util.regex.Pattern;
import java.util.regex.Matcher;
import java.util.function.BooleanSupplier;
public class RegexSequenceDomainAudit {
    static class Base implements CharSequence {
        final StringBuilder value;
        int lengths, reads, slices, snapshots;
        Base(String text) { value = new StringBuilder(text); }
        public int length() { lengths++; return value.length(); }
        public char charAt(int index) { reads++; return value.charAt(index); }
        public CharSequence subSequence(int start, int end) { slices++; return value.subSequence(start, end); }
        public String toString() { snapshots++; return value.toString(); }
    }
    static final class Sequence<T> extends Base {
        final T token;
        Sequence(String text, T token) { super(text); this.token = token; }
    }
    static final Sequence<String> OWNER = new Sequence<String>("a", "token");
    static final CharSequence INPUT = OWNER;
    static final Matcher RETAINED = retain(INPUT);
    static final BooleanSupplier NEXT = escaped(INPUT);
    static Matcher retain(CharSequence input) { return Pattern.compile("(.)").matcher(input); }
    static BooleanSupplier escaped(CharSequence input) { Matcher matcher = retain(input); return matcher::find; }
    public static int run() {
        if (OWNER.reads != 0 || OWNER.snapshots != 0 || OWNER.lengths == 0) return 1;
        if (!RETAINED.find() || OWNER.snapshots != 0) return 2;
        OWNER.value.setCharAt(0, 'b');
        if (!RETAINED.group(1).equals("b") || OWNER.slices == 0 || OWNER.snapshots != 0) return 3;
        if (!NEXT.getAsBoolean() || NEXT.getAsBoolean()) return 4;
        Sequence<String> local = new Sequence<String>("x", "local");
        Matcher result = retain(local);
        if (!result.find() || !result.group().equals("x")) return 5;
        local.value.setCharAt(0, 'y');
        if (!result.group().equals("y") || local.snapshots != 0) return 6;
        CharSequence alias = local;
        if (alias != local || !local.token.equals("local")) return 7;
        local.value.append("z");
        if (result.find()) return 8;
        result.reset();
        if (!result.find() || !result.find() || result.start() != 1) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
