import java.nio.charset.Charset;

/** Independent whole-String observations, including pending terminal output. */
public class IsciiContextOracle {
    static long mix(long hash,int value){return(hash^value)*0x100000001b3L;}
    static long decode(long hash,byte[] bytes,Charset cs){String units=new String(bytes,cs);hash=mix(hash,units.length());for(int i=0;i<units.length();i++)hash=mix(hash,units.charAt(i));return hash;}
    static long encode(long hash,char[] units,Charset cs){byte[] bytes=new String(units).getBytes(cs);hash=mix(hash,bytes.length);for(byte b:bytes)hash=mix(hash,b&255);return hash;}
    public static void main(String[] args){
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Charset cs=Charset.forName("x-ISCII91");long encoded=0xcbf29ce484222325L,decoded=encoded;int encodes=0,decodes=0;byte[] data=new byte[3];
        for(int value=0;value<0x1000000;value++){data[0]=(byte)(value>>>16);data[1]=(byte)(value>>>8);data[2]=(byte)value;decoded=decode(decoded,data,cs);decodes++;}
        for(int anchor:new int[]{0xa1,0xa4,0xa5,0xa6,0xa7,0xb3,0xd9,0xe8,0xe9,0xea,0xef,0xf0,0xff})for(int next=0;next<256;next++){
            decoded=decode(decoded,new byte[]{(byte)anchor,(byte)next,(byte)255,(byte)233,(byte)232,(byte)233,(byte)234,(byte)255,65,(byte)239,(byte)next,(byte)234},cs);decodes++;
        }
        for(int unit=0;unit<=65535;unit++){
            encoded=encode(encoded,new char[]{0x094d,(char)unit,0x200c,0x0958,0x0965},cs);encodes++;
            encoded=encode(encoded,new char[]{0x0915,0x093c,(char)unit,0x094d,0x200d},cs);encodes++;
        }
        for(int point:new int[]{0x10000,0x1f600,0x20000,0x10ffff}){char[] pair=Character.toChars(point);encoded=encode(encoded,new char[]{0x094d,pair[0],pair[1],0x0965},cs);encodes++;}
        System.out.printf("x-ISCII91\t%d\t%016x\t%d\t%016x%n",encodes,encoded,decodes,decoded);
    }
}
