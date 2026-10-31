public class BuilderSubSequenceProbe {
    static int order;
    static int begin() { order = order * 10 + 1; return -1; }
    static int end() { order = order * 10 + 2; return 2; }
    public static int run() {
        StringBuilder builder = new StringBuilder("abc");
        byte first = 0; short last = 3;
        CharSequence full = builder.subSequence(first, last);
        CharSequence part = builder.subSequence(1, 2);
        if (!(full instanceof String) || full == builder || full != full.toString()) return 1;
        if (!full.toString().equals("abc") || !part.toString().equals("b")) return 2;
        builder.setCharAt(1, 'x');
        if (!full.toString().equals("abc") || !part.toString().equals("b")) return 3;
        if (builder.subSequence(1, 1) != "" || builder.substring(2, 2) != "" || builder.substring(3) != "") return 4;
        try { builder.subSequence(begin(), end()); return 5; }
        catch (StringIndexOutOfBoundsException expected) {
            if (order != 12 || !expected.getMessage().equals("Range [-1, 2) out of bounds for length 3")) return 6;
        }
        try { builder.subSequence(2, 1); return 7; }
        catch (StringIndexOutOfBoundsException expected) {
            if (!expected.getMessage().equals("Range [2, 1) out of bounds for length 3")) return 8;
        }
        try { builder.substring(0, 4); return 9; }
        catch (StringIndexOutOfBoundsException expected) {
            if (!expected.getMessage().equals("Range [0, 4) out of bounds for length 3")) return 10;
        }
        StringBuffer buffer = new StringBuffer("def");
        CharSequence bufferPart = buffer.subSequence(0, 3);
        if (!(bufferPart instanceof String) || bufferPart != bufferPart.toString()) return 11;
        buffer.setCharAt(0, 'g');
        if (!bufferPart.toString().equals("def") || buffer.subSequence(0, 0) != "") return 12;
        try { buffer.substring(-1); return 13; }
        catch (StringIndexOutOfBoundsException expected) {
            if (!expected.getMessage().equals("Range [-1, 3) out of bounds for length 3")) return 14;
        }
        String raw = new String(new char[]{'\ud800', 'z'});
        CharSequence rawSlice = new StringBuilder(raw).subSequence(0, 1);
        if (rawSlice.length() != 1 || rawSlice.charAt(0) != '\ud800') return 15;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
