package sweep.appendable;
import java.io.IOException;

class ArgumentConstants { static final char SPACE = ' '; }
class GuardedTextBox {
    String left;
    String right;
    GuardedTextBox(String a, String b) { left = a; right = b; }
    void setLeft(String value) { left = value; }
    String render() {
        StringBuilder text = new StringBuilder();
        text.append(left).append(right);
        return text.toString();
    }
}
public class NativeTextArgumentProbe {
    static final GuardedTextBox BOX = new GuardedTextBox("\u03bb", "\ud800");
    static CharSequence saved;
    static Character boxed(Character value) { return value; }
    static void character(Appendable sink, Character value) throws IOException { sink.append(value); }
    static <A extends Appendable> A repeated(A sink, CharSequence value) throws IOException {
        saved = value;
        for (int i = 0; i < 3; i++) sink.append(value, 0, 2);
        return sink;
    }
    static CharSequence first(CharSequence value) {
        return value == null ? null : value.subSequence(0, 1);
    }
    static CharSequence selected(boolean trim, CharSequence value) {
        value = trim ? first(value) : value;
        return value;
    }
    static String nullableBuilder() {
        StringBuilder value = null;
        if (value == null) value = new StringBuilder("q");
        String before = value.toString();
        if (value == null) return "bad";
        value.append('z');
        return before + value.toString();
    }
    public static int run() throws IOException {
        StringBuilder output = new StringBuilder();
        Appendable sink = output;
        Character marker = Character.valueOf('~');
        character(sink, marker);
        sink.append(ArgumentConstants.SPACE);
        sink.append(boxed(marker));
        try { character(sink, null); return 1; }
        catch (NullPointerException expected) { }
        if (!"~ ~".equals(output.toString())) return 2;
        StringBuilder backing = new StringBuilder("ab");
        CharSequence text = backing;
        if (repeated(output, text) != output || !"~ ~ababab".equals(output.toString())) return 3;
        backing.setCharAt(0, 'Q');
        if (saved != text || saved.charAt(0) != 'Q' || text.charAt(0) != 'Q') return 4;
        BOX.setLeft("\u03bb");
        if (!"\u03bb\ud800".equals(BOX.render())) return 5;
        if (!"qqz".equals(nullableBuilder())) return 6;
        if (selected(false, text) != text || selected(true, text).length() != 1) return 7;
        if (selected(true, null) != null || selected(false, null) != null) return 8;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
