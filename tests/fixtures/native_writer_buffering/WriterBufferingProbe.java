import java.io.ByteArrayOutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
public class WriterBufferingProbe {
    public static int run() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(bytes, StandardCharsets.UTF_8);
        writer.write("A");
        if (bytes.size() != 0) return 1;
        Writer alias = writer;
        alias.flush();
        if (bytes.size() != 1) return 2;
        writer.write("\ud83d");
        alias.flush();
        if (bytes.size() != 1) return 3;
        writer.write("\ude00");
        if (bytes.size() != 1) return 4;
        alias.flush();
        if (bytes.size() != 5) return 5;
        alias.close();
        bytes.write(90);
        if (bytes.size() != 6) return 6;
        try { writer.write("x"); }
        catch (IOException expected) { return 0; }
        return 7;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
