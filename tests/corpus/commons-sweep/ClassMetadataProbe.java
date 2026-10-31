public class ClassMetadataProbe {
    static final Class<String> TEXT = String.class;
    static final Class<int[]> ARRAY = int[].class;
    static Class<?> empty;
    static Class<?> pick(boolean array) {
        Class<?> type = null;
        if (array) type = ARRAY; else type = TEXT;
        return type;
    }
    static boolean same(Class<?> left, Class<?> right) { return left == right; }
    static int run() {
        if (empty != null || !same(empty, null)) return 1;
        if (pick(true) != ARRAY || pick(false) != TEXT || !same(pick(true), ARRAY)) return 2;
        Class<?> snapshot = TEXT;
        empty = snapshot;
        if (empty != TEXT) return 3;
        if (snapshot != null && snapshot != TEXT) return 4;
        empty = null;
        if (snapshot != TEXT || empty != null) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
