import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Public-JDK observations for Japanese ISO2022 snapshot profiles. */
public class GenerateJavaIso2022JpData {
    static final String[] NAMES={"ISO-2022-JP","ISO-2022-JP-2","x-windows-50220","x-windows-50221","x-windows-iso2022jp"};
    static final byte[][] ESC={{27,40,66},{27,40,74},{27,40,73},{27,36,66},{27,36,40,68}};
    static final int ERROR=0x80000000, HAS=0x10000, SHIFT=0x100000, NEED=0x400000;
    static Charset charset;static CharsetDecoder decoder;static CharsetEncoder encoder;
    static final ByteBuffer bytes=ByteBuffer.allocate(32);static final CharBuffer chars=CharBuffer.allocate(2),out=CharBuffer.allocate(1);
    static int[] primers;static long dq,eq;static int decMask,encMask;
    static final List<int[]> nodes=new ArrayList<>();
    static int[][] singles,pairs,encRows;static int[] unmapped,malformed;
    record Span(CoderResult result,int consumed,byte[] bytes) {}
    static Span encode(int mode,char[] input,boolean replace) {
        eq++;encoder.reset().onMalformedInput(replace?CodingErrorAction.REPLACE:CodingErrorAction.REPORT)
            .onUnmappableCharacter(replace?CodingErrorAction.REPLACE:CodingErrorAction.REPORT);
        if(mode!=0) {
            chars.clear();chars.put((char)primers[mode]).flip();bytes.clear();CoderResult r=encoder.encode(chars,bytes,false);
            if(!r.isUnderflow() || chars.hasRemaining())throw new AssertionError("encoder primer");
        }
        chars.clear();chars.put(input).flip();bytes.clear();CoderResult result=encoder.encode(chars,bytes,true);
        return new Span(result,chars.position(),Arrays.copyOf(bytes.array(),bytes.position()));
    }
    static byte[] emitted(int word,int mode) {
        ByteArrayOutputStream b=new ByteArrayOutputStream();int target=word>>>24;
        if(target!=mode)b.writeBytes(ESC[target]);
        int length=(word>>>16)&255;if(length==2)b.write(word>>>8);else if(length!=1)throw new AssertionError("encoder payload width");
        b.write(word);return b.toByteArray();
    }
    static int word(Span span,int mode,int length) {
        if(!span.result.isUnderflow() || span.consumed!=length)throw new AssertionError("encoder completion");
        byte[] b=span.bytes;int target=mode,offset=0;
        for(int candidate=0;candidate<5;candidate++) {
            byte[] escape=ESC[candidate];
            if(b.length>escape.length && Arrays.equals(Arrays.copyOf(b,escape.length),escape)) {target=candidate;offset=escape.length;break;}
        }
        int size=b.length-offset;if(size<1 || size>2)throw new AssertionError("encoder representation");
        int value=(target<<24)|(size<<16);for(int i=offset;i<b.length;i++)value|=(b[i]&255)<<(8*(b.length-i-1));
        if(!Arrays.equals(b,emitted(value,mode)))throw new AssertionError("redundant/noncanonical escape");return value;
    }
    static void prime(int mode) {
        decoder.reset();bytes.clear();bytes.put(ESC[mode]).flip();out.clear();CoderResult result=decoder.decode(bytes,out,false);
        if(!result.isUnderflow() || bytes.hasRemaining() || out.position()!=0)throw new AssertionError("decoder primer");
    }
    static int ordinary(int mode,int first,int second) {
        dq++;prime(mode);bytes.clear();bytes.put((byte)first);if(second>=0)bytes.put((byte)second);bytes.flip();out.clear();
        CoderResult result=decoder.decode(bytes,out,true);int consumed=bytes.position(),value;
        if(out.position()==1)value=HAS|out.get(0);
        else if(result.isError()) {consumed+=result.length();value=ERROR|(result.isUnmappable()?0x40000000:0);}
        else throw new AssertionError("ordinary token state/width");
        if(consumed<1 || consumed>(second<0?1:2))throw new AssertionError("ordinary consumption");return value|(consumed<<24);
    }
    static int escape(byte[] prefix,int length,boolean end) {
        dq++;decoder.reset();bytes.clear();bytes.put(prefix,0,length).flip();out.clear();CoderResult result=decoder.decode(bytes,out,end);
        if(out.position()!=0)throw new AssertionError("escape output");
        if(result.isError()) {
            if(bytes.position()!=0)throw new AssertionError("partial escape side effect");
            return ERROR|(result.isUnmappable()?0x40000000:0)|(result.length()<<24);
        }
        if(!result.isUnderflow())throw new AssertionError("escape result");
        if(bytes.position()==0) {if(end || length>=4)throw new AssertionError("unbounded escape");return NEED;}
        if(bytes.position()!=length)throw new AssertionError("escape consumption");
        for(int mode=0;mode<5;mode++)if(Arrays.equals(Arrays.copyOf(prefix,length),ESC[mode]))return (length<<24)|SHIFT|(mode<<16);
        if(Arrays.equals(Arrays.copyOf(prefix,length),new byte[]{27,36,64}))return (length<<24)|SHIFT|(3<<16);
        throw new AssertionError("unknown escape");
    }
    static int learn(byte[] prefix,int length) {
        int[] row=new int[257];row[0]=escape(prefix,length,true);
        for(int next=0;next<256;next++) {prefix[length]=(byte)next;int value=escape(prefix,length+1,false);if(value==NEED)value=NEED|learn(prefix,length+1);row[next+1]=value;}
        for(int index=0;index<nodes.size();index++)if(Arrays.equals(nodes.get(index),row))return index;
        int index=nodes.size();nodes.add(row);return index;
    }
    static String decode(byte[] input,int root) {
        StringBuilder result=new StringBuilder();int mode=0,saved=0;
        for(int position=0;position<input.length;) {
            int first=input[position]&255,value;
            if(first==14) {saved=mode;mode=2;position++;continue;}
            if(first==15) {mode=saved;position++;continue;}
            if(first==27) {
                int node=root,cursor=position+1;
                while(true) {
                    int[] row=nodes.get(node);
                    if(cursor==input.length) {value=row[0];break;}
                    value=row[1+(input[cursor++]&255)];if((value&ERROR)!=0 || (value&NEED)==0)break;node=value&65535;
                }
                if((value&ERROR)==0) {if((value&SHIFT)==0)throw new AssertionError("escape action");mode=(value>>>16)&7;}
            } else value=mode>=3 && position+1<input.length?pairs[mode-3][(first<<8)|(input[position+1]&255)]:singles[mode][first];
            if((value&ERROR)!=0)result.append(decoder.replacement());else if(first!=27 && (value&HAS)!=0)result.append((char)value);
            int consumed=(value>>>24)&63;if(consumed<1 || position+consumed>input.length)throw new AssertionError("decoder action");position+=consumed;
        }
        return result.toString();
    }
    static byte[] encode(char[] input) {
        ByteArrayOutputStream result=new ByteArrayOutputStream();int mode=0;
        for(int i=0;i<input.length;i++) {
            int word;
            if(Character.isSurrogate(input[i])) {
                if(Character.isHighSurrogate(input[i]) && i+1<input.length && Character.isLowSurrogate(input[i+1])) {word=unmapped[mode];i++;}
                else word=malformed[mode];
            } else word=encRows[mode][input[i]];
            result.writeBytes(emitted(word,mode));mode=word>>>24;
        }
        if(mode!=0)result.writeBytes(ESC[0]);return result.toByteArray();
    }
    static byte[] concat(byte[]... parts) {ByteArrayOutputStream out=new ByteArrayOutputStream();for(byte[] part:parts)out.writeBytes(part);return out.toByteArray();}
    static void checkDecode(byte[] data,int root) {if(!new String(data,charset).equals(decode(data,root)))throw new AssertionError("decoder composition "+charset.name()+" "+Arrays.toString(data));}
    static void checkEncode(char[] units) {if(!Arrays.equals(new String(units).getBytes(charset),encode(units)))throw new AssertionError("encoder composition "+charset.name()+" "+Arrays.toString(units));}
    static void little(DataOutputStream out,int value)throws IOException {out.writeByte(value);out.writeByte(value>>>8);out.writeByte(value>>>16);out.writeByte(value>>>24);}
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);
        try(PrintWriter meta=new PrintWriter(Files.newBufferedWriter(directory.resolve("iso2022jp.tsv")))) {
            meta.println("#java.version=19.0.2; JJP1 REPLACE actions/current-saved decoder modes");
            for(String name:NAMES) {
                charset=Charset.forName(name);decoder=charset.newDecoder();encoder=charset.newEncoder();dq=0;eq=0;nodes.clear();decMask=0;encMask=1;
                singles=new int[5][256];pairs=new int[2][65536];encRows=new int[5][65536];unmapped=new int[5];malformed=new int[5];primers=new int[]{0,-1,-1,-1,-1};
                for(int mode=0;mode<5;mode++) {
                    decoder.reset();bytes.clear();bytes.put(ESC[mode]).flip();out.clear();CoderResult r=decoder.decode(bytes,out,false);
                    if(r.isUnderflow() && !bytes.hasRemaining() && out.position()==0)decMask|=1<<mode;
                }
                if((decMask&15)!=15)throw new AssertionError("base decoder modes");
                for(int mode=0;mode<5;mode++)if((decMask&(1<<mode))!=0) {
                    for(int first=0;first<256;first++)if(first!=14 && first!=15 && first!=27) {
                        singles[mode][first]=ordinary(mode,first,-1);
                        if(mode>=3)for(int second=0;second<256;second++)pairs[mode-3][(first<<8)|second]=ordinary(mode,first,second);
                    }
                }
                byte[] prefix=new byte[4];prefix[0]=27;int root=learn(prefix,1);
                // Discover reachable encoder modes from real successful mappings.
                for(int point=0;point<=65535;point++) {
                    Span value=encode(0,new char[]{(char)point},false);
                    if(!value.result.isError()) {int word=word(value,0,1),target=word>>>24;if(primers[target]<0)primers[target]=point;encMask|=1<<target;}
                }
                for(int mode=0;mode<5;mode++)if((encMask&(1<<mode))!=0) {
                    for(int point=0;point<=65535;point++) {
                        char[] input={(char)point};Span raw=encode(mode,input,false);Span value=raw.result.isError()?encode(mode,input,true):raw;
                        encRows[mode][point]=word(value,mode,1);
                        if(((encMask>>>(encRows[mode][point]>>>24))&1)==0)throw new AssertionError("unreachable encoder target");
                    }
                    malformed[mode]=encRows[mode][0xd800];
                    unmapped[mode]=word(encode(mode,Character.toChars(0x10000),true),mode,2);
                    for(int point=0x10000;point<=0x10ffff;point++)if(word(encode(mode,Character.toChars(point),true),mode,2)!=unmapped[mode])throw new AssertionError("supplementary support exceeds model");
                }
                for(int point=0;point<=65535;point++) {
                    checkEncode(new char[]{(char)point});
                    for(int mode=0;mode<5;mode++)if((encMask&(1<<mode))!=0)checkEncode(new char[]{(char)primers[mode],(char)point,'\u3042','A'});
                }
                for(int point=0x10000;point<=0x10ffff;point++)checkEncode(Character.toChars(point));
                for(int current=0;current<5;current++)if((decMask&(1<<current))!=0)for(int saved=0;saved<5;saved++)if((decMask&(1<<saved))!=0) {
                    byte[] prime=concat(ESC[saved],new byte[]{14},ESC[current]);
                    for(int value=0;value<=65535;value++) {
                        byte[] data=concat(prime,new byte[]{(byte)(value>>>8),(byte)value},new byte[]{15,92,126,36,34});checkDecode(data,root);
                    }
                }
                Random random=new Random(0x5eedc0de);
                for(int value=0;value<=65535;value++)checkDecode(concat(new byte[]{27,36,64},new byte[]{(byte)(value>>>8),(byte)value},new byte[]{15,92,126,36,34}),root);
                for(int sample=0;sample<32768;sample++) {
                    byte[] data=new byte[1+sample%31];random.nextBytes(data);checkDecode(data,root);
                    char[] units=new char[2+sample%13];for(int i=0;i<units.length;i++)units[i]=(char)random.nextInt(65536);checkEncode(units);
                }
                List<int[]> rows=new ArrayList<>();int[] indices=new int[5];Arrays.fill(indices,-1);
                // Surrogates use the explicit pair/malformed actions above;
                // their unreachable direct-row slots have one canonical value.
                for(int mode=0;mode<5;mode++)Arrays.fill(encRows[mode],0xd800,0xe000,malformed[0]);
                for(int mode=0;mode<5;mode++)if((encMask&(1<<mode))!=0) {int row=0;while(row<rows.size() && !Arrays.equals(rows.get(row),encRows[mode]))row++;if(row==rows.size())rows.add(encRows[mode]);indices[mode]=row;}
                try(DataOutputStream output=new DataOutputStream(Files.newOutputStream(directory.resolve(name+".jjp")))) {
                    output.writeBytes("JJP1");for(int value:new int[]{decMask,encMask,nodes.size(),root,rows.size()})little(output,value);
                    for(int[] table:new int[][]{indices,unmapped,malformed})for(int value:table)little(output,value);
                    for(int[] table:singles)for(int value:table)little(output,value);
                    for(int[] table:pairs)for(int value:table)little(output,value);
                    for(int[] table:nodes)for(int value:table)little(output,value);
                    for(int[] table:rows)for(int value:table)little(output,value);
                }
                meta.println(name+"\t"+decMask+"\t"+encMask+"\t"+nodes.size()+"\t"+rows.size()+"\t"+dq+"\t"+eq);
                System.out.println(name+": decoder mask="+decMask+", encoder mask="+encMask+", escape nodes="+nodes.size()+", unique encoder rows="+rows.size()+"; current/saved mode and REPLACE compositions pass");
            }
        }
    }
}
