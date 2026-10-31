import java.nio.charset.Charset;

/** Independent whole-String snapshots of variable-width/error boundaries. */
public class EucPrefixOracle {
    static long decoded(long hash, byte[] bytes, Charset charset) {
        String text=new String(bytes,charset);
        hash=(hash^text.length())*0x100000001b3L;
        for(int i=0;i<text.length();i++)hash=(hash^text.charAt(i))*0x100000001b3L;
        return hash;
    }
    public static void main(String[] args) {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(String name:new String[]{"EUC-JP","x-euc-jp-linux","x-eucJP-Open","x-IBM29626C","x-IBM33722","x-IBM964","x-EUC-TW"}) {
            Charset charset=Charset.forName(name);long hash=0xcbf29ce484222325L;int observations=0;
            for(int lead:new int[]{0x8e,0x8f}) {
                hash=decoded(hash,new byte[]{(byte)lead},charset);observations++;
                for(int second=0;second<256;second++) {
                    hash=decoded(hash,new byte[]{(byte)lead,(byte)second},charset);observations++;
                    for(int third=0;third<256;third++) {
                        hash=decoded(hash,new byte[]{(byte)lead,(byte)second,(byte)third},charset);observations++;
                        for(int last:new int[]{0,65,0x80,0x8e,0x8f,0xa1,0xfe,0xff}) {
                            hash=decoded(hash,new byte[]{(byte)lead,(byte)second,(byte)third,(byte)last},charset);observations++;
                        }
                    }
                }
            }
            for(int plane=0xa1;plane<=0xb0;plane++)for(int third=0xa1;third<=0xfe;third++)for(int last=0;last<256;last++) {
                hash=decoded(hash,new byte[]{(byte)0x8e,(byte)plane,(byte)third,(byte)last},charset);observations++;
            }
            System.out.printf("%s\t%d\t%016x%n",name,observations,hash);
        }
    }
}
