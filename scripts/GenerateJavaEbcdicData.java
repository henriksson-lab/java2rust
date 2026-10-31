import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Public-JDK observations for the six two-mode EBCDIC snapshot profiles. */
public class GenerateJavaEbcdicData {
    static final String[] NAMES={"x-IBM1364","x-IBM930","x-IBM933","x-IBM935","x-IBM937","x-IBM939"};
    static final int ERROR=0x80000000, HAS_UNIT=0x10000, DOUBLE=0x20000;
    static Charset charset; static CharsetDecoder decoder; static CharsetEncoder encoder;
    static final ByteBuffer bytes=ByteBuffer.allocate(16), probe=ByteBuffer.allocate(16);
    static final CharBuffer unit=CharBuffer.allocate(1), chars=CharBuffer.allocate(2);
    static long decoderQueries, encoderQueries;
    static int decoded(boolean db,int first,int second) {
        decoderQueries++;decoder.reset();
        if(db) {
            bytes.clear();bytes.put((byte)14).flip();unit.clear();
            CoderResult r=decoder.decode(bytes,unit,false);
            if(!r.isUnderflow() || bytes.position()!=1 || unit.position()!=0)throw new AssertionError("decoder primer");
        }
        bytes.clear();bytes.put((byte)first);if(second>=0)bytes.put((byte)second);bytes.flip();unit.clear();
        CoderResult result=decoder.decode(bytes,unit,true);
        int consumed=bytes.position(),value=0;
        if(unit.position()==1)value=HAS_UNIT|unit.get(0);
        else if(result.isError()) {consumed+=result.length();value=ERROR|(result.isUnmappable()?0x40000000:0);}
        else if(!result.isUnderflow())throw new AssertionError("non-BMP/multi-unit decoder token");
        if(consumed<1 || consumed>(second<0?1:2))throw new AssertionError("decoder consumption");
        // SI succeeds only in double-byte mode. Probe after the operation,
        // including errors; this retains effects preceding a REPORT result.
        probe.clear();probe.put((byte)15).flip();unit.clear();CoderResult mode=decoder.decode(probe,unit,true);
        if(unit.position()!=0)throw new AssertionError("mode probe output");
        if(mode.isUnderflow() && probe.position()==1)value|=DOUBLE;
        else if(!mode.isMalformed() || mode.length()!=1 || probe.position()!=0)throw new AssertionError("unknown decoder mode");
        return value|(consumed<<24);
    }
    record Encoded(CoderResult result,int consumed,byte[] bytes,boolean db) {}
    static Encoded encoded(boolean db,char[] input) {
        encoderQueries++;encoder.reset();
        if(db) {
            chars.clear();chars.put('\u4e00').flip();bytes.clear();CoderResult r=encoder.encode(chars,bytes,false);
            if(!r.isUnderflow() || chars.hasRemaining() || bytes.position()!=3 || bytes.get(0)!=14)throw new AssertionError("encoder primer");
        }
        chars.clear();chars.put(input).flip();bytes.clear();CoderResult result=encoder.encode(chars,bytes,true);
        byte[] output=Arrays.copyOf(bytes.array(),bytes.position());int consumed=chars.position();
        chars.clear();chars.put('A').flip();probe.clear();CoderResult next=encoder.encode(chars,probe,true);
        if(!next.isUnderflow() || chars.hasRemaining())throw new AssertionError("encoder mode probe");
        boolean after;
        if(probe.position()==1 && (probe.get(0)&255)==0xc1)after=false;
        else if(probe.position()==2 && probe.get(0)==15 && (probe.get(1)&255)==0xc1)after=true;
        else throw new AssertionError("unknown encoder mode");
        return new Encoded(result,consumed,output,after);
    }
    static String decode(byte[] input,int[][] singles,int[] pairs) {
        StringBuilder output=new StringBuilder();boolean db=false;
        for(int position=0;position<input.length;) {
            int action=db && position+1<input.length ? pairs[((input[position]&255)<<8)|(input[position+1]&255)] : singles[db?1:0][input[position]&255];
            if((action&ERROR)!=0)output.append(decoder.replacement());else if((action&HAS_UNIT)!=0)output.append((char)action);
            db=(action&DOUBLE)!=0;position+=(action>>>24)&63;
        }
        return output.toString();
    }
    static byte[] encode(char[] input,int[] mappings) {
        ByteArrayOutputStream output=new ByteArrayOutputStream();boolean db=false;
        for(int i=0;i<input.length;i++) {
            int value=mappings[input[i]];
            if(Character.isSurrogate(input[i])) {
                if(Character.isHighSurrogate(input[i]) && i+1<input.length && Character.isLowSurrogate(input[i+1]))i++;
                value=0;
            }
            if(value==0) {output.writeBytes(encoder.replacement());continue;}
            boolean target=value>>>16==2;
            if(db!=target)output.write(target?14:15);
            if(target)output.write(value>>>8);output.write(value);db=target;
        }
        if(db)output.write(15);return output.toByteArray();
    }
    static void checkDecoder(byte[] input,int[][] singles,int[] pairs) {
        if(!new String(input,charset).equals(decode(input,singles,pairs)))throw new AssertionError("decoder composition: "+charset.name()+" "+Arrays.toString(input));
    }
    static void checkEncoder(char[] input,int[] mappings) {
        if(!Arrays.equals(new String(input).getBytes(charset),encode(input,mappings)))throw new AssertionError("encoder composition: "+charset.name());
    }
    static void little(DataOutputStream output,int value)throws IOException {output.writeByte(value);output.writeByte(value>>>8);output.writeByte(value>>>16);output.writeByte(value>>>24);}
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);
        try(PrintWriter manifest=new PrintWriter(Files.newBufferedWriter(directory.resolve("ebcdic.tsv")))) {
            manifest.println("#java.version=19.0.2; EBC1 explicit next-mode/token actions");
            for(String name:NAMES) {
                charset=Charset.forName(name);decoder=charset.newDecoder();encoder=charset.newEncoder();decoderQueries=0;encoderQueries=0;
                int[][] singles=new int[2][256];int[] pairs=new int[65536],mappings=new int[65536];
                for(int mode=0;mode<2;mode++)for(int first=0;first<256;first++)singles[mode][first]=decoded(mode!=0,first,-1);
                for(int pair=0;pair<=65535;pair++)pairs[pair]=decoded(true,pair>>>8,pair&255);
                int mapped=0;
                for(int point=0;point<=65535;point++) {
                    char[] input={(char)point};Encoded a=encoded(false,input),b=encoded(true,input);
                    if(a.result.isError()) {
                        if(!b.result.isError() || a.result.isMalformed()!=b.result.isMalformed() || a.result.length()!=1 || b.result.length()!=1 || a.consumed!=0 || b.consumed!=0 || a.bytes.length!=0 || b.bytes.length!=0 || a.db || !b.db)throw new AssertionError("contextual encoder error");
                    } else {
                        if(!a.result.isUnderflow() || !b.result.isUnderflow() || a.consumed!=1 || b.consumed!=1 || a.db!=b.db || Character.isSurrogate((char)point))throw new AssertionError("contextual encoder mapping");
                        int value;
                        if(a.db) {
                            if(a.bytes.length!=3 || a.bytes[0]!=14 || b.bytes.length!=2 || a.bytes[1]!=b.bytes[0] || a.bytes[2]!=b.bytes[1])throw new AssertionError("double-byte shift mapping");
                            value=(2<<16)|((b.bytes[0]&255)<<8)|(b.bytes[1]&255);
                        } else {
                            if(a.bytes.length!=1 || b.bytes.length!=2 || b.bytes[0]!=15 || a.bytes[0]!=b.bytes[1])throw new AssertionError("single-byte shift mapping");
                            value=(1<<16)|(a.bytes[0]&255);
                        }
                        mappings[point]=value;mapped++;
                    }
                    checkEncoder(input,mappings);
                }
                for(int point=0;point<=65535;point++)checkEncoder(new char[]{'\u4e00',(char)point,'\u4e00','A'},mappings);
                for(int point=0x10000;point<=0x10ffff;point++) {
                    char[] input=Character.toChars(point);
                    for(boolean mode:new boolean[]{false,true}) {
                        Encoded value=encoded(mode,input);
                        if(!value.result.isUnmappable() || value.result.length()!=2 || value.consumed!=0 || value.bytes.length!=0 || value.db!=mode)throw new AssertionError("supplementary/state support exceeds model");
                    }
                    checkEncoder(input,mappings);
                }
                for(int pair=0;pair<=65535;pair++) {
                    byte first=(byte)(pair>>>8),second=(byte)pair;
                    checkDecoder(new byte[]{first,second},singles,pairs);
                    checkDecoder(new byte[]{14,first,second},singles,pairs);
                    checkDecoder(new byte[]{14,first,second,15,(byte)0xc1},singles,pairs);
                }
                Random random=new Random(0x5eedc0de);
                for(int sample=0;sample<32768;sample++) {
                    byte[] input=new byte[3+sample%29];random.nextBytes(input);checkDecoder(input,singles,pairs);
                    char[] text=new char[2+sample%13];for(int i=0;i<text.length;i++)text[i]=(char)random.nextInt(65536);checkEncoder(text,mappings);
                }
                try(DataOutputStream output=new DataOutputStream(Files.newOutputStream(directory.resolve(name+".ebc")))) {
                    output.writeBytes("EBC1");little(output,mapped);
                    for(int[] table:singles)for(int value:table)little(output,value);
                    for(int value:pairs)little(output,value);
                    for(int point=0;point<=65535;point++)if(mappings[point]!=0) {little(output,point);little(output,mappings[point]);}
                }
                manifest.println(name+"\t"+mapped+"\t"+decoderQueries+"\t"+encoderQueries);
                System.out.println(name+": "+mapped+" mappings, "+decoderQueries+" mode/token probes, "+encoderQueries+" two-mode encoder probes; compositions pass");
            }
        }
    }
}
