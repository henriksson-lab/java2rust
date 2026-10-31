import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Public-JDK observations for Korean/Chinese ISO2022 snapshots. */
public class GenerateJavaIso2022CnKrData {
    static final String[] NAMES={"ISO-2022-KR","ISO-2022-CN","x-ISO-2022-CN-CNS","x-ISO-2022-CN-GB"};
    static final int ERROR=0x80000000,HAS=0x10000,NEED=0x400000;
    static Charset charset;static CharsetDecoder decoder;static CharsetEncoder encoder;static boolean korean;
    static final ByteBuffer bytes=ByteBuffer.allocate(16);static final CharBuffer chars=CharBuffer.allocate(2),out=CharBuffer.allocate(1);
    static long dq,eq;static long[][] singles,pairs;static int[] mappings,reps;static byte[][] designations;
    static final List<long[]> nodes=new ArrayList<>();
    static byte[][] statePrefixes;static String[] stateSignatures;
    static final byte[] PROBE={0x52,0x3b,0x44,0x21,15,65,14,0x52,0x3b,0x44,0x21,15,27,78,0x21,0x21,27,79,0x21,0x25};
    static int observedState() {
        decoder.onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE);
        ByteBuffer input=ByteBuffer.wrap(PROBE);CharBuffer output=CharBuffer.allocate(64);
        CoderResult result=decoder.decode(input,output,true);
        if(!result.isUnderflow() || input.hasRemaining())throw new AssertionError("state observation capacity");
        for(int state=0;state<stateSignatures.length;state++) {
            String signature=stateSignatures[state];
            if(signature.length()!=output.position())continue;
            boolean same=true;for(int i=0;i<signature.length();i++)if(signature.charAt(i)!=output.get(i)) {same=false;break;}
            if(same)return state;
        }
        throw new AssertionError("decoder state outside finite model: "+charset.name());
    }
    static void prime(int plane,boolean shift) {
        decoder.reset().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT);bytes.clear();bytes.put(new byte[]{27,36,41,(byte)(korean?67:plane==0?65:71)});bytes.put((byte)(shift?14:15)).flip();out.clear();
        CoderResult result=decoder.decode(bytes,out,false);if(!result.isUnderflow() || bytes.hasRemaining() || out.position()!=0)throw new AssertionError("decoder primer");
    }
    static long ordinary(int state,int first,int second) {
        dq++;prime(state>>>1,(state&1)!=0);bytes.clear();bytes.put((byte)first);if(second>=0)bytes.put((byte)second);bytes.flip();out.clear();
        CoderResult result=decoder.decode(bytes,out,true);int consumed=bytes.position(),value;
        if(out.position()==1)value=HAS|out.get(0);
        else if(result.isError()) {consumed+=result.length();value=ERROR|(result.isUnmappable()?0x40000000:0);}
        else if(result.isUnderflow())value=0;else throw new AssertionError("ordinary state/width");
        if(consumed<1 || consumed>(second<0?1:2))throw new AssertionError("ordinary consumption");return ((long)observedState()<<32)|Integer.toUnsignedLong(value|(consumed<<24));
    }
    static long escape(byte[] prefix,int length,boolean end) {
        int baseline=0,map=0;
        for(int state=0;state<statePrefixes.length;state++) {
            dq++;prime(state>>>1,(state&1)!=0);bytes.clear();bytes.put(prefix,0,length).flip();out.clear();
            CoderResult result=decoder.decode(bytes,out,end);int consumed=bytes.position(),value;
            if(out.position()==1)value=HAS|out.get(0);
            else if(result.isError()) {consumed+=result.length();value=ERROR|(result.isUnmappable()?0x40000000:0);}
            else if(result.isUnderflow() && consumed==0) {
                if(end || length>=4)throw new AssertionError("unbounded escape");return NEED;
            } else if(result.isUnderflow())value=0;
            else throw new AssertionError("non-BMP escape token");
            if(consumed<1 || consumed>length)throw new AssertionError("escape consumption");
            value|=consumed<<24;
            if(state==0)baseline=value;else if(value!=baseline)throw new AssertionError("state-dependent escape token");
            map|=observedState()<<(state*2);
        }
        return ((long)map<<32)|Integer.toUnsignedLong(baseline);
    }
    static int learn(byte[] prefix,int length) {
        long[] row=new long[257];row[0]=escape(prefix,length,true);
        for(int next=0;next<256;next++) {prefix[length]=(byte)next;long action=escape(prefix,length+1,false);if(action==NEED)action=NEED|learn(prefix,length+1);row[next+1]=action;}
        for(int index=0;index<nodes.size();index++)if(Arrays.equals(row,nodes.get(index)))return index;
        int index=nodes.size();if(index>65535)throw new AssertionError("escape graph size");nodes.add(row);return index;
    }
    static String decode(byte[] input,int root) {
        StringBuilder result=new StringBuilder();int state=0;
        for(int position=0;position<input.length;) {
            int first=input[position]&255;long packed;
            if(first==27) {
                int node=root,cursor=position+1;
                while(true) {
                    long[] row=nodes.get(node);if(cursor==input.length) {packed=row[0];break;}
                    packed=row[1+(input[cursor++]&255)];int low=(int)packed;
                    if((low&ERROR)!=0 || (low&NEED)==0)break;node=low&65535;
                }
                state=((int)(packed>>>32) >>> (state*2))&3;
            } else {
                packed=(state&1)!=0 && first!=14 && first!=15 && position+1<input.length
                    ?pairs[state>>>1][(first<<8)|(input[position+1]&255)]:singles[state][first];
                state=(int)(packed>>>32);
            }
            int action=(int)packed;
            if((action&ERROR)!=0)result.append(decoder.replacement());else if((action&HAS)!=0)result.append((char)action);
            int consumed=(action>>>24)&63;if(consumed<1 || position+consumed>input.length)throw new AssertionError("decoder action");position+=consumed;
        }
        return result.toString();
    }
    static byte[] encode(char[] input) {
        ByteArrayOutputStream result=new ByteArrayOutputStream();boolean shift=false;int flags=0;
        for(int i=0;i<input.length;i++) {
            char unit=input[i];int value=mappings[unit];
            if(Character.isSurrogate(unit)) {if(Character.isHighSurrogate(unit) && i+1<input.length && Character.isLowSurrogate(input[i+1]))i++;value=0;}
            if(value==0) {result.writeBytes(encoder.replacement());continue;}
            int kind=value>>>24;
            if(kind==0) {if(shift) {result.write(15);shift=false;}result.write(value);if(unit==10)flags=0;}
            else {
                int bit=1<<(kind-1);if((flags&bit)==0) {result.writeBytes(designations[kind-1]);flags|=bit;}
                if(kind==1) {if(!shift) {result.write(14);shift=true;}}
                else {result.write(27);result.write(kind==2?78:79);}
                result.write(value>>>8);result.write(value);
            }
        }
        return result.toByteArray();
    }
    static byte[] concat(byte[]... parts) {ByteArrayOutputStream result=new ByteArrayOutputStream();for(byte[] p:parts)result.writeBytes(p);return result.toByteArray();}
    static void checkDecode(byte[] input,int root) {if(!new String(input,charset).equals(decode(input,root)))throw new AssertionError("decode "+charset.name()+" "+Arrays.toString(input));}
    static void checkEncode(char[] input) {if(!Arrays.equals(new String(input).getBytes(charset),encode(input)))throw new AssertionError("encode "+charset.name()+" "+Arrays.toString(input));}
    static void little(DataOutputStream out,int value)throws IOException {out.writeByte(value);out.writeByte(value>>>8);out.writeByte(value>>>16);out.writeByte(value>>>24);}
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);
        try(PrintWriter meta=new PrintWriter(Files.newBufferedWriter(directory.resolve("iso2022cnkr.tsv")))) {
            meta.println("#java.version=19.0.2; ICK2 next-state/designation snapshots");
            for(String name:NAMES) {
                charset=Charset.forName(name);korean=name.equals("ISO-2022-KR");decoder=charset.newDecoder();dq=0;eq=0;nodes.clear();
                statePrefixes=new byte[korean?2:4][];stateSignatures=new String[statePrefixes.length];
                for(int state=0;state<statePrefixes.length;state++) {
                    statePrefixes[state]=new byte[]{27,36,41,(byte)(korean?67:state<2?65:71),(byte)((state&1)==0?15:14)};
                    stateSignatures[state]=new String(concat(statePrefixes[state],PROBE),charset);
                    for(int earlier=0;earlier<state;earlier++)if(stateSignatures[state].equals(stateSignatures[earlier]))throw new AssertionError("ambiguous decoder state probe");
                }
                singles=new long[4][256];pairs=new long[2][65536];mappings=new int[65536];reps=new int[]{65,-1,-1,-1};
                designations=new byte[][]{{27,36,41,(byte)(korean?67:name.equals("x-ISO-2022-CN-CNS")?71:65)},{27,36,42,72},{27,36,43,73}};
                for(int state=0;state<(korean?2:4);state++)for(int first=0;first<256;first++)if(first!=27) {
                    singles[state][first]=ordinary(state,first,-1);
                    if((state&1)!=0 && first!=14 && first!=15)for(int second=0;second<256;second++)pairs[state>>>1][(first<<8)|second]=ordinary(state,first,second);
                }
                byte[] prefix=new byte[4];prefix[0]=27;int root=learn(prefix,1);int kindMask=0;
                if(charset.canEncode()) {
                    encoder=charset.newEncoder();if(!Arrays.equals(encoder.replacement(),new byte[]{63}))throw new AssertionError("replacement profile");
                    for(int point=0;point<=0x10ffff;point++) {
                        eq++;char[] input=point<=65535?new char[]{(char)point}:Character.toChars(point);
                        encoder.reset();chars.clear();chars.put(input).flip();bytes.clear();CoderResult result=encoder.encode(chars,bytes,true);
                        if(result.isUnderflow())result=encoder.flush(bytes);
                        if(result.isError()) {if(chars.position()!=0 || bytes.position()!=0 || result.length()!=input.length)throw new AssertionError("encoder error effects");}
                        else {
                            if(point>65535 || Character.isSurrogate((char)point) || !result.isUnderflow() || chars.hasRemaining())throw new AssertionError("encoder domain");
                            byte[] value=Arrays.copyOf(bytes.array(),bytes.position());int kind,payload;
                            if(value.length==1 && point<128) {kind=0;payload=value[0]&255;}
                            else if(value.length==7 && Arrays.equals(Arrays.copyOf(value,4),designations[0]) && value[4]==14) {kind=1;payload=((value[5]&255)<<8)|(value[6]&255);}
                            else if(value.length==8 && value[4]==27 && (value[5]==78 || value[5]==79)) {
                                kind=value[5]==78?2:3;if(!Arrays.equals(Arrays.copyOf(value,4),designations[kind-1]))throw new AssertionError("single-shift designation");payload=((value[6]&255)<<8)|(value[7]&255);
                            } else throw new AssertionError("encoder token layout: "+name+" "+point+" "+Arrays.toString(value));
                            mappings[point]=(kind<<24)|((kind==0?1:2)<<16)|payload;kindMask|=1<<kind;if(reps[kind]<0)reps[kind]=point;
                        }
                        if(point<=65535)checkEncode(input);else if(!Arrays.equals(new String(input).getBytes(charset),new byte[]{63}))throw new AssertionError("supplementary replacement");
                    }
                    int allowed=kindMask>>>1;
                    for(int flags=0;flags<8;flags++)if((flags&~allowed)==0)for(int shifted=0;shifted<2;shifted++)if(shifted==0 || (flags&1)!=0) {
                        List<Character> prime=new ArrayList<>();for(int kind=1;kind<4;kind++)if((flags&(1<<(kind-1)))!=0)prime.add((char)reps[kind]);if(shifted==0)prime.add('A');
                        List<Character> tail=new ArrayList<>();for(int pass=0;pass<2;pass++) {for(int kind=1;kind<4;kind++)if(reps[kind]>=0)tail.add((char)reps[kind]);tail.add('A');if(pass==0)tail.add('\n');}
                        for(int point=0;point<=65535;point++) {
                            char[] input=new char[prime.size()+1+tail.size()];int i=0;for(char c:prime)input[i++]=c;input[i++]=(char)point;for(char c:tail)input[i++]=c;checkEncode(input);
                        }
                        for(int point:new int[]{0x10000,0x1f600,0x2000b,0x10ffff}) {
                            char[] input=new char[prime.size()+2+tail.size()];int i=0;for(char c:prime)input[i++]=c;for(char c:Character.toChars(point))input[i++]=c;for(char c:tail)input[i++]=c;checkEncode(input);
                        }
                    }
                }
                byte[] tail={0x52,0x3b,0x44,0x21,15,65,14,0x52,0x3b,0x44,0x21,15};
                for(int plane=0;plane<(korean?1:2);plane++)for(int shift=0;shift<2;shift++) {
                    byte[] prime={27,36,41,(byte)(korean?67:plane==0?65:71),(byte)(shift==0?15:14)};
                    for(int value=0;value<=65535;value++)checkDecode(concat(prime,new byte[]{(byte)(value>>>8),(byte)value},tail),root);
                }
                Random random=new Random(0x5eedc0de);
                for(int sample=0;sample<32768;sample++) {
                    byte[] input=new byte[1+sample%31];random.nextBytes(input);checkDecode(input,root);
                    if(charset.canEncode()) {char[] text=new char[2+sample%13];for(int i=0;i<text.length;i++)text[i]=(char)random.nextInt(65536);checkEncode(text);}
                }
                try(DataOutputStream output=new DataOutputStream(Files.newOutputStream(directory.resolve(name+".ick")))) {
                    output.writeBytes("ICK2");for(int value:new int[]{korean?1:0,charset.canEncode()?1:0,nodes.size(),root,kindMask,designations[0][3]})little(output,value);
                    for(long[][] tables:new long[][][]{singles,pairs})for(long[] table:tables)for(long value:table) {little(output,(int)value);little(output,(int)(value>>>32));}
                    for(long[] table:nodes)for(long value:table) {little(output,(int)value);little(output,(int)(value>>>32));}if(charset.canEncode())for(int value:mappings)little(output,value);
                }
                meta.println(name+"\t"+(korean?1:0)+"\t"+charset.canEncode()+"\t"+nodes.size()+"\t"+kindMask+"\t"+dq+"\t"+eq+"\t"+reps[1]+","+reps[2]+","+reps[3]);
                System.out.println(name+": "+nodes.size()+" escape nodes; encoder kinds="+kindMask+"; designation/shift/newline compositions pass");
            }
        }
    }
}
