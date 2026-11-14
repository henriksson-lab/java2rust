import java.io.BufferedWriter;
import java.io.StringWriter;
import java.io.Writer;
import java.io.IOException;
public class BufferedWriterViewProbe {
    public static int run() throws IOException {
        StringWriter target = new StringWriter();
        BufferedWriter buffered = new BufferedWriter(target, 2);
        Writer alias = buffered;
        alias.write("A");
        if (target.toString().length() != 0) return 1;
        alias.flush();
        if (!target.toString().equals("A")) return 2;
        buffered.write("B");
        if (!target.toString().equals("A")) return 3;
        alias.close();
        if (!target.toString().equals("AB")) return 4;
        target.write("C");
        if (!target.toString().equals("ABC")) return 5;
        try { buffered.write("D"); }
        catch (IOException expected) { return 0; }
        return 6;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
