package sweep.appendable;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintStream;

public class PrintStreamErrorProbe {
    public static int run() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream stream = new PrintStream(bytes);
        Appendable sink = stream;
        sink.append("p").append('!');
        byte[] written = bytes.toByteArray();
        if (written.length != 2 || written[0] != 112 || written[1] != 33) return 1;
        if (stream.checkError()) return 2;
        java.io.PrintStream alias = stream;
        stream.close();
        // Closing this memory sink alone need not make flush fail. The failed
        // write must latch trouble on the original PrintStream allocation.
        sink.append("ignored");
        if (!alias.checkError()) return 3;
        PrintStream other = new PrintStream(bytes);
        if (other == stream || other.checkError()) return 4;
        other.print("x");
        if (bytes.toByteArray().length != 3) return 5;
        if (!stream.checkError()) return 6;
        OutputStreamWriter writer = new OutputStreamWriter(new ByteArrayOutputStream());
        writer.close();
        try {
            writer.write("ignored");
            return 7;
        } catch (IOException expected) {
            return 0;
        }
    }
    public static void main(String[] args) throws IOException {
        System.out.println(run());
    }
}
