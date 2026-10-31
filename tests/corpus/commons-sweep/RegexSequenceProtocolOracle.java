import java.util.regex.Pattern;
import java.util.regex.Matcher;
public class RegexSequenceProtocolOracle {
    interface Action { Object run(); }
    static void observe(String tag, Action action) {
        try { Object value = action.run(); System.out.println(tag + "=" + value); }
        catch (Throwable error) { System.out.println(tag + "=" + error.getClass().getSimpleName() + ":" + error.getMessage()); }
    }
    static class Sequence implements CharSequence {
        String value;
        final StringBuilder trace;
        boolean nullText, nullSlice, failLength;
        int failRead = -1;
        Matcher reentrant;
        Sequence(String value) { this(value, new StringBuilder()); }
        Sequence(String value, StringBuilder trace) { this.value = value; this.trace = trace; }
        public int length() {
            trace.append('L');
            if (failLength) throw new IllegalStateException("length failed");
            return value.length();
        }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (reentrant != null) { trace.append('P'); reentrant.pattern(); }
            if (index == failRead) throw new IllegalStateException("read failed");
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) {
            trace.append('S').append(start).append(':').append(end);
            if (nullSlice) return null;
            Sequence slice = new Sequence(value.substring(start, end), trace);
            slice.nullText = nullText;
            return slice;
        }
        public String toString() { trace.append('T'); return nullText ? null : value; }
    }
    static void live(String tag, String pattern, String initial, String current,
                     boolean failLength, int failRead, boolean full) {
        Sequence sequence = new Sequence(initial);
        Matcher matcher = Pattern.compile(pattern).matcher(sequence);
        sequence.value = current;
        sequence.failLength = failLength;
        sequence.failRead = failRead;
        observe(tag, () -> {
            boolean found = full ? matcher.matches() : matcher.find();
            return found ? "true:" + matcher.start() + "," + matcher.end() : "false:-";
        });
        System.out.println(tag + "-trace=" + sequence.trace);
    }
    public static void main(String[] args) {
        Sequence normal = new Sequence("a"); Matcher matcher = Pattern.compile("(.)").matcher(normal);
        System.out.println("created=" + normal.trace);
        matcher.find(); System.out.println("find-trace=" + normal.trace);
        observe("group", () -> matcher.group(1)); System.out.println("group-trace=" + normal.trace);
        normal.nullText = true;
        observe("null-group-text", () -> matcher.group());
        normal.nullSlice = true;
        observe("null-group-slice", () -> matcher.group());
        Sequence noMatch = new Sequence("a"); noMatch.nullText = true;
        observe("null-replace-all", () -> Pattern.compile("z").matcher(noMatch).replaceAll("x"));
        observe("null-replace-first", () -> Pattern.compile("z").matcher(noMatch).replaceFirst("x"));
        Sequence failure = new Sequence("a"); failure.failLength = true;
        observe("length-error", () -> Pattern.compile(".").matcher(failure));
        Sequence selected = new Sequence("ax"); selected.failRead = 1;
        observe("unselected-read", () -> Pattern.compile("(a|..)").matcher(selected).find());
        observe("selected-read", () -> Pattern.compile("..").matcher(selected).find());
        Sequence callback = new Sequence("a"); Matcher outer = Pattern.compile(".").matcher(callback); callback.reentrant = outer;
        observe("reentrant-find", () -> outer.find()); System.out.println("reentrant-trace=" + callback.trace);
        String[] growth = {".", ".*", ".+", ".{0,2}", ".{1,2}", "[^a]*", "(.)*", "(.)+"};
        for (int p = 0; p < growth.length; p++)
            live("growth:" + p, growth[p], "\ud83d", "\ud83d\ude00", false, -1, false);
        live("length-after", ".", "\ud83d\ude00", "\ud83d\ude00", true, -1, false);
        live("bmp-no-length", "a", "\ud83d\ude00", "\ud83d\ude00", true, -1, false);
        live("bmp-selected-read", "a", "\ud83d\ude00", "\ud83d\ude00", false, 1, false);
        live("bmp-unselected-read", "a", "\ud83d\ude00", "\ud83d\ude00", false, 1, true);
        live("reverse-selected-read", "abcd", "abcd", "abcd", false, 0, false);
        live("reverse-no-length", "abcd", "abcd", "abcd", true, -1, false);
    }
}
