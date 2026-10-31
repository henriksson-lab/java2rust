import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;

public class GenerateJavaCharsetData {
    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Charset data requires pinned JDK19.0.2");
        Path root = Path.of(args[0]);
        Files.createDirectories(root);
        int tables = 0;
        long testedPairs = 0;
        try (PrintWriter meta = new PrintWriter(Files.newBufferedWriter(root.resolve("provider-shapes.tsv")));
             PrintWriter data = new PrintWriter(Files.newBufferedWriter(root.resolve("single-byte.tsv")));
             PrintWriter registry = new PrintWriter(Files.newBufferedWriter(root.resolve("registry.tsv")))) {
            meta.println("#java.version=" + System.getProperty("java.version"));
            registry.println("#java.version=" + System.getProperty("java.version"));
            for (Charset charset : Charset.availableCharsets().values()) {
                CharsetDecoder decoder = charset.newDecoder();
                CharsetEncoder encoder = charset.canEncode() ? charset.newEncoder() : null;
                meta.println(charset.name() + "\t" + (encoder == null ? "none" : encoder.maxBytesPerChar())
                    + "\t" + decoder.maxCharsPerByte() + "\t" + (encoder == null ? "none" : encoder.getClass().getName())
                    + "\t" + decoder.getClass().getName());
                registry.print(charset.name() + "\t" + charset.canEncode() + "\t" + String.join(",", new TreeSet<>(charset.aliases())) + "\t");
                if (encoder != null) for (byte b : encoder.replacement()) registry.printf("%02x", b & 255);
                registry.print("\t");
                for (char c : decoder.replacement().toCharArray()) registry.printf("%04x", (int)c);
                registry.println();
                for (String alias : charset.aliases()) {
                    if (!Charset.forName(alias).name().equals(charset.name())) throw new IllegalStateException("Ambiguous alias " + alias);
                }
                if (encoder == null || encoder.maxBytesPerChar() != 1.0f) continue;
                ByteBuffer bytes = ByteBuffer.allocate(16);
                CharBuffer chars = CharBuffer.allocate(4);
                int[] decoded = new int[256];
                String[] records = new String[256];
                boolean candidate = true;
                for (int b = 0; b < 256; b++) {
                    decoder.reset(); bytes.clear(); bytes.put((byte)b).flip(); chars.clear();
                    CoderResult result = decoder.decode(bytes, chars, true);
                    if (result.isUnderflow()) result = decoder.flush(chars);
                    if (result.isError()) {
                        if (result.length() != 1) candidate = false;
                        records[b] = (result.isMalformed() ? "M" : "U") + result.length();
                    } else if (chars.position() == 1 && !bytes.hasRemaining()) {
                        decoded[b] = chars.get(0); records[b] = String.format("%04x", decoded[b]);
                    } else { candidate = false; records[b] = "contextual"; }
                    String observed = new String(new byte[] {(byte)b}, charset);
                    if (observed.length() != 1) candidate = false;
                    decoded[b] = observed.isEmpty() ? -1 : observed.charAt(0);
                }
                if (!candidate) { meta.println("#contextual-single-byte=" + charset.name()); continue; }
                for (int first = 0; first < 256 && candidate; first++) {
                    for (int second = 0; second < 256; second++) {
                        String observed = new String(new byte[] {(byte)first, (byte)second}, charset);
                        testedPairs++;
                        if (observed.length() != 2 || observed.charAt(0) != decoded[first] || observed.charAt(1) != decoded[second]) {
                            candidate = false; break;
                        }
                    }
                }
                if (!candidate) { meta.println("#contextual-decoder=" + charset.name()); continue; }
                ArrayList<Integer> codes = new ArrayList<>();
                ArrayList<Integer> encoded = new ArrayList<>();
                for (int c = 0; c < 65536; c++) {
                    encoder.reset(); chars.clear(); chars.put((char)c).flip(); bytes.clear();
                    CoderResult result = encoder.encode(chars, bytes, true);
                    if (result.isUnderflow()) result = encoder.flush(bytes);
                    if (result.isError()) continue;
                    if (bytes.position() != 1 || chars.hasRemaining()) { candidate = false; break; }
                    codes.add(c); encoded.add(bytes.get(0) & 255);
                }
                if (!candidate) { meta.println("#contextual-encoder=" + charset.name()); continue; }
                for (int first = 0; first < codes.size() && candidate; first++) {
                    for (int second = 0; second < codes.size(); second++) {
                        String pair = new String(new char[] {(char)(int)codes.get(first), (char)(int)codes.get(second)});
                        byte[] observed = pair.getBytes(charset); testedPairs++;
                        if (observed.length != 2 || (observed[0] & 255) != encoded.get(first) || (observed[1] & 255) != encoded.get(second)) {
                            candidate = false; break;
                        }
                    }
                }
                if (!candidate) { meta.println("#contextual-encoder-pair=" + charset.name()); continue; }
                data.print(charset.name() + "\tR\t");
                for (byte b : encoder.replacement()) data.printf("%02x", b & 255);
                data.println();
                data.print(charset.name() + "\tDR\t");
                for (char c : decoder.replacement().toCharArray()) data.printf("%04x", (int)c);
                data.println();
                for (int b = 0; b < 256; b++) data.println(charset.name() + "\tD\t" + b + "\t" + records[b]);
                for (int index = 0; index < codes.size(); index++) data.println(charset.name() + "\tE\t" + codes.get(index) + "\t" + encoded.get(index));
                tables++;
            }
            meta.println("#single-byte-tables=" + tables);
            meta.println("#tested-pairs=" + testedPairs);
        }
        System.out.println(tables + " single-byte codebooks; " + testedPairs + " exhaustive decoder/mappable-encoder pair observations");
    }
}
