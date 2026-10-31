import java.nio.charset.Charset;
public class UnicodeCodecOracle {
    static String units(String text) {
        StringBuilder out = new StringBuilder();
        for (int i=0;i<text.length();i++) out.append(String.format("%04x",(int)text.charAt(i)));
        return out.toString();
    }
    static byte[] bytes(int... values) { byte[] out = new byte[values.length]; for(int i=0;i<values.length;i++)out[i]=(byte)values[i];return out; }
    static String hex(byte[] value) { StringBuilder out = new StringBuilder();for(byte b:value)out.append(String.format("%02x",b&255));return out.toString(); }
    public static void main(String[] args) {
        String[] names={"UTF-8","CESU-8","UTF-16","UTF-16BE","UTF-16LE","x-UTF-16LE-BOM","UTF-32","UTF-32BE","UTF-32LE","X-UTF-32BE-BOM","X-UTF-32LE-BOM"};
        byte[][] data={bytes(),bytes(0,0,254,255,0,0,0,65),bytes(255,254,0,0,65,0,0,0),bytes(0,0,0,65),bytes(65,0,0,0),
            bytes(0,0,216,0),bytes(0,17,0,0),bytes(0,16,255,255),bytes(0,0,0,65,0,0,254,255),
            bytes(216,0,0,65),bytes(216,0,216,1,220,0),bytes(216,0),bytes(216,0,0),bytes(220,0),
            bytes(254,255,0,65),bytes(255,254,65,0),bytes(0,65),bytes(65,0),bytes(255,254),bytes(254,255),
            bytes(237,160),bytes(237,160,65),bytes(237,160,128),bytes(237,191,191),bytes(237,159,191),
            bytes(224,128),bytes(224,160),bytes(224,160,65),bytes(224,160,128),
            bytes(240,128),bytes(240,144),bytes(240,144,128),bytes(240,144,128,65),bytes(240,144,128,128),
            bytes(244,144),bytes(244,143,191,191),bytes(245,128,128,128),bytes(192,128),bytes(226,40,161)};
        for(int i=0;i<data.length;i++) System.err.println(i+"\t"+hex(data[i]));
        for(String name:names)for(int i=0;i<data.length;i++)System.out.println(name+"\t"+i+"\t"+units(new String(data[i],Charset.forName(name))));
    }
}
