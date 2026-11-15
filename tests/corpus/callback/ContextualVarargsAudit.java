package resulttargets;

public class ContextualVarargsAudit {
    static <T> T[] pack(T... values) { return values; }
    static <T> T identity(T value) { return value; }
    private static int completions;
    static <T> T completed(T value) { completions++; return value; }
    static <T> T checked(T value, boolean fail) throws Exception {
        completions++;
        if (fail) throw new Exception("checked");
        return value;
    }

    public static int run() {
        String[] empty = pack();
        if (empty.length != 0) return 1;
        String marker = new String(new char[] {'x'});
        String[] single = pack(marker);
        if (single.length != 1 || single[0] != marker) return 2;
        String[] missing = null;
        if (pack(missing) != null) return 3;
        String[] oneNull = pack((String) null);
        if (oneNull.length != 1 || oneNull[0] != null) return 4;
        Object[] array = pack(marker);
        try {
            array[0] = new Object();
            return 5;
        } catch (ArrayStoreException expected) {
            if (array[0] != marker) return 6;
        }
        long widened = identity(7);
        double wider = identity(9);
        if (widened != 7L || wider != 9.0) return 7;
        long byteValue = identity((byte) 3);
        double shortValue = identity((short) 4);
        double longValue = identity(11L);
        double floatValue = identity(1.5f);
        double doubleValue = identity(2.5);
        if (byteValue != 3L || shortValue != 4.0 || longValue != 11.0
                || floatValue != 1.5 || doubleValue != 2.5) return 8;
        boolean booleanValue = identity(true);
        char characterValue = identity('x');
        if (!booleanValue || characterValue != 'x') return 12;
        completions = 0;
        long completedValue = completed(12);
        if (completedValue != 12L || completions != 1) return 9;
        Integer missingValue = null;
        try {
            long missingResult = completed(missingValue);
            return 10;
        } catch (NullPointerException expected) {
            if (completions != 2) return 11;
        }
        try {
            long checkedValue = checked(13, false);
            if (checkedValue != 13L || completions != 3) return 13;
        } catch (Exception unexpected) {
            return 14;
        }
        try {
            long checkedNull = checked((Integer) null, false);
            return 15;
        } catch (NullPointerException expected) {
            if (completions != 4) return 16;
        } catch (Exception unexpected) {
            return 17;
        }
        try {
            long checkedFailure = checked(13, true);
            return 18;
        } catch (Exception expected) {
            if (expected instanceof NullPointerException || completions != 5
                    || !"checked".equals(expected.getMessage())) return 19;
        }
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
