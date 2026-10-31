package sweep.appendable;
import java.io.Reader;
import java.io.StringReader;
import java.nio.CharBuffer;
public class CharBufferLiveViewProbe {
    static int finallyOrder() {
        StringBuilder text = new StringBuilder();
        int i = 0;
        do {
            try {
                text.append(i);
                i++;
                if (i < 2) continue;
                text.append("x");
            } finally { text.append("f"); }
        } while (i < 3);
        return "0f1xf2xf".equals(text.toString()) ? 0 : 1;
    }
    static <A extends Appendable> A append(A sink, CharBuffer buffer) throws Exception {
        sink.append(buffer, 0, 2);
        return sink;
    }
    public static int run() throws Exception {
        CharBuffer buffer = CharBuffer.allocate(2);
        CharBuffer alias = buffer;
        CharSequence view = buffer;
        Reader input = new StringReader("abcd");
        if (input.read(buffer) != 2) return 1;
        buffer.flip();
        if (view != buffer || view.length() != 2 || view.charAt(0) != 'a') return 2;
        CharSequence slice = view.subSequence(0, 1);
        if (slice == buffer || slice.length() != 1 || slice.charAt(0) != 'a') return 3;
        StringBuilder output = new StringBuilder();
        if (append(output, buffer) != output || !"ab".equals(output.toString())) return 4;
        if (alias.remaining() != 2 || input.read(buffer) != 2 || view.length() != 0) return 5;
        if (slice.charAt(0) != 'c' || !"c".equals(slice.toString())) return 6;
        try { view.charAt(0); return 7; } catch (IndexOutOfBoundsException expected) { }
        buffer.flip();
        if (append(output, buffer) != output || !"abcd".equals(output.toString())) return 8;
        if (alias.remaining() != 2 || finallyOrder() != 0) return 9;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
