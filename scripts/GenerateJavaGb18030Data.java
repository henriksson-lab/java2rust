import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Learns pinned GB18030 mappings and verifies its bounded byte grammar. */
public class GenerateJavaGb18030Data {
    static final int NEED=0x400000, ERROR=0x80000000;
    static final Charset CHARSET=Charset.forName("GB18030");
    static final CharsetDecoder DECODER=CHARSET.newDecoder();
    static final ByteBuffer INPUT=ByteBuffer.allocate(8);
    static final CharBuffer ONE=CharBuffer.allocate(1), TWO=CharBuffer.allocate(2);
    static long queries;
    static int action(byte[] bytes,int length,boolean end) {
        queries++; DECODER.reset();INPUT.clear();INPUT.put(bytes,0,length).flip();ONE.clear();
        CoderResult result=DECODER.decode(INPUT,ONE,end);
        if(ONE.position()==1)return (INPUT.position()<<24)|ONE.get(0);
        if(result.isOverflow()) {
            DECODER.reset();INPUT.rewind();TWO.clear();result=DECODER.decode(INPUT,TWO,end);
            if(TWO.position()!=2 || !Character.isSurrogatePair(TWO.get(0),TWO.get(1)))throw new AssertionError("non-scalar token");
            return (INPUT.position()<<24)|Character.toCodePoint(TWO.get(0),TWO.get(1));
        }
        if(INPUT.position()!=0)throw new AssertionError("stateful decoder");
        if(result.isError())return ERROR|(result.isUnmappable()?0x40000000:0)|(result.length()<<24);
        if(!result.isUnderflow() || end)throw new AssertionError("unexpected decoder result");
        return NEED;
    }
    static void range(List<int[]> ranges,int index,int value) {
        if(!ranges.isEmpty()) {
            int[] last=ranges.get(ranges.size()-1);
            if(last[1]==index && (value<0 ? last[2]==value : last[2]>=0 && value==last[2]+index-last[0])) {last[1]++;return;}
        }
        ranges.add(new int[]{index,index+1,value});
    }
    static int lookup(List<int[]> ranges,int key) {
        for(int[] range:ranges)if(key>=range[0] && key<range[1])return range[2]<0?range[2]:range[2]+key-range[0];
        throw new AssertionError("unmapped range key "+key);
    }
    static byte[] quad(int pointer) {
        byte[] bytes=new byte[4];bytes[3]=(byte)(0x30+pointer%10);pointer/=10;
        bytes[2]=(byte)(0x81+pointer%126);pointer/=126;
        bytes[1]=(byte)(0x30+pointer%10);bytes[0]=(byte)(0x81+pointer/10);return bytes;
    }
    static int pointer(byte[] bytes) {return ((((bytes[0]&255)-0x81)*10+(bytes[1]&255)-0x30)*126+(bytes[2]&255)-0x81)*10+(bytes[3]&255)-0x30;}
    static String model(byte[] bytes,int[] singles,int[] pairs,int[] thirds,int[] fourths,int end2,int end3,List<int[]> ranges) {
        StringBuilder units=new StringBuilder();
        for(int pos=0;pos<bytes.length;) {
            int value=pos+1==bytes.length?singles[bytes[pos]&255]:pairs[((bytes[pos]&255)<<8)|(bytes[pos+1]&255)];
            if(value==NEED) {
                if(pos+2==bytes.length)value=end2;
                else {
                    value=thirds[bytes[pos+2]&255];
                    if(value==NEED) {
                        if(pos+3==bytes.length)value=end3;
                        else {
                            value=fourths[((bytes[pos+2]&255)<<8)|(bytes[pos+3]&255)];
                            if(value==NEED) {
                                int point=lookup(ranges,pointer(Arrays.copyOfRange(bytes,pos,pos+4)));
                                value=point<0?point:(4<<24)|point;
                            }
                        }
                    }
                }
            }
            if((value&ERROR)!=0)units.append(DECODER.replacement());else units.appendCodePoint(value&0x1fffff);
            int count=(value>>>24)&63;if(count<1 || pos+count>bytes.length)throw new AssertionError("token consumption");pos+=count;
        }
        return units.toString();
    }
    static void little(DataOutputStream out,int value)throws IOException {out.writeByte(value);out.writeByte(value>>>8);out.writeByte(value>>>16);out.writeByte(value>>>24);}
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);
        int[] singles=new int[256],pairs=new int[65536],thirds=new int[256],fourths=new int[65536];byte[] prefix=new byte[4];
        for(int first=0;first<256;first++) {
            prefix[0]=(byte)first;singles[first]=action(prefix,1,true);
            for(int second=0;second<256;second++) {
                prefix[1]=(byte)second;int value=action(prefix,2,false);pairs[(first<<8)|second]=value;
                if((value==NEED)!=(first>=0x81 && first<=0xfe && second>=0x30 && second<=0x39))throw new AssertionError("four-byte lead grammar");
            }
        }
        int end2=0,end3=0;List<int[]> decoded=new ArrayList<>();int mapped=0,errors=0;
        for(int first=0x81;first<=0xfe;first++)for(int second=0x30;second<=0x39;second++) {
            prefix[0]=(byte)first;prefix[1]=(byte)second;
            int terminal=action(prefix,2,true);if(end2==0)end2=terminal;else if(terminal!=end2)throw new AssertionError("contextual terminal pair");
            for(int third=0;third<256;third++) {
                prefix[2]=(byte)third;int value=action(prefix,3,false);
                if(first==0x81 && second==0x30)thirds[third]=value;else if(value!=thirds[third])throw new AssertionError("contextual third byte");
                if(value!=NEED)continue;
                terminal=action(prefix,3,true);if(end3==0)end3=terminal;else if(terminal!=end3)throw new AssertionError("contextual terminal triple");
                for(int fourth=0;fourth<256;fourth++) {
                    prefix[3]=(byte)fourth;value=action(prefix,4,false);
                    int suffix=(third<<8)|fourth;
                    if(third>=0x81 && third<=0xfe && fourth>=0x30 && fourth<=0x39) {
                        if(((value>>>24)&63)!=4)throw new AssertionError("non-four-byte token");
                        int point=(value&ERROR)!=0?value:value&0x1fffff;range(decoded,pointer(prefix),point);
                        if(point<0)errors++;else mapped++;
                        fourths[suffix]=NEED;
                    } else {
                        if(value==NEED)throw new AssertionError("unbounded decoder");
                        if(first==0x81 && second==0x30)fourths[suffix]=value;
                        else if(value!=fourths[suffix])throw new AssertionError("contextual fourth byte");
                    }
                }
            }
        }
        List<int[]> shorts=new ArrayList<>(),encodedRanges=new ArrayList<>();CharsetEncoder encoder=CHARSET.newEncoder();
        ByteBuffer bytes=ByteBuffer.allocate(8);CharBuffer chars=CharBuffer.allocate(2);int encoded=0;
        for(int point=0;point<=0x10ffff;point++) {
            char[] units=point<=65535?new char[]{(char)point}:Character.toChars(point);
            encoder.reset();chars.clear();chars.put(units).flip();bytes.clear();CoderResult result=encoder.encode(chars,bytes,true);
            if(result.isUnderflow())result=encoder.flush(bytes);
            byte[] actual;
            if(result.isError()) {
                if(chars.position()!=0 || bytes.position()!=0 || result.length()!=units.length)throw new AssertionError("stateful encoder error");
                actual=encoder.replacement();
            } else {
                int length=bytes.position();if(!result.isUnderflow() || chars.hasRemaining() || (length!=1 && length!=2 && length!=4))throw new AssertionError("encoder token");
                actual=Arrays.copyOf(bytes.array(),length);encoded++;
                if(length==4) {
                    int index=pointer(actual);if(!Arrays.equals(actual,quad(index)))throw new AssertionError("quad grammar");range(encodedRanges,point,index);
                } else {
                    int value=0;for(byte b:actual)value=(value<<8)|(b&255);shorts.add(new int[]{point,length,value});
                }
                for(int length2=1;length2<=length;length2++) {
                    byte[] partial=Arrays.copyOf(actual,length2);
                    if(!new String(partial,CHARSET).equals(model(partial,singles,pairs,thirds,fourths,end2,end3,decoded)))throw new AssertionError("encoded prefix decode");
                }
            }
            if(!Arrays.equals(new String(units).getBytes(CHARSET),actual))throw new AssertionError("String encoder mismatch");
        }
        Random random=new Random(0x5eedc0de);
        for(int sample=0;sample<65536;sample++) {
            byte[] data=new byte[1+sample%31];random.nextBytes(data);
            if(!new String(data,CHARSET).equals(model(data,singles,pairs,thirds,fourths,end2,end3,decoded)))throw new AssertionError("contextual decoder "+sample);
        }
        try(DataOutputStream out=new DataOutputStream(Files.newOutputStream(directory.resolve("GB18030.gbr")))) {
            out.writeBytes("GBR1");little(out,shorts.size());little(out,decoded.size());little(out,encodedRanges.size());little(out,end2);little(out,end3);
            for(int[] table:new int[][]{singles,pairs,thirds,fourths})for(int value:table)little(out,value);
            for(List<int[]> table:List.of(shorts,decoded,encodedRanges))for(int[] row:table)for(int value:row)little(out,value);
        }
        Files.writeString(directory.resolve("gb18030.tsv"),"#java.version=19.0.2; GBR1 independent encoding/decoding ranges\nGB18030\t"+shorts.size()+"\t"+decoded.size()+"\t"+encodedRanges.size()+"\t"+mapped+"\t"+errors+"\t"+queries+"\t"+encoded+"\n");
        System.out.println("GB18030: "+queries+" decoder grammar queries; "+shorts.size()+" short encodings, "+decoded.size()+" decoder ranges, "+encodedRanges.size()+" independent encoder ranges; quad mapped="+mapped+", errors="+errors);
    }
}
