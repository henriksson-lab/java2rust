public class NativeArrayLoadDiagnosticProbe {
    static char[] current;
    static char[] replacement;
    static char fourth(byte[] data, int index, int ignored, char[] alphabet) { return alphabet[data[index]]; }
    static int throwingIndex() { throw new IllegalStateException("index"); }
    static char throwing(char[] value) { return value[throwingIndex()]; }
    static char local() { int ignored = 3; char[] value = null; return value[ignored - 3]; }
    static int ints(int[] value) { return value[0]; }
    static Object objects(Object[] value) { return value[0]; }
    static byte bytes(byte[] value) { return value[0]; }
    static boolean booleans(boolean[] value) { return value[0]; }
    static short shorts(short[] value) { return value[0]; }
    static long longs(long[] value) { return value[0]; }
    static float floats(float[] value) { return value[0]; }
    static double doubles(double[] value) { return value[0]; }
    static int replaceIndex() { current = replacement; return 0; }
    static char snapshot() { return current[replaceIndex()]; }
    static boolean message(NullPointerException value, String kind) {
        return value.getMessage().equals("Cannot load from " + kind + " array because \"<parameter1>\" is null");
    }
    public static int run() {
        try { fourth(new byte[]{0}, 0, 0, null); return 1; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot load from char array because \"<parameter4>\" is null")) return 2;
        }
        try { fourth(null, 0, 0, null); return 3; }
        catch (NullPointerException expected) { if (!message(expected, "byte/boolean")) return 4; }
        try { fourth(new byte[]{0}, 2, 0, null); return 5; }
        catch (ArrayIndexOutOfBoundsException expected) { if (!expected.getMessage().equals("Index 2 out of bounds for length 1")) return 6; }
        try { fourth(new byte[]{0}, 0, 0, new char[0]); return 7; }
        catch (ArrayIndexOutOfBoundsException expected) { if (!expected.getMessage().equals("Index 0 out of bounds for length 0")) return 8; }
        try { throwing(null); return 9; }
        catch (IllegalStateException expected) { if (!expected.getMessage().equals("index")) return 10; }
        try { local(); return 11; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot load from char array because \"<local1>\" is null")) return 12; }
        try { ints(null); return 13; }
        catch (NullPointerException expected) { if (!message(expected, "int")) return 14; }
        try { objects(null); return 15; }
        catch (NullPointerException expected) { if (!message(expected, "object")) return 16; }
        try { bytes(null); return 17; }
        catch (NullPointerException expected) { if (!message(expected, "byte/boolean")) return 18; }
        try { booleans(null); return 19; }
        catch (NullPointerException expected) { if (!message(expected, "byte/boolean")) return 20; }
        try { shorts(null); return 21; }
        catch (NullPointerException expected) { if (!message(expected, "short")) return 22; }
        try { longs(null); return 23; }
        catch (NullPointerException expected) { if (!message(expected, "long")) return 24; }
        try { floats(null); return 25; }
        catch (NullPointerException expected) { if (!message(expected, "float")) return 26; }
        try { doubles(null); return 27; }
        catch (NullPointerException expected) { if (!message(expected, "double")) return 28; }
        char[] old = new char[]{'a'};
        current = old; replacement = new char[]{'b'};
        if (snapshot() != 'a' || current != replacement || old[0] != 'a') return 29;
        current = null;
        try { snapshot(); return 30; }
        catch (NullPointerException expected) { if (current != replacement) return 31; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
