import java.util.regex.*;
// Independent JVM oracle: exact live CharSequence read order and errors.
public class RegexReadContractOracle {
    static final class Sequence implements CharSequence {
        String value;
        final StringBuilder trace = new StringBuilder();
        boolean failLength;
        int failRead = -1;
        Sequence(String value) { this.value = value; }
        public int length() {
            trace.append('L');
            if (failLength) throw new IllegalStateException("length failed");
            return value.length();
        }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (index == failRead) throw new IllegalStateException("read failed");
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) { return value.substring(start, end); }
        public String toString() { return value; }
    }
    static String result(Matcher matcher, boolean full) {
        try {
            boolean found = full ? matcher.matches() : matcher.find();
            return found + ":" + (found ? matcher.start() + "," + matcher.end() : "-");
        } catch (RuntimeException error) {
            return error.getClass().getSimpleName() + ":" + error.getMessage();
        }
    }
    static void live(String tag, String pattern, String initial, String current,
                     boolean failLength, int failRead, boolean full) {
        Sequence sequence = new Sequence(initial);
        Matcher matcher = Pattern.compile(pattern).matcher(sequence);
        sequence.value = current;
        sequence.failLength = failLength;
        sequence.failRead = failRead;
        System.out.println(tag + "=" + result(matcher, full) + ":" + sequence.trace);
    }
    public static void main(String[] args) {
        String[] patterns = {".", "(.)", "a", "ab", "abc", "abcd", "a\ud83d\ude00b", "\ud83d\ude00ab", "[a]", "[a-z]", "[^a]", "\\d", "\\D", "\\w", "\\W", "\\s", "\\S", "\\ud83d", "\\x{1f600}", "[\\ud83d]", "[\\x{1f600}]", "a|.", "a?", "a+", ".*", "..", "^.", ".$", "[a-z]+", "(a)+", "(a|b)+", "(a?)+", "(a|b){2}", "(a|b){1}", "(a|b){0}", "(a|b){0,1}", "(a|b)*c", "(a?){2}b", "((a|b)+)c", "a(a|b)+c", "a[\\ud83d]", "[\\ud800-\\ue000]", "[\\ue000-\\uffff]", "\\ud83d.", ".\\ud83d", "abab", "aaaa", "abcdz", "abcd.*z", "a\ud83d\ude00bc", "\ud83d\ude00abc", "abcd|a", "((a|b)+)cde", "(a|b){1}cde", "(a|b){0}cde", "(a|b){0,1}cde", "abcd{1}", "abc{1}d", "((a|b)+){1}c", "((a|b)+)?c", "(?:a|b)+c"};
        String[] texts = {"\ud83d\ude00", "\ud83d", "\u0061", "\u0062\u0061", "", "\u0061\u0062\u0063", "\u0061\u0062\u0063\u0064", "\u0061\ud83d\ude00\u0062", "\u0078\u0061\u0062\u0061\u0062", "\u0061\u0061\u0061\u0061\u0061", "\u0061\u0062\u0063\u0064\u0061\u0062\u0063\u0064\u007a", "\u0061\u0062\u0063\u0064\u0071\u007a", "\u0061\ud83d\ude00\u0062\u0063", "\ud83d\ude00\u0061\u0062\u0063"};
        for (int p = 0; p < patterns.length; p++) for (int t = 0; t < texts.length; t++)
            for (boolean full : new boolean[]{false, true}) {
                Sequence sequence = new Sequence(texts[t]);
                Matcher matcher = Pattern.compile(patterns[p]).matcher(sequence);
                System.out.println(p + ":" + t + ":" + full + "=" + result(matcher, full) + ":" + sequence.trace);
            }
        String[] growth = {".", ".*", ".+", ".{0,2}", ".{1,2}", "[^a]*", "(.)*", "(.)+"};
        for (int p = 0; p < growth.length; p++)
            live("growth:" + p, growth[p], "\ud83d", "\ud83d\ude00", false, -1, false);
        live("length-error", ".", "\ud83d\ude00", "\ud83d\ude00", true, -1, false);
        live("bmp-no-length", "a", "\ud83d\ude00", "\ud83d\ude00", true, -1, false);
        live("bmp-selected-read", "a", "\ud83d\ude00", "\ud83d\ude00", false, 1, false);
        live("bmp-unselected-read", "a", "\ud83d\ude00", "\ud83d\ude00", false, 1, true);
        live("reverse-selected-read", "abcd", "abcd", "abcd", false, 0, false);
        live("reverse-no-length", "abcd", "abcd", "abcd", true, -1, false);
    }
}
