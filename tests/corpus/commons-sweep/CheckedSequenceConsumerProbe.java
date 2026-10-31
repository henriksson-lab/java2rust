import java.util.function.Supplier;

public class CheckedSequenceConsumerProbe {
    static class Stored {
        final CharSequence value;
        Stored(String input) {
            CharSequence alias = input;
            value = alias;
        }
        int length() { return value.length(); }
    }
    public static int length(CharSequence value) { return value.length(); }
    public static char unit(CharSequence value, int index) { return value.charAt(index); }
    public static CharSequence slice(CharSequence value, int start, int end) {
        return value.subSequence(start, end);
    }
    public static String text(CharSequence value) { return value.toString(); }
    public static Supplier<CharSequence> escaped(CharSequence value) {
        return () -> value.subSequence(0, value.length());
    }
    public static int run() {
        String original = "a\uD83D\uDE00b";
        CharSequence value = original;
        if (length(value) != 4 || unit(value, 2) != '\uDE00') return 1;
        if (slice(value, 0, 4) != original) return 2;
        if (text(value) != original) return 3;
        if (escaped(value).get() != original) return 4;
        CharSequence low = slice(value, 2, 3);
        if (length(low) != 1 || unit(low, 0) != '\uDE00') return 5;
        if (text(low).length() != 1) return 6;
        try { unit(value, -1); return 7; }
        catch (IndexOutOfBoundsException expected) {}
        try { slice(value, 4, 3); return 8; }
        catch (IndexOutOfBoundsException expected) {}
        try { length(null); return 9; }
        catch (NullPointerException expected) {}
        try { text(null); return 10; }
        catch (NullPointerException expected) {}
        StringBuilder builder = new StringBuilder("xy");
        CharSequence mutable = builder;
        Supplier<CharSequence> later = escaped(mutable);
        builder.append('z');
        if (length(mutable) != 3 || unit(mutable, 2) != 'z') return 11;
        if (!text(later.get()).equals("xyz")) return 12;
        if (new Stored(original).length() != 4) return 13;
        Supplier<String> boundText = mutable::toString;
        builder.append('!');
        if (!boundText.get().equals("xyz!")) return 14;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
