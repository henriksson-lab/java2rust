import java.nio.*;
import java.nio.charset.*;
import java.util.*;

/** Independent String-API oracle for combining candidates and their contexts. */
public class JisCombiningOracle {
    static long mix(long hash, int value) { return (hash ^ value)*0x100000001b3L; }
    static long encode(long hash, char[] units, Charset charset) {
        byte[] bytes=new String(units).getBytes(charset); hash=mix(hash,bytes.length);
        for(byte value:bytes) hash=mix(hash,value&255);
        return hash;
    }
    static long decode(long hash, byte[] bytes, Charset charset) {
        String units=new String(bytes,charset); hash=mix(hash,units.length());
        for(int i=0;i<units.length();i++) hash=mix(hash,units.charAt(i));
        return hash;
    }
    public static void main(String[] args) {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(String name:new String[]{"x-MS932_0213","x-SJIS_0213"}) {
            Charset charset=Charset.forName(name); CharsetEncoder encoder=charset.newEncoder();
            List<Integer> bases=new ArrayList<>(), tokens=new ArrayList<>(); List<char[]> sequences=new ArrayList<>();
            CharBuffer input=CharBuffer.allocate(2); ByteBuffer output=ByteBuffer.allocate(8);
            for(int unit=0;unit<=65535;unit++) {
                encoder.reset(); input.clear(); input.put((char)unit).flip(); output.clear();
                CoderResult result=encoder.encode(input,output,false);
                if(result.isUnderflow() && input.position()==1 && output.position()==0) bases.add(unit);
            }
            CharsetDecoder decoder=charset.newDecoder(); CharBuffer single=CharBuffer.allocate(1), pair=CharBuffer.allocate(2);
            for(int value=0;value<=65535;value++) {
                output.clear(); output.put((byte)(value>>8)).put((byte)value).flip(); single.clear(); decoder.reset();
                CoderResult result=decoder.decode(output,single,true);
                if(result.isOverflow() && single.position()==0) {
                    output.rewind(); pair.clear(); decoder.reset(); decoder.decode(output,pair,true);
                    if(pair.position()==2 && !Character.isSurrogate(pair.get(0)) && !Character.isSurrogate(pair.get(1))) {
                        if(output.position()!=2) throw new AssertionError("non-token");
                        tokens.add(value); sequences.add(new char[]{pair.get(0),pair.get(1)});
                    }
                }
            }
            if(bases.size()!=21 || tokens.size()!=25) throw new AssertionError("profile inventory changed");
            System.err.print(name+"\tB\t");
            for(int i=0;i<bases.size();i++) System.err.printf("%s%04x",i==0?"":",",bases.get(i));
            System.err.println(); System.err.print(name+"\tT\t");
            for(int i=0;i<tokens.size();i++) System.err.printf("%s%04x=%04x%04x",i==0?"":",",tokens.get(i),(int)sequences.get(i)[0],(int)sequences.get(i)[1]);
            System.err.println();
            long encode=0xcbf29ce484222325L, decode=encode; int encodes=0, decodes=0;
            for(int base:bases) for(int next=0;next<=65535;next++) { encode=encode(encode,new char[]{(char)base,(char)next},charset); encodes++; }
            for(int i=0;i<tokens.size();i++) {
                char a=sequences.get(i)[0], b=sequences.get(i)[1];
                char[][] contexts={{a,b},{a},{a,a,b},{a,b,a},{a,b,0xd800},{a,0xd800,b},{a,0xdc00,b},{0xd800,a,b}};
                for(char[] context:contexts) { encode=encode(encode,context,charset); encodes++; }
                for(char[] other:sequences) { encode=encode(encode,new char[]{a,b,other[0],other[1]},charset); encodes++; }
                byte x=(byte)(tokens.get(i)>>8), y=(byte)(int)tokens.get(i);
                byte[][] data={{x,y},{x,y,x,y},{65,x,y,66},{x,y,x},{x,y,(byte)128,x,y},{x},{x,y,(byte)255,65}};
                for(byte[] context:data) { decode=decode(decode,context,charset); decodes++; }
            }
            System.out.printf("%s\t%d\t%016x\t%d\t%016x%n",name,encodes,encode,decodes,decode);
        }
    }
}
