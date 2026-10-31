public class StringSubSequenceProbe {
    public static int run() {
        String value = "a\uD83D\uDE00b";
        CharSequence whole = value.subSequence(0, value.length());
        if (whole != value) return 1;
        CharSequence low = value.subSequence(2, 3);
        if (low.length() != 1 || low.charAt(0) != '\uDE00') return 2;
        if (value.subSequence(1, 3).length() != 2) return 3;
        if (value.subSequence(2, 2).length() != 0) return 4;
        try { value.subSequence(-1, 2); return 5; }
        catch (IndexOutOfBoundsException expected) {}
        try { value.subSequence(3, 2); return 6; }
        catch (IndexOutOfBoundsException expected) {}
        try { value.subSequence(0, 5); return 7; }
        catch (IndexOutOfBoundsException expected) {}
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
