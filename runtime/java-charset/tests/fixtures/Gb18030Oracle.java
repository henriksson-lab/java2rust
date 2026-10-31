import java.nio.charset.Charset;

/** Independent whole-String oracle; no mapping/range data or REPORT results. */
public class Gb18030Oracle {
    static long mix(long hash,int value) {return (hash^value)*0x100000001b3L;}
    static long decoded(long hash,byte[] bytes,Charset charset) {
        String units=new String(bytes,charset);hash=mix(hash,units.length());
        for(int i=0;i<units.length();i++)hash=mix(hash,units.charAt(i));return hash;
    }
    public static void main(String[] args) {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Charset charset=Charset.forName("GB18030");long encode=0xcbf29ce484222325L,decode=encode;int encodes=0,decodes=0;
        for(int first=0x81;first<=0xfe;first++)for(int second=0x30;second<=0x39;second++) {
            decode=decoded(decode,new byte[]{(byte)first,(byte)second},charset);decodes++;
            for(int third=0;third<256;third++) {
                decode=decoded(decode,new byte[]{(byte)first,(byte)second,(byte)third},charset);decodes++;
                for(int fourth=0;fourth<256;fourth++) {
                    decode=decoded(decode,new byte[]{(byte)first,(byte)second,(byte)third,(byte)fourth},charset);decodes++;
                }
            }
        }
        int[] points={0x80,0xffff,0x10000,0x10ffff,0x20ac,0xe7c7,0xd800,0xdc00};
        for(int first:points)for(int second:points) {
            String a=first<=65535?new String(new char[]{(char)first}):new String(Character.toChars(first));
            String b=second<=65535?new String(new char[]{(char)second}):new String(Character.toChars(second));
            byte[] bytes=("A"+a+"\ud800B"+b+"\udc00C").getBytes(charset);
            encode=mix(encode,bytes.length);for(byte value:bytes)encode=mix(encode,value&255);encodes++;
        }
        System.out.printf("GB18030\t%d\t%016x\t%d\t%016x%n",encodes,encode,decodes,decode);
    }
}
