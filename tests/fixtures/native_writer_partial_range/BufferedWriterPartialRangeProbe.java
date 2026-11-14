import java.io.BufferedWriter;
import java.io.IOException;
import java.io.StringWriter;
public class BufferedWriterPartialRangeProbe {
    private static int check(String pending, int offset, int length,
                             String beforeFlush, String afterFlush) throws IOException {
        StringWriter sink = new StringWriter();
        BufferedWriter writer = new BufferedWriter(sink, 2);
        writer.write(pending);
        boolean thrown = false;
        try { writer.write("abc", offset, length); }
        catch (StringIndexOutOfBoundsException expected) { thrown = true; }
        if (!thrown) return 1;
        if (!sink.toString().equals(beforeFlush)) return 2;
        writer.flush();
        if (!sink.toString().equals(afterFlush)) return 3;
        writer.close();
        return 0;
    }
    public static int run() throws IOException {
        if (check("", 0, 5, "ab", "ab") != 0) return 10;
        if (check("", 1, 4, "bc", "bc") != 0) return 20;
        if (check("X", 0, 5, "Xabc", "Xabc") != 0) return 30;
        if (check("X", 1, 4, "Xb", "Xb") != 0) return 40;
        if (check("X", -1, 2, "", "X") != 0) return 50;
        StringWriter sink = new StringWriter();
        BufferedWriter writer = new BufferedWriter(sink, 2);
        writer.write('X');
        writer.write('X');
        if (!sink.toString().equals("")) return 60;
        boolean thrown = false;
        try { writer.write("abc", -1, 2); }
        catch (StringIndexOutOfBoundsException expected) { thrown = true; }
        if (!thrown) return 61;
        if (!sink.toString().equals("")) return 62;
        writer.flush();
        if (!sink.toString().equals("XX")) return 63;
        writer.close();
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
