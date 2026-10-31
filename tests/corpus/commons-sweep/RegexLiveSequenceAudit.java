import java.util.regex.*;
public class RegexLiveSequenceAudit {
    static final class Sequence implements CharSequence {
        final StringBuilder value;
        int lengths, characters, snapshots, slices;
        boolean changeOnRead;
        Sequence(String text) { value = new StringBuilder(text); }
        public int length() { lengths++; return value.length(); }
        public char charAt(int index) {
            characters++;
            if (changeOnRead && index == 0) { changeOnRead = false; value.setCharAt(1, 'c'); }
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) { slices++; return value.subSequence(start, end); }
        public String toString() { snapshots++; return value.toString(); }
    }
    public static int run() {
        Sequence source = new Sequence("a");
        Matcher matcher = Pattern.compile("(.)").matcher(source);
        if (source.characters != 0 || source.snapshots != 0 || source.lengths == 0) return 1;
        if (!matcher.find() || source.characters == 0 || source.snapshots != 0) return 2;
        source.value.setCharAt(0, 'b');
        if (!matcher.group(1).equals("b") || source.slices == 0) return 3;
        Sequence growing = new Sequence("a");
        Matcher limited = Pattern.compile("b").matcher(growing);
        growing.value.append("b");
        if (limited.find()) return 4;
        limited.reset();
        if (!limited.find() || limited.start() != 1) return 5;
        Sequence changing = new Sequence("ab"); changing.changeOnRead = true;
        Matcher lazy = Pattern.compile("ab").matcher(changing);
        if (lazy.matches() || changing.changeOnRead || changing.snapshots != 0) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
