import java.nio.charset.Charset;

/** Whole-String oracle for shift transitions, replacement and error recovery. */
public class EbcdicStateOracle {
    static long mix(long hash,int value) {return (hash^value)*0x100000001b3L;}
    static long encode(long hash,char[] units,Charset charset) {
        byte[] bytes=new String(units).getBytes(charset);hash=mix(hash,bytes.length);
        for(byte value:bytes)hash=mix(hash,value&255);return hash;
    }
    static long decode(long hash,byte[] bytes,Charset charset) {
        String units=new String(bytes,charset);hash=mix(hash,units.length());
        for(int i=0;i<units.length();i++)hash=mix(hash,units.charAt(i));return hash;
    }
    public static void main(String[] args) {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(String name:new String[]{"x-IBM1364","x-IBM930","x-IBM933","x-IBM935","x-IBM937","x-IBM939"}) {
            Charset charset=Charset.forName(name);byte[] db="\u4e00".getBytes(charset);
            if(db.length!=4 || db[0]!=14 || db[3]!=15)throw new AssertionError("primer changed");
            System.err.printf("%s\t%02x%02x%02x%02x%n",name,db[0]&255,db[1]&255,db[2]&255,db[3]&255);
            long encoded=0xcbf29ce484222325L,decoded=encoded;int encodes=0,decodes=0;
            byte[][] tails={{},{15,(byte)0xc1},{14,db[1],db[2]},{db[1],db[2],15}};
            for(int mode=0;mode<2;mode++) {
                for(int pair=0;pair<=65535;pair++)for(byte[] tail:tails) {
                    byte[] data=new byte[mode+2+tail.length];int i=0;if(mode==1)data[i++]=14;
                    data[i++]=(byte)(pair>>>8);data[i++]=(byte)pair;System.arraycopy(tail,0,data,i,tail.length);
                    decoded=decode(decoded,data,charset);decodes++;
                }
                char prefix=mode==0?'A':'\u4e00';
                for(int unit=0;unit<=65535;unit++) {
                    encoded=encode(encoded,new char[]{prefix,(char)unit,'\u4e00','A'},charset);encodes++;
                }
                for(int point:new int[]{0x10000,0x1f600,0x20000,0x10ffff}) {
                    char[] pair=Character.toChars(point);
                    encoded=encode(encoded,new char[]{prefix,pair[0],pair[1],'\u4e00','A'},charset);encodes++;
                }
            }
            System.out.printf("%s\t%d\t%016x\t%d\t%016x%n",name,encodes,encoded,decodes,decoded);
        }
    }
}
