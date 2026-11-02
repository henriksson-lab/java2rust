public class StringSubstringOrderProbe {
    static String current;
    static int effects;
    static void require(boolean value) { if (!value) throw new AssertionError(); }
    static String receiver(boolean fail) {
        effects = effects * 10 + 1;
        if (fail) throw new IllegalStateException("receiver");
        return current;
    }
    static int mark(int digit, int value) { effects = effects * 10 + digit; return value; }
    static int fail(int digit) { effects = effects * 10 + digit; throw new IllegalArgumentException("argument"); }
    static int clear() { effects = effects * 10 + 2; current = null; return 1; }
    static String slice(String token, int start, int end) { return token.substring(start, end); }
    static String guarded(String token) {
        if (token != null) return token.substring(mark(2, 1), mark(3, 3));
        return null;
    }
    public static void main(String[] args) {
        current = null; effects = 0;
        try { receiver(false).substring(mark(2, 0)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 12); }
        effects = 0;
        try { receiver(false).substring(mark(2, 0), mark(3, 1)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 123); }
        effects = 0;
        try { receiver(false).substring(fail(2), mark(3, 1)); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { require(effects == 12); }
        effects = 0;
        try { receiver(false).substring(mark(2, 0), fail(3)); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { require(effects == 123); }
        effects = 0;
        try { receiver(true).substring(mark(2, 0), mark(3, 1)); throw new AssertionError(); }
        catch (IllegalStateException expected) { require(effects == 1); }
        current = new String("abcd"); effects = 0;
        try { receiver(false).substring(mark(2, 5), mark(3, 2)); throw new AssertionError(); }
        catch (IndexOutOfBoundsException expected) { require(effects == 123); }

        current = new String("abcd"); effects = 0;
        String cut = receiver(false).substring(clear(), mark(3, 3));
        require(cut.equals("bc") && current == null && effects == 123);
        current = new String("abcd"); effects = 0;
        String tail = receiver(false).substring(clear());
        require(tail.equals("bcd") && current == null && effects == 12);
        require(slice("abcd", 1, 3).equals("bc"));
        try { slice(null, 0, 1); throw new AssertionError(); }
        catch (NullPointerException expected) {}
        effects = 0;
        require(guarded("abcd").equals("bc") && effects == 23);
        require(guarded(null) == null && effects == 23);
        System.out.println(0);
    }
}
