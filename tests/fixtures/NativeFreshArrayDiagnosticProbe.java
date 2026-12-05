public class NativeFreshArrayDiagnosticProbe {
    static char[] retained;
    static byte[] retainedBytes;
    static int effects;
    String text;
    static int mark() { effects++; return effects; }
    static char[] keep(char[] value, int ignored) { retained = value; return retained; }
    static byte[] keepBytes(byte[] value) { retainedBytes = value; return retainedBytes; }
    static char[] castChars(Object value) { return (char[]) value; }
    static byte[] castBytes(Object value) { return (byte[]) value; }
    static char[] chars(String value) { return keep(value.toCharArray(), mark()); }
    static char[] local(String original) { String kept = original; return keep(kept.toCharArray(), mark()); }
    char[] field() { return keep(text.toCharArray(), mark()); }
    static byte[] bytes(String value) { return keepBytes(value.getBytes()); }
    static String produce() { effects++; return null; }
    static char[] computed() { return keep(produce().toCharArray(), mark()); }
    public static int run() {
        keep(null, 0); keepBytes(null);
        effects = 0;
        try { chars(null); return 1; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"String.toCharArray()\" because \"<parameter1>\" is null")) return 2;
        }
        if (effects != 0 || retained != null) return 3;
        try { local(null); return 4; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"String.toCharArray()\" because \"<local1>\" is null")) return 5;
        }
        if (effects != 0 || retained != null) return 6;
        NativeFreshArrayDiagnosticProbe instance = new NativeFreshArrayDiagnosticProbe();
        try { instance.field(); return 7; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"String.toCharArray()\" because \"this.text\" is null")) return 8;
        }
        if (effects != 0 || retained != null) return 9;
        try { bytes(null); return 10; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"String.getBytes()\" because \"<parameter1>\" is null")) return 11;
        }
        if (retainedBytes != null) return 12;
        String input = new String(new char[] {'a', '\ud800', '\udc00', '\udfff'});
        char[] first = chars(input);
        char[] second = chars(input);
        if (first == second || retained != second || effects != 2) return 13;
        if (castChars(first) != first || castChars(null) != null || castBytes(null) != null) return 17;
        if (first.length != 4 || first[1] != '\ud800' || first[2] != '\udc00' || first[3] != '\udfff') return 14;
        first[0] = 'z';
        if (second[0] != 'a' || input.charAt(0) != 'a') return 15;
        instance.text = input;
        if (instance.field()[0] != 'a' || effects != 3) return 16;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
