import java.io.ByteArrayOutputStream;
import java.io.OutputStreamWriter;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;

public class WriterCharsetOracle {
    static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder();
        for (byte value : bytes) text.append(String.format("%02x", value & 255));
        return text.toString();
    }
    static void observe(String name, String label, char[] input, boolean split) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(bytes, Charset.forName(name));
        writer.write(new char[0]);
        writer.flush();
        System.out.println(name + "\t" + label + "\t0\t" + hex(bytes.toByteArray()));
        int step = 0;
        if (split) {
            for (int index = 0; index < input.length; index++) {
                writer.write(input, index, 1);
                writer.flush();
                System.out.println(name + "\t" + label + "\t" + (++step) + "\t" + hex(bytes.toByteArray()));
            }
        } else if (input.length > 0) {
            writer.write(input);
            writer.flush();
            System.out.println(name + "\t" + label + "\t" + (++step) + "\t" + hex(bytes.toByteArray()));
        }
        writer.close();
        System.out.println(name + "\t" + label + "\tclose\t" + hex(bytes.toByteArray()));
    }
    public static void main(String[] args) throws Exception {
        char[] sample = {65, 0x00e9, 0x20ac, 0x4e00, 0x3042, 0xac00,
                         0xd83d, 0xde00, 0xd800, 66, 0xdc00, 10, 0x4e00};
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (line.startsWith("#")) continue;
            String name = line.split("\t", -1)[0];
            Charset charset = Charset.forName(name);
            if (!charset.canEncode()) {
                try {
                    new OutputStreamWriter(new ByteArrayOutputStream(), charset);
                    throw new AssertionError("No-encoder charset constructed: " + name);
                } catch (UnsupportedOperationException expected) {
                    System.out.println(name + "\tno-encoder\tconstructor\tUnsupportedOperationException");
                }
                continue;
            }
            observe(name, "split", sample, true);
            observe(name, "whole", sample, false);
            observe(name, "high", new char[]{0xd800}, true);
            observe(name, "pair", new char[]{0xd83d,0xde00}, true);
            observe(name, "empty", new char[0], true);
            char[] combining = {0x02e9, 0x02e5, 0x02e9, 0x304b, 0x309a, 0x304b, 0xd800, 0xdc00, 0x00e6, 0x0300};
            observe(name, "combining", combining, true);
            observe(name, "combining-whole", combining, false);
            observe(name, "prefix", new char[]{0x02e5}, true);
        }
    }
}
