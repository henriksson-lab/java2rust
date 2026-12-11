public final class NativeCharacterCaseProbe {
    private static final class Character {
        static char toUpperCase(char value) {
            return value;
        }
    }

    public static char upper(char value) {
        return java.lang.Character.toUpperCase(value);
    }

    public static char lower(char value) {
        return java.lang.Character.toLowerCase(value);
    }

    public static int upperPoint(int value) {
        return java.lang.Character.toUpperCase(value);
    }

    public static int lowerByte(byte value) {
        return java.lang.Character.toLowerCase(value);
    }

    public static int upperShort(short value) {
        return java.lang.Character.toUpperCase(value);
    }

    public static int roundTripPoint(int value) {
        int upper = java.lang.Character.toUpperCase(value);
        return java.lang.Character.toLowerCase(java.lang.Character.toUpperCase(upper));
    }

    public static char upperBoxed(java.lang.Character value) {
        return java.lang.Character.toUpperCase(value);
    }

    public static int run() {
        if (upper('q') != 'Q' || lower('Q') != 'q' || Character.toUpperCase('q') != 'q') return 1;
        if (upper('\u00ff') != '\u0178' || upper('\u00df') != '\u00df') return 2;
        if (lower('\u0130') != 'i' || upper('\ud800') != '\ud800') return 3;
        if (upperPoint(0x10428) != 0x10400 || upperPoint(-1) != -1 || upperPoint(0x110000) != 0x110000
                || roundTripPoint(0x10428) != 0x10428) return 4;
        if (lowerByte((byte) 81) != 113 || upperShort((short) 255) != 376) return 5;
        if (upperBoxed(java.lang.Character.valueOf('q')) != 'Q') return 6;
        try {
            upperBoxed(null);
            return 7;
        } catch (NullPointerException expected) {
            return 0;
        }
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
