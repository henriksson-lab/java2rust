public class NativeCharacterDigitProbe {
    static int trace;
    static char nextUnit() { trace = trace * 10 + 1; return '\uff26'; }
    static int nextRadix() { trace = trace * 10 + 2; return 16; }
    public static int run() {
        int hash = 0;
        int accepted = 0;
        for (int radix = -2; radix <= 38; radix++) {
            for (int unit = 0; unit <= 65535; unit++) {
                int value = Character.digit((char) unit, radix);
                hash = 31 * hash + value;
                if (value >= 0) accepted++;
                if (unit >= 0xD800 && unit <= 0xDFFF && value != -1) return 1;
            }
        }
        // Prepared independently on the original JDK19 char overload.
        if (hash != -331185449 || accepted != 13022) return 2;
        trace = 0;
        if (Character.digit(nextUnit(), nextRadix()) != 15 || trace != 12) return 3;
        if (Character.digit('\u0661', 2) != 1 || Character.digit('\u0968', 2) != -1) return 4;
        if (Character.digit('\uff5a', 36) != 35 || Character.digit('\uff5a', 35) != -1) return 5;
        if (Character.digit('0', Integer.MIN_VALUE) != -1 || Character.digit('0', Integer.MAX_VALUE) != -1) return 6;
        Character boxed = Character.valueOf('\uff21');
        if (Character.digit(boxed, 16) != 10) return 7;
        Character absent = null;
        trace = 0;
        try { Character.digit(absent, nextRadix()); return 8; }
        catch (NullPointerException expected) { if (trace != 0) return 9; }
        return 0;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
