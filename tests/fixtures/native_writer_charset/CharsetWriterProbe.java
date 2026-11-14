import java.io.ByteArrayOutputStream;
import java.io.OutputStreamWriter;
import java.nio.charset.Charset;
public class CharsetWriterProbe {
    public static int run() throws java.io.IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(bytes, Charset.forName("ISO-8859-1"));
        writer.write("\u00e9\u20ac");
        writer.close();
        byte[] result = bytes.toByteArray();
        return result.length == 2 && result[0] == (byte) 0xe9 && result[1] == 0x3f ? 0 : 1;
    }
    public static void main(String[] args) throws java.io.IOException { System.out.println(run()); }
}
