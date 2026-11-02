class CodecStringProducerProbe {
    static final String WORD = "A" + "B";
    static final String EMPTY = "";
    static final String[] TABLE = { WORD, "A" + "B", "é", "\uD83D\uDE00", "\uD800" };
    static String[] mutable = { "AB" };
    static String[] defaults = new String[2];
    static String missing;
    static String maybe(boolean absent) { if (absent) return null; return WORD; }
    static String qualified(boolean absent) { if (absent) return null; return CodecStringProducerProbe.WORD; }
    static int shadow(String WORD) { return WORD.length(); }
    static class Nested { static String value(boolean absent) { if (absent) return null; return WORD; } }
    static int run() {
        if (TABLE.length != 5 || TABLE[0] != "AB" || TABLE[1] != WORD) return 1;
        if (TABLE[0] != TABLE[1] || TABLE[2] != "é") return 2;
        if (TABLE[3].length() != 2 || TABLE[3].charAt(0) != '\uD83D' || TABLE[3].charAt(1) != '\uDE00') return 3;
        if (TABLE[4].length() != 1 || TABLE[4].charAt(0) != '\uD800') return 4;
        String[] alias = mutable; alias[0] = "changed";
        if (mutable[0] != "changed") return 5;
        alias[0] = null; if (mutable[0] != null) return 6;
        if (defaults[0] != null || defaults[1] != null) return 7;
        if (maybe(false) != WORD || maybe(true) != null) return 8;
        if (qualified(false) != WORD || qualified(true) != null) return 9;
        if (Nested.value(false) != WORD || Nested.value(true) != null) return 10;
        if (WORD.length() != 2 || CodecStringProducerProbe.WORD.length() != 2) return 11;
        if (!"xAx".replace("A", EMPTY).equals("xx")) return 12;
        if (shadow("local") != 5) return 13;
        String WORD = "local"; if (WORD.length() != 5) return 14;
        try { missing.length(); return 15; } catch (NullPointerException expected) {}
        String[] local = { "AB", null }; if (local[0] != TABLE[0] || local[1] != null) return 16;
        return 0;
    }
    public static void main(String[] args) { int result=run(); if(result!=0) throw new AssertionError(result); System.out.println(0); }
}
