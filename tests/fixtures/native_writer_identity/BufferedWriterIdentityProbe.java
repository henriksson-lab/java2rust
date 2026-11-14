import java.io.BufferedWriter;
import java.io.IOException;
import java.io.StringWriter;
import java.io.Writer;
public class BufferedWriterIdentityProbe {
    public static int run() throws IOException {
        StringWriter sink = new StringWriter();
        BufferedWriter b = new BufferedWriter(sink, 2);
        BufferedWriter other = new BufferedWriter(sink, 2);
        Writer w = b;
        Writer w2 = b;
        if (b != w || w != b || w != w2 || w2 != b) return 1;
        Appendable a = b;
        if (a != b || a != w || w != a || b != a) return 2;
        if (b == other || other == b || w == other || a == other) return 3;
        Writer different = other;
        if (w == different || different == w) return 4;
        Appendable returned = a.append("A");
        if (returned != b || returned != a || returned != w) return 5;
        if (!sink.toString().equals("")) return 6;
        w2.flush();
        if (!sink.toString().equals("A")) return 7;
        w.write("B");
        if (!sink.toString().equals("A")) return 8;
        w.close();
        if (!sink.toString().equals("AB")) return 9;
        boolean thrown = false;
        try { a.append("C"); }
        catch (IOException expected) { thrown = true; }
        if (!thrown) return 10;
        thrown = false;
        try { b.write("D"); }
        catch (IOException expected) { thrown = true; }
        if (!thrown) return 11;
        thrown = false;
        try { w2.flush(); }
        catch (IOException expected) { thrown = true; }
        if (!thrown) return 12;
        b.close();
        sink.write("C");
        if (!sink.toString().equals("ABC")) return 13;
        other.close();
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
