import java.nio.*;
import java.nio.charset.*;

/** Independent pinned-JDK selection, strict candidate and whole-String evidence. */
public class JapaneseAutoOracle {
    static final Charset AUTO=Charset.forName("x-JISAutoDetect"), SJIS=Charset.forName("Shift_JIS"), EUC=Charset.forName("EUC-JP"), JIS=Charset.forName("ISO-2022-JP");
    static final Charset[] CANDIDATES={SJIS,EUC,JIS};
    static long mix(long hash,int value){return(hash^value)*0x100000001b3L;}
    static long units(long hash,CharBuffer output){hash=mix(hash,output.position());for(int i=0;i<output.position();i++)hash=mix(hash,output.get(i));return hash;}
    static class Group {
        long count=0, selected=0xcbf29ce484222325L, decoded=selected;
        long[] probes={selected,selected,selected};
        void feed(byte[] bytes){
            count++;
            CharsetDecoder d=AUTO.newDecoder();
            d.decode(ByteBuffer.wrap(bytes),CharBuffer.allocate(bytes.length*2+8),false);
            int choice=!d.isCharsetDetected()?0:switch(d.detectedCharset().name()){case "Shift_JIS"->1;case "EUC-JP"->2;case "ISO-2022-JP"->3;default->throw new AssertionError();};
            selected=mix(selected,choice);
            String s=new String(bytes,AUTO);decoded=mix(decoded,s.length());for(int i=0;i<s.length();i++)decoded=mix(decoded,s.charAt(i));
            for(int i=0;i<CANDIDATES.length;i++){
                ByteBuffer in=ByteBuffer.wrap(bytes);CharBuffer out=CharBuffer.allocate(bytes.length*2+8);
                CoderResult result=CANDIDATES[i].newDecoder().decode(in,out,false);
                long h=mix(probes[i],in.position());h=mix(h,result.isError()?1:0);probes[i]=units(h,out);
            }
        }
        void print(String label){System.out.printf("%s\t%d\t%016x\t%016x\t%016x\t%016x\t%016x%n",label,count,selected,decoded,probes[0],probes[1],probes[2]);}
    }
    static byte[] join(byte[] prefix,byte[] suffix){byte[] b=new byte[prefix.length+suffix.length];System.arraycopy(prefix,0,b,0,prefix.length);System.arraycopy(suffix,0,b,prefix.length,suffix.length);return b;}
    public static void main(String[] args){
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(int length=0;length<=3;length++){
            Group g=new Group();byte[] b=new byte[length];int limit=1<<(8*length);
            for(int value=0;value<limit;value++){for(int p=0;p<length;p++)b[p]=(byte)(value>>>(8*(length-1-p)));g.feed(b);}g.print("length-"+length);
        }
        byte[][] prefixes={{27,36,66},{27,40,74},{27,40,73},{27,36,64},{27,36,66,14},{27,36,66,14,27,40,74,15},{65,66},{(byte)164,(byte)162},{(byte)142,(byte)166}};
        for(int i=0;i<prefixes.length;i++){
            Group g=new Group();for(int value=0;value<65536;value++)g.feed(join(prefixes[i],new byte[]{(byte)(value>>>8),(byte)value}));g.print("prefix-"+i);
        }
        Group random=new Group();int state=0x5eedc0de;
        for(int sample=0;sample<200000;sample++){
            byte[] b=new byte[3+sample%61];for(int i=0;i<b.length;i++){state^=state<<13;state^=state>>>17;state^=state<<5;b[i]=(byte)state;}random.feed(b);
        }random.print("random");
        Group ambiguous=new Group();byte[][] tokens={{(byte)164,(byte)162},{(byte)164,(byte)164},{(byte)165,(byte)171},{(byte)142,(byte)166},{(byte)198,(byte)252},{(byte)143,(byte)162,(byte)175},{65},{27,36,66,36,34},{(byte)255}};
        for(byte[] a:tokens)for(byte[] b:tokens)for(byte[] c:tokens)for(byte[] d:tokens)ambiguous.feed(join(join(a,b),join(c,d)));ambiguous.print("ambiguous");
    }
}
