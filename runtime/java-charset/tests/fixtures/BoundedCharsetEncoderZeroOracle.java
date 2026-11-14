import java.nio.*;
import java.nio.charset.*;
import java.io.*;
import java.util.*;

public final class BoundedCharsetEncoderZeroOracle {
    static final String[] NAMES=Charset.availableCharsets().keySet().toArray(new String[0]);
    static final String[] LABELS={"ascii","bmp","shift","high","pair","low","jis","mixed","cnplanes","empty","prefix","ascii-prefix","ascii-kana-prefix"};
    static final char[][] SAMPLES={{65},{0xe9,0x4e00,0x3042,0xac00},{0x4e00,65,0x3042,10,0x4e00},{0xd800},{0xd83d,0xde00},{0xdc00,65},{0x02e9,0x02e5,0x304b,0x309a,0x00e6,0x0300},{65,0x4e00,0xd800,66,0xdc00,0xd83d,0xde00,0x304b,0x309a,10},{167,19975,13345,65,19975,13345,10,167,19975,13345},{},{0x02e5},{65,0x02e9},{65,0x304b}};
    static final char[] HEX="0123456789abcdef".toCharArray();
    static String bytes(byte[] data){char[] out=new char[data.length*2];for(int i=0;i<data.length;i++){out[i*2]=HEX[(data[i]&255)>>>4];out[i*2+1]=HEX[data[i]&15];}return new String(out);}
    static String units(char[] data){StringBuilder b=new StringBuilder();for(char v:data){b.append(HEX[v>>>12]).append(HEX[(v>>>8)&15]).append(HEX[(v>>>4)&15]).append(HEX[v&15]);}return b.toString();}
    static CharsetEncoder encoder(Charset cs){return cs.newEncoder().onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE);}
    static byte[] expected(Charset cs,char[] sample)throws Exception{ByteBuffer b=encoder(cs).encode(CharBuffer.wrap(sample));byte[] a=new byte[b.remaining()];b.get(a);return a;}
    static void trace(Charset cs,String label,char[] sample,boolean split,int seed)throws Exception{
        CharsetEncoder e=encoder(cs);CharBuffer input=CharBuffer.wrap(sample);input.limit(split?Math.min(1,sample.length):sample.length);
        boolean end=!split;int turn=0;ByteArrayOutputStream all=new ByteArrayOutputStream();
        while(true){
            if(++turn>512)throw new AssertionError("No bounded progress: "+cs+"/"+label);
            int available=((seed+turn-2)%9);ByteBuffer output=ByteBuffer.allocate(8);output.position(8-available);int start=output.position();int old=input.position();int limit=input.limit();
            CoderResult r=e.encode(input,output,end);byte[] emitted=Arrays.copyOfRange(output.array(),start,output.position());all.write(emitted);
            System.out.println(cs.name()+"\t"+label+"\t"+(split?"split":"whole-end")+"\t"+seed+"\t"+turn+"\tencode\t"+old+"\t"+limit+"\t"+(input.position()-old)+"\t"+available+"\t"+emitted.length+"\t"+bytes(emitted)+"\t"+r+"\t"+end+"\t"+units(sample));
            if(r.isError())throw new AssertionError("REPLACE returned "+r);
            if(r.isOverflow())continue;
            if(!r.isUnderflow())throw new AssertionError(r);
            if(!end){if(input.limit()<sample.length){input.limit(input.limit()+1);}else{end=true;}continue;}
            if(input.hasRemaining())throw new AssertionError("Ended with input remaining");break;
        }
        while(true){
            if(++turn>512)throw new AssertionError("No flush progress");int available=((seed+turn-2)%9);ByteBuffer output=ByteBuffer.allocate(8);output.position(8-available);int start=output.position();CoderResult r=e.flush(output);byte[] emitted=Arrays.copyOfRange(output.array(),start,output.position());all.write(emitted);
            System.out.println(cs.name()+"\t"+label+"\t"+(split?"split":"whole-end")+"\t"+seed+"\t"+turn+"\tflush\t"+input.position()+"\t"+input.limit()+"\t0\t"+available+"\t"+emitted.length+"\t"+bytes(emitted)+"\t"+r+"\ttrue\t"+units(sample));
            if(r.isUnderflow())break;if(!r.isOverflow())throw new AssertionError(r);
        }
        if(!Arrays.equals(all.toByteArray(),expected(cs,sample)))throw new AssertionError("Bounded bytes differ from complete encoder: "+cs+"/"+label+"/"+split+"/"+seed);
    }
    public static void main(String[] args)throws Exception{
        if(!System.getProperty("java.version").equals("19.0.2"))throw new AssertionError("Pinned19.0.2 required");
        System.out.println("charset\tsample\tmode\tseed\tstep\tphase\tinput_before\tinput_limit\tconsumed\toutput_available\tproduced\thex\tresult\tend\tinput_hex");
        int profiles=0,traces=0,noEncoder=0;
        for(String name:NAMES){Charset cs=Charset.forName(name);if(!cs.canEncode()){try{encoder(cs);throw new AssertionError("NoEncoder succeeded");}catch(UnsupportedOperationException good){System.err.println("NO_ENCODER\t"+cs.name());noEncoder++;}continue;}profiles++;
            for(int sample=0;sample<SAMPLES.length;sample++)for(boolean split:new boolean[]{false,true})for(int seed=1;seed<=9;seed++){trace(cs,LABELS[sample],SAMPLES[sample],split,seed);traces++;}
        }
        System.err.println("PASS\tprofiles="+profiles+"\ttraces="+traces+"\tnoEncoder="+noEncoder);
    }
}
