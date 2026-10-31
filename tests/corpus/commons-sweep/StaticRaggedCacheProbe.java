public class StaticRaggedCacheProbe {
    private static class Cache {
        static final long[][] VALUES;
        static {
            VALUES = new long[5][];
            VALUES[0] = new long[] {1};
            for (int n = 1; n < VALUES.length; n++) {
                VALUES[n] = new long[n + 1];
                VALUES[n][0] = 1;
                VALUES[n][n] = 1;
                for (int k = 1; k < n; k++) {
                    VALUES[n][k] = VALUES[n - 1][k - 1] + VALUES[n - 1][k];
                }
            }
        }
    }
    private static final long[][] ALIASES = new long[3][];
    private static int effects;
    private static long replaceRow() {
        ALIASES[0] = new long[] {100};
        effects++;
        return 9;
    }
    private static long touch() { effects++; return 8; }
    public static int run() {
        if (Cache.VALUES[4][2] != 6 || Cache.VALUES[3][1] != 3) return 1;
        ALIASES[0] = new long[] {2};
        long[] captured = ALIASES[0];
        ALIASES[1] = captured;
        ALIASES[0][0] = replaceRow();
        if (captured[0] != 9 || ALIASES[1][0] != 9 || ALIASES[0][0] != 100) return 2;
        ALIASES[1][0] += ALIASES[0][0];
        if (captured[0] != 109) return 3;
        effects = 0;
        try { ALIASES[2][0] = touch(); return 4; } catch (NullPointerException expected) { }
        if (effects != 1) return 5;
        effects = 0;
        try { ALIASES[2][0] += touch(); return 6; } catch (NullPointerException expected) { }
        if (effects != 0) return 7;
        try { ALIASES[3][0] = touch(); return 8; } catch (ArrayIndexOutOfBoundsException expected) { }
        if (effects != 0) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
