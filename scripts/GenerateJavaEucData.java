import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Public-JDK observations for bounded, stateless variable-width codecs. */
public class GenerateJavaEucData {
    static final int NEED=0x400000, ERROR=0x80000000;
    static final String[] NAMES={"EUC-JP","x-euc-jp-linux","x-eucJP-Open","x-IBM29626C","x-IBM33722","x-IBM964","x-EUC-TW"};
    static final ByteBuffer input=ByteBuffer.allocate(8);
    static final CharBuffer single=CharBuffer.allocate(1), pair=CharBuffer.allocate(2);
    static CharsetDecoder decoder;
    static final List<int[]> nodes=new ArrayList<>();
    static final Map<Node,Integer> intern=new HashMap<>();
    static long queries;
    record Node(int[] values) {
        @Override public int hashCode() { return Arrays.hashCode(values); }
        @Override public boolean equals(Object other) { return other instanceof Node node && Arrays.equals(values,node.values); }
    }
    static int action(byte[] prefix, int length, boolean end) {
        queries++; decoder.reset(); input.clear(); input.put(prefix,0,length).flip(); single.clear();
        CoderResult result=decoder.decode(input,single,end);
        if(single.position()==1) return (input.position()<<24)|single.get(0);
        if(result.isOverflow()) {
            decoder.reset(); input.rewind(); pair.clear(); result=decoder.decode(input,pair,end);
            if(pair.position()!=2 || !Character.isSurrogatePair(pair.get(0),pair.get(1))) throw new AssertionError("non-scalar token");
            return (input.position()<<24)|Character.toCodePoint(pair.get(0),pair.get(1));
        }
        if(input.position()!=0) throw new AssertionError("stateful decoder");
        if(result.isError()) return ERROR|(result.isUnmappable()?0x40000000:0)|(result.length()<<24);
        if(!result.isUnderflow()) throw new AssertionError("unexpected decoder result");
        if(length==0) return 0;
        if(end || length>=4) throw new AssertionError("unbounded/incomplete terminal token");
        return NEED;
    }
    static int learn(byte[] prefix, int length) {
        int[] row=new int[257]; row[0]=action(prefix,length,true);
        for(int next=0;next<256;next++) {
            prefix[length]=(byte)next;
            int value=action(prefix,length+1,false);
            if(value==NEED) value=NEED|learn(prefix,length+1);
            row[next+1]=value;
        }
        Node key=new Node(row); Integer existing=intern.get(key);
        if(existing!=null) return existing;
        int index=nodes.size(); if(index>=0x200000) throw new AssertionError("prefix graph too large");
        nodes.add(row);intern.put(key,index);return index;
    }
    static String model(byte[] bytes, int root) {
        StringBuilder units=new StringBuilder();
        for(int position=0;position<bytes.length;) {
            int state=root, cursor=position, value;
            while(true) {
                int[] row=nodes.get(state);
                if(cursor==bytes.length) { value=row[0]; break; }
                value=row[1+(bytes[cursor++]&255)];
                if((value&NEED)==0 || (value&ERROR)!=0) break;
                state=value&0x1fffff;
            }
            int consumed=(value>>>24)&63;
            if(consumed<1 || position+consumed>bytes.length) throw new AssertionError("bad token length");
            if((value&ERROR)!=0) units.append(decoder.replacement());
            else units.appendCodePoint(value&0x1fffff);
            position+=consumed;
        }
        return units.toString();
    }
    static byte[] model(char[] units, byte[][] encoded, byte[] replacement) {
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        for(int i=0;i<units.length;i++) {
            int point=units[i];
            if(Character.isSurrogate(units[i])) {
                if(Character.isHighSurrogate(units[i]) && i+1<units.length && Character.isLowSurrogate(units[i+1])) point=Character.toCodePoint(units[i],units[++i]);
                else {out.writeBytes(replacement);continue;}
            }
            out.writeBytes(encoded[point]==null ? replacement : encoded[point]);
        }
        return out.toByteArray();
    }
    static void little(DataOutputStream out,int value) throws IOException {
        out.writeByte(value);out.writeByte(value>>>8);out.writeByte(value>>>16);out.writeByte(value>>>24);
    }
    public static void main(String[] args) throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);
        try(PrintWriter manifest=new PrintWriter(Files.newBufferedWriter(directory.resolve("euc.tsv")))) {
            manifest.println("#java.version=19.0.2; EUC1 little-endian prefix graph");
            for(String name:NAMES) {
                Charset charset=Charset.forName(name);decoder=charset.newDecoder();nodes.clear();intern.clear();queries=0;
                int root=learn(new byte[4],0);
                CharsetEncoder encoder=charset.newEncoder();byte[][] encoded=new byte[0x110000][];
                ByteBuffer bytes=ByteBuffer.allocate(8);CharBuffer chars=CharBuffer.allocate(2);int mapped=0,supplementary=0;
                for(int point=0;point<=0x10ffff;point++) {
                    char[] units=point<=65535 ? new char[]{(char)point} : Character.toChars(point);
                    encoder.reset();chars.clear();chars.put(units).flip();bytes.clear();
                    CoderResult result=encoder.encode(chars,bytes,true);
                    if(result.isUnderflow()) result=encoder.flush(bytes);
                    if(result.isError()) {
                        if(chars.position()!=0 || bytes.position()!=0 || result.length()!=units.length) throw new AssertionError("stateful encoder/error");
                    } else {
                        if(!result.isUnderflow() || chars.hasRemaining() || bytes.position()<1 || bytes.position()>4 || (point>=0xd800 && point<=0xdfff)) throw new AssertionError("non-token encoder");
                        encoded[point]=Arrays.copyOf(bytes.array(),bytes.position());mapped++;if(point>65535)supplementary++;
                        for(int length=1;length<=bytes.position();length++) {
                            byte[] prefix=Arrays.copyOf(bytes.array(),length);
                            if(!new String(prefix,charset).equals(model(prefix,root))) throw new AssertionError("mapped prefix mismatch: "+name);
                        }
                    }
                    if(!Arrays.equals(new String(units).getBytes(charset),model(units,encoded,encoder.replacement()))) throw new AssertionError("encoding mismatch: "+name+" "+point);
                }
                for(int value=0;value<=65535;value++) {
                    byte[] pair={(byte)(value>>>8),(byte)value};
                    if(!new String(pair,charset).equals(model(pair,root))) throw new AssertionError("byte-pair mismatch");
                }
                Random random=new Random(0x5eedc0de);
                for(int sample=0;sample<32768;sample++) {
                    byte[] data=new byte[3+sample%29];random.nextBytes(data);
                    if(!new String(data,charset).equals(model(data,root))) throw new AssertionError("contextual decoder: "+name+" "+sample);
                    char[] units=new char[2+sample%13];for(int i=0;i<units.length;i++)units[i]=(char)random.nextInt(65536);
                    if(!Arrays.equals(new String(units).getBytes(charset),model(units,encoded,encoder.replacement()))) throw new AssertionError("contextual encoder: "+name+" "+sample);
                }
                try(DataOutputStream out=new DataOutputStream(Files.newOutputStream(directory.resolve(name+".euc")))) {
                    out.writeBytes("EUC1");little(out,nodes.size());little(out,root);little(out,mapped);
                    for(int[] row:nodes)for(int value:row)little(out,value);
                    for(int point=0;point<encoded.length;point++)if(encoded[point]!=null) {
                        little(out,point);little(out,encoded[point].length);int value=0;for(byte b:encoded[point])value=(value<<8)|(b&255);little(out,value);
                    }
                }
                manifest.println(name+"\t"+nodes.size()+"\t"+root+"\t"+mapped+"\t"+supplementary+"\t"+queries);
                System.out.println(name+": "+nodes.size()+" unique prefix nodes; "+mapped+" encodings ("+supplementary+" supplementary); "+queries+" public decoder queries");
            }
        }
    }
}
