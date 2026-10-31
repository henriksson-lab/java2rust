import java.nio.charset.Charset;
public class CharsetProviderOracle {
    static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder();
        for (byte value : bytes) text.append(String.format("%02x", value & 255));
        return text.toString();
    }
    static String units(String value) {
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < value.length(); i++) text.append(String.format("%04x", (int)value.charAt(i)));
        return text.toString();
    }
    public static void main(String[] args) {
        String[] strings = {"", "A\u0000AZ", "A\u00e9\u20ac\u00df", "\u03a9\u0416\u3042\u4e2d\ud55c",
            "\ud83d\ude00\ud800\udf48\ud840\udc00", "a\ud800b\udc00c", "\u304b\u309a\u00e9\u0301",
            "A\u3042B", "\ufeffA", "\uff66\uff9d\\\u00a5\u203e", "\u0080\u0081\u009f\u00a0\ufffd", "\ufffe\uffff"};
        byte[][] bytes = {{}, {0,65,92,127}, {(byte)128,(byte)129,(byte)255,(byte)130}, {(byte)194},
            {(byte)192,(byte)128}, {(byte)237,(byte)160,(byte)128}, {(byte)244,(byte)144,(byte)128,(byte)128},
            {(byte)226,40,(byte)161}, {(byte)240,(byte)159,(byte)152}, {(byte)254,(byte)255,0,65,0},
            {(byte)255,(byte)254,65,0,0}, {(byte)216,0,0,65}, {27,36,66,36,34,27,40,66,65},
            {27,36,41,65,14,33,33,15,65}, {(byte)130,(byte)160,(byte)164,(byte)162},
            {(byte)144,48,(byte)129,48}, {27,36}, {(byte)227,(byte)129,(byte)130,(byte)255,65}};
        for (int i = 0; i < strings.length; i++) System.err.println("E\t" + i + "\t" + units(strings[i]));
        for (int i = 0; i < bytes.length; i++) System.err.println("D\t" + i + "\t" + hex(bytes[i]));
        for (Charset charset : Charset.availableCharsets().values()) {
            String name = charset.name();
            try { System.out.println(name + "\tR\t0\t" + hex(charset.newEncoder().replacement())); }
            catch (Exception ex) { System.out.println(name + "\tR\t0\t!" + ex.getClass().getName()); }
            for (int i = 0; i < strings.length; i++) {
                try { System.out.println(name + "\tE\t" + i + "\t" + hex(strings[i].getBytes(charset))); }
                catch (Exception ex) { System.out.println(name + "\tE\t" + i + "\t!" + ex.getClass().getName()); }
            }
            for (int i = 0; i < bytes.length; i++) {
                try { System.out.println(name + "\tD\t" + i + "\t" + units(new String(bytes[i], charset))); }
                catch (Exception ex) { System.out.println(name + "\tD\t" + i + "\t!" + ex.getClass().getName()); }
            }
        }
    }
}
