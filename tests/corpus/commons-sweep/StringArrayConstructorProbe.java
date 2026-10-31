public class StringArrayConstructorProbe {
    static char[] shared = {'a', '\uD800', 'b'};
    static int order;
    static int mutateOffset() { order = order * 10 + 1; shared[0] = 'z'; return 0; }
    static int replaceCount() { order = order * 10 + 2; shared = new char[] {'q'}; return 2; }
    static int offset() { order = order * 10 + 1; return 0; }
    static int count() { order = order * 10 + 2; return 1; }
    static String construct(int[] points, int start, int length) { return new String(points, start, length); }
    static String copy(char[] chars) { return new String(chars); }
    static java.util.function.Function<char[], String> factory() { return String::new; }
    public static int run() {
        int[] points = {65, 0x1F600, 0xD800, 66};
        String fromPoints = construct(points, 0, points.length);
        if (fromPoints.length() != 5 || fromPoints.charAt(1) != '\uD83D'
                || fromPoints.charAt(2) != '\uDE00' || fromPoints.charAt(3) != '\uD800') return 1;
        points[0] = 90;
        if (fromPoints.charAt(0) != 'A') return 2;
        char[] chars = {'a', '\uD800', 'b'};
        String sliced = new String(chars, 1, 1);
        String copied = copy(chars);
        chars[1] = 'c';
        if (sliced.charAt(0) != '\uD800' || copied.charAt(1) != '\uD800') return 3;
        if (copy(chars) == copy(chars)) return 4;
        java.util.function.Function<char[], String> escaped = factory();
        String callbackCopy = escaped.apply(chars);
        chars[0] = 'x';
        if (callbackCopy.charAt(0) != 'a' || callbackCopy == copied) return 16;
        try { escaped.apply(null); return 17; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot read the array length because \"value\" is null")) return 18;
        }
        shared = new char[] {'a', '\uD800', 'b'};
        char[] original = shared;
        order = 0;
        String staged = new String(shared, mutateOffset(), replaceCount());
        if (order != 12 || staged.length() != 2 || staged.charAt(0) != 'z'
                || staged.charAt(1) != '\uD800' || shared == original || original[0] != 'z') return 5;
        order = 0;
        int[] absent = null;
        try { new String(absent, offset(), count()); return 6; }
        catch (NullPointerException expected) {
            if (order != 12 || !expected.getMessage().equals("Cannot read the array length because \"codePoints\" is null")) return 7;
        }
        try { construct(new int[] {-1}, 0, 1); return 8; }
        catch (IllegalArgumentException expected) { if (!expected.getMessage().equals("-1")) return 9; }
        try { construct(new int[] {0x110000}, 0, 1); return 10; }
        catch (IllegalArgumentException expected) { if (!expected.getMessage().equals("1114112")) return 11; }
        try { construct(new int[] {-1}, -1, 1); return 12; }
        catch (StringIndexOutOfBoundsException expected) {
            if (!expected.getMessage().equals("Range [-1, -1 + 1) out of bounds for length 1")) return 13;
        }
        char[] missingChars = null;
        try { copy(missingChars); return 14; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot read the array length because \"value\" is null")) return 15;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
