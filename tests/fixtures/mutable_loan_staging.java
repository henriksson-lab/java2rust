import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.nio.CharBuffer;

class MutableLoanStagingProbe {
    static long copy(Reader input, Appendable output, CharBuffer buffer) throws IOException {
        long count = 0;
        int n;
        while (-1 != (n = input.read(buffer))) {
            buffer.flip();
            output.append(buffer, 0, n);
            count += n;
        }
        return count;
    }
    static int sequential(Reader input, CharBuffer buffer) throws IOException {
        int first = input.read(buffer);
        buffer.flip();
        int firstUnit = buffer.charAt(0);
        if (firstUnit != 'a') return -1;
        int second = input.read(buffer);
        buffer.flip();
        int secondUnit = buffer.charAt(0);
        if (secondUnit != 'd') return -2;
        return first + second;
    }
    static int asInt(CharBuffer buffer) { return buffer.charAt(0); }
    static int pure(char unit) { return unit; }
    static int throwAfter(int unit) { throw new IllegalStateException(); }
    static int add(int left, int right) { return left + right; }
    static int later(StringBuilder output) { output.append("later"); return 1; }
    static int run() throws IOException {
        CharBuffer buffer = CharBuffer.allocate(3);
        CharBuffer alias = buffer;
        StringBuilder output = new StringBuilder();
        if (copy(new StringReader("abcdefg"), output, buffer) != 7) return 1;
        if (!output.toString().equals("abcdefg")) return 2;
        if (alias.remaining() != 1 || alias.charAt(0) != 'g') return 3;
        if (copy(new StringReader("xy"), output, alias) != 2) return 4;
        if (!output.toString().equals("abcdefgxy")) return 5;
        CharBuffer sequentialBuffer = CharBuffer.allocate(3);
        CharBuffer sequentialAlias = sequentialBuffer;
        if (sequential(new StringReader("abcdef"), sequentialBuffer) != 6) return 6;
        if (sequentialAlias.remaining() != 3 || sequentialAlias.charAt(0) != 'd') return 7;
        try { copy(null, output, buffer); return 8; }
        catch (NullPointerException expected) {}
        if (!output.toString().equals("abcdefgxy") || alias.remaining() != 1 || alias.charAt(0) != 'y') return 9;
        String text = new String(new char[]{'a', (char)0xd800, 'b', (char)0xdc00, 'c'});
        CharBuffer units = CharBuffer.allocate(3);
        CharBuffer unitsAlias = units;
        StringBuilder copied = new StringBuilder();
        if (copy(new StringReader(text), copied, units) != 5) return 10;
        if (!copied.toString().equals(text) || copied.length() != 5) return 11;
        if (unitsAlias.remaining() != 2 || unitsAlias.charAt(0) != (char)0xdc00) return 12;
        int widened = unitsAlias.charAt(0);
        if (widened != 0xdc00 || asInt(unitsAlias) != 0xdc00) return 13;
        try { throwAfter(unitsAlias.charAt(0)); return 14; }
        catch (IllegalStateException expected) {}
        int length = output.length();
        try { add(unitsAlias.charAt(3), later(output)); return 15; }
        catch (IndexOutOfBoundsException expected) {}
        if (output.length() != length || pure('a') != 97) return 16;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
