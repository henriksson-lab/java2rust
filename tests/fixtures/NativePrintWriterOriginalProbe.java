import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.io.Writer;

public class NativePrintWriterOriginalProbe {
    static PrintWriter saved;
    static int inputs;

    static StringBuilder input(String text) {
        inputs++;
        return new StringBuilder(text);
    }

    public static int run() throws Throwable {
        StringWriter sink = new StringWriter();
        PrintWriter inner = new PrintWriter(sink);
        PrintWriter outer = new PrintWriter(inner);
        saved = outer;
        PrintWriter alias = saved;
        if (alias != outer || outer == inner || new PrintWriter(inner) == outer) return 1;
        inputs = 0;
        alias.println(input("line"));
        alias.flush();
        if (inputs != 1 || !sink.toString().equals("line\n")) return 2;
        if (inner.checkError() || outer.checkError()) return 3;
        inner.println("\ud83d\ude00:\ud800");
        if (!sink.toString().equals("line\n\ud83d\ude00:\ud800\n")) return 4;
        outer.println((String) null);
        outer.println();
        String expected = "line\n\ud83d\ude00:\ud800\nnull\n\n";
        if (!sink.toString().equals(expected)) return 5;
        outer.close();
        outer.close();
        if (outer.checkError()) return 6;
        inputs = 0;
        outer.println(input("discarded"));
        if (inputs != 1 || !outer.checkError() || !sink.toString().equals(expected)) return 7;
        sink.write("live");
        if (!sink.toString().endsWith("live")) return 8;

        Object object = inner;
        if (!object.getClass().getName().equals("java.io.PrintWriter")) return 9;
        if (!PrintWriter.class.isInstance(object) || !Writer.class.isInstance(object)) return 10;
        if (object != inner || (PrintWriter) object != inner) return 11;

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream stream = new PrintStream(bytes);
        PrintWriter encoded = new PrintWriter(stream);
        encoded.println(new StringBuilder("bytes"));
        if (bytes.size() != 0) return 12;
        encoded.flush();
        if (!bytes.toString().equals("bytes\n") || encoded.checkError()) return 13;
        encoded.close();
        if (encoded.checkError()) return 14;
        stream.println("discarded");
        if (!encoded.checkError() || !bytes.toString().equals("bytes\n")) return 15;

        try { new PrintWriter((Writer) null); return 16; }
        catch (NullPointerException expectedNull) {
            if (!"Cannot invoke \"Object.getClass()\" because \"writer\" is null".equals(expectedNull.getMessage())) return 17;
        }
        try { new PrintWriter((OutputStream) null); return 18; }
        catch (NullPointerException expectedNull) {
            if (expectedNull.getMessage() != null) return 19;
        }
        PrintWriter missing = null;
        inputs = 0;
        try { missing.println(input("not written")); return 20; }
        catch (NullPointerException expectedNull) {
            if (inputs != 1) return 21;
        }
        inputs = 0;
        try { input(null); return 22; }
        catch (NullPointerException expectedNull) {
            if (inputs != 1) return 23;
        }
        return 0;
    }

    public static void main(String[] args) throws Throwable {
        System.out.println(run());
    }
}
