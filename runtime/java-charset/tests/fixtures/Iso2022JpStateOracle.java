import java.nio.*;
import java.nio.charset.*;
import java.util.*;

/** Independent String-API observations of escape, saved-mode and policy contexts. */
public class Iso2022JpStateOracle {
    static final byte[][] ESC={{27,40,66},{27,40,74},{27,40,73},{27,36,66},{27,36,40,68}};
    static final char[] PRIME={'A','\u00a5','\uff66','\u3042','\u02d8'};
    static final byte[] TAIL={92,126,36,34,15,92,126,36,34};
    static long mix(long hash,int value) {return (hash^value)*0x100000001b3L;}
    static long decode(long hash,byte[] input,Charset charset) {
        String units=new String(input,charset);hash=mix(hash,units.length());for(int i=0;i<units.length();i++)hash=mix(hash,units.charAt(i));return hash;
    }
    static long encode(long hash,char[] input,Charset charset) {
        byte[] bytes=new String(input).getBytes(charset);hash=mix(hash,bytes.length);for(byte b:bytes)hash=mix(hash,b&255);return hash;
    }
    static byte[] concat(byte[]... parts) {
        int length=0;for(byte[] part:parts)length+=part.length;byte[] result=new byte[length];int pos=0;
        for(byte[] part:parts) {System.arraycopy(part,0,result,pos,part.length);pos+=part.length;}return result;
    }
    public static void main(String[] args) {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(String name:new String[]{"ISO-2022-JP","ISO-2022-JP-2","x-windows-50220","x-windows-50221","x-windows-iso2022jp"}) {
            Charset charset=Charset.forName(name);int decMask=0,encMask=1;
            for(int mode=0;mode<5;mode++) {
                CharsetDecoder d=charset.newDecoder();ByteBuffer bytes=ByteBuffer.wrap(ESC[mode]);CharBuffer units=CharBuffer.allocate(8);CoderResult result=d.decode(bytes,units,false);
                if(result.isUnderflow() && !bytes.hasRemaining() && units.position()==0)decMask|=1<<mode;
                byte[] encoded=String.valueOf(PRIME[mode]).getBytes(charset);
                if(mode>0 && encoded.length>ESC[mode].length && Arrays.equals(Arrays.copyOf(encoded,ESC[mode].length),ESC[mode]))encMask|=1<<mode;
            }
            System.err.printf("%s\t%d\t%d%n",name,decMask,encMask);
            long encoded=0xcbf29ce484222325L,decoded=encoded;int encodes=0,decodes=0;
            for(int current=0;current<5;current++)if((decMask&(1<<current))!=0)for(int saved=0;saved<5;saved++)if((decMask&(1<<saved))!=0) {
                byte[] prime=concat(ESC[saved],new byte[]{14},ESC[current]);
                for(int pair=0;pair<=65535;pair++) {
                    byte[] data={(byte)(pair>>>8),(byte)pair};
                    decoded=decode(decoded,concat(prime,data,TAIL),charset);decodes++;
                    decoded=decode(decoded,concat(prime,new byte[]{27},data,TAIL),charset);decodes++;
                }
                for(int last=0;last<256;last++) {decoded=decode(decoded,concat(prime,new byte[]{27,36,40,(byte)last},TAIL),charset);decodes++;}
                for(byte[] suffix:new byte[][]{{27},{27,36},{27,36,40}}) {decoded=decode(decoded,concat(prime,suffix),charset);decodes++;}
            }
            for(int mode=0;mode<5;mode++)if((encMask&(1<<mode))!=0) {
                for(int unit=0;unit<=65535;unit++) {encoded=encode(encoded,new char[]{PRIME[mode],(char)unit,'\u3042','A'},charset);encodes++;}
                for(int point:new int[]{0x10000,0x1f600,0x20000,0x10ffff}) {
                    char[] pair=Character.toChars(point);encoded=encode(encoded,new char[]{PRIME[mode],pair[0],pair[1],'\u3042','A'},charset);encodes++;
                }
                for(char[] payload:new char[][]{{0xd800,0xd800,0xdc00},{0xd800,0xdc00,0xd800},{0xdc00,0xd800,0xdc00},{0xd800,0x3042,0xdc00},{0xff76,0xff9e}}) {
                    char[] units=new char[payload.length+3];units[0]=PRIME[mode];System.arraycopy(payload,0,units,1,payload.length);units[units.length-2]='\u3042';units[units.length-1]='A';
                    encoded=encode(encoded,units,charset);encodes++;
                }
            }
            System.out.printf("%s\t%d\t%016x\t%d\t%016x%n",name,encodes,encoded,decodes,decoded);
        }
    }
}
