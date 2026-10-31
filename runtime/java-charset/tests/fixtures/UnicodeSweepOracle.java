import java.nio.charset.Charset;

/** Independent JDK snapshots; no generated mapping tables or Rust algorithms. */
public class UnicodeSweepOracle {
    static final long PRIME = 0x100000001b3L;
    static long mix(long hash, int value) { return (hash ^ value) * PRIME; }
    static long encoded(long hash, char[] units, Charset charset) {
        byte[] bytes = new String(units).getBytes(charset);
        hash = mix(hash, bytes.length);
        for (byte b : bytes) hash = mix(hash, b & 255);
        return hash;
    }
    static long decoded(long hash, byte[] bytes, Charset charset) {
        String units = new String(bytes, charset);
        hash = mix(hash, units.length());
        for (int i = 0; i < units.length(); i++) hash = mix(hash, units.charAt(i));
        return hash;
    }
    static int next(int state) {
        state ^= state << 13; state ^= state >>> 17; state ^= state << 5;
        return state;
    }
    public static void main(String[] args) {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        String[] names = {"UTF-8", "CESU-8", "UTF-16", "UTF-16BE", "UTF-16LE", "x-UTF-16LE-BOM",
            "UTF-32", "UTF-32BE", "UTF-32LE", "X-UTF-32BE-BOM", "X-UTF-32LE-BOM"};
        if (args.length == 1 && args[0].equals("double-byte")) names = new String[]{
            "Big5", "EUC-KR", "GB2312", "GBK", "JIS_X0212-1990", "Shift_JIS", "windows-31j",
            "x-Big5-Solaris", "x-IBM1381", "x-IBM1383", "x-IBM300", "x-IBM834", "x-IBM942",
            "x-IBM942C", "x-IBM943", "x-IBM943C", "x-IBM948", "x-IBM949", "x-IBM949C",
            "x-IBM950", "x-IBM970", "x-JIS0208", "x-Johab", "x-mswin-936", "x-PCK",
            "x-windows-949", "x-windows-950"};
        boolean hkscs = args.length == 1 && args[0].equals("hkscs");
        boolean jis = args.length == 1 && args[0].equals("jis");
        boolean euc = args.length == 1 && args[0].equals("euc");
        boolean gb = args.length == 1 && args[0].equals("gb18030");
        boolean ebcdic = args.length == 1 && args[0].equals("ebcdic");
        boolean iso = args.length == 1 && args[0].equals("iso2022jp");
        boolean cnkr = args.length == 1 && args[0].equals("iso2022cnkr");
        boolean iscii = args.length == 1 && args[0].equals("iscii");
        if (hkscs) names = new String[]{"Big5-HKSCS", "x-Big5-HKSCS-2001", "x-MS950-HKSCS", "x-MS950-HKSCS-XP"};
        if (jis) names = new String[]{"x-MS932_0213", "x-SJIS_0213"};
        if (euc) names = new String[]{"EUC-JP","x-euc-jp-linux","x-eucJP-Open","x-IBM29626C","x-IBM33722","x-IBM964","x-EUC-TW"};
        if (gb) names = new String[]{"GB18030"};
        if (ebcdic) names = new String[]{"x-IBM1364","x-IBM930","x-IBM933","x-IBM935","x-IBM937","x-IBM939"};
        if (iso) names = new String[]{"ISO-2022-JP","ISO-2022-JP-2","x-windows-50220","x-windows-50221","x-windows-iso2022jp"};
        if (cnkr) names = new String[]{"ISO-2022-KR","x-ISO-2022-CN-CNS","x-ISO-2022-CN-GB"};
        if (iscii) names = new String[]{"x-ISCII91"};
        for (String name : names) {
            Charset charset = Charset.forName(name);
            long encode = 0xcbf29ce484222325L, decode = encode;
            int encodes = 0, decodes = 0;
            encode = encoded(encode, new char[0], charset); encodes++;
            decode = decoded(decode, new byte[0], charset); decodes++;
            for (int unit = 0; unit <= 65535; unit++) {
                encode = encoded(encode, new char[]{(char)unit}, charset); encodes++;
            }
            for (int point = 0x10000; point <= 0x10ffff; point += hkscs || jis || euc || gb || ebcdic || iso || cnkr || iscii ? 1 : 17) {
                encode = encoded(encode, Character.toChars(point), charset); encodes++;
            }
            for (int b = 0; b <= 255; b++) {
                decode = decoded(decode, new byte[]{(byte)b}, charset); decodes++;
            }
            for (int pair = 0; pair <= 65535; pair++) {
                decode = decoded(decode, new byte[]{(byte)(pair >> 8), (byte)pair}, charset); decodes++;
            }
            int state = 0x654321ab;
            for (int sample = 0; sample < 32768; sample++) {
                byte[] bytes = new byte[3 + sample % 8];
                for (int j = 0; j < bytes.length; j++) { state = next(state); bytes[j] = (byte)state; }
                decode = decoded(decode, bytes, charset); decodes++;
                char[] units = new char[2 + sample % 7];
                for (int j = 0; j < units.length; j++) { state = next(state); units[j] = (char)state; }
                encode = encoded(encode, units, charset); encodes++;
            }
            if (hkscs) {
                int[] points={0x20021,0x2003e,0x20046,0x2004e,0x10ffff};
                for (int first : points) for (int second : points) {
                    String text="A"+new String(Character.toChars(first))+"\ud800B\udc00"
                        +new String(Character.toChars(second))+"\ufeff";
                    encode=encoded(encode,text.toCharArray(),charset); encodes++;
                }
            }
            System.out.printf("%s\t%d\t%016x\t%d\t%016x%n", name, encodes, encode, decodes, decode);
        }
    }
}
