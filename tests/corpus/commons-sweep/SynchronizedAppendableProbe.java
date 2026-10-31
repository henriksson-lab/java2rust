package sweep.appendable;
import java.io.IOException;

class SynchronizedAppendSink implements Appendable {
    final StringBuilder text = new StringBuilder();
    public Appendable append(CharSequence value) { text.append(value); return this; }
    public Appendable append(char value) { text.append(value); return this; }
    public Appendable append(CharSequence value, int start, int end) { text.append(value, start, end); return this; }
}
public class SynchronizedAppendableProbe {
    static final SynchronizedAppendSink ORIGINAL = new SynchronizedAppendSink();
    static final Appendable VALUE = ORIGINAL;
    static Appendable escape() { return VALUE; }
    public static int run() throws IOException {
        Appendable copy = escape();
        if (copy != VALUE || copy != ORIGINAL) return 1;
        copy.append(null).append('!');
        if (!"null!".equals(ORIGINAL.text.toString())) return 2;
        copy.append(null, 1, 3);
        if (!"null!ul".equals(ORIGINAL.text.toString())) return 3;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
