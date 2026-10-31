import java.nio.charset.Charset;
import java.util.*;

/** Independent String APIs for designation, single-shift and recovery contexts. */
public class Iso2022CnKrStateOracle {
    static long mix(long hash,int value) {return (hash^value)*0x100000001b3L;}
    static long decode(long hash,byte[] input,Charset cs) {String text=new String(input,cs);hash=mix(hash,text.length());for(int i=0;i<text.length();i++)hash=mix(hash,text.charAt(i));return hash;}
    static long encode(long hash,char[] input,Charset cs) {byte[] bytes=new String(input).getBytes(cs);hash=mix(hash,bytes.length);for(byte b:bytes)hash=mix(hash,b&255);return hash;}
    static byte[] concat(byte[]... parts) {int length=0;for(byte[] p:parts)length+=p.length;byte[] result=new byte[length];int i=0;for(byte[] p:parts){System.arraycopy(p,0,result,i,p.length);i+=p.length;}return result;}
    public static void main(String[] args) {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        for(String name:new String[]{"ISO-2022-KR","ISO-2022-CN","x-ISO-2022-CN-CNS","x-ISO-2022-CN-GB"}) {
            Charset cs=Charset.forName(name);boolean korean=name.equals("ISO-2022-KR");int[] reps={-1,-1,-1,-1};int kinds=0;
            if(cs.canEncode())for(int unit=0;unit<=65535;unit++) {
                byte[] b=String.valueOf((char)unit).getBytes(cs);int kind=-1;
                if(b.length==1 && unit<128)kind=0;
                else if(b.length==7 && b[0]==27 && b[1]==36 && b[2]==41 && b[4]==14)kind=1;
                else if(b.length==8 && b[4]==27 && (b[5]==78 || b[5]==79))kind=b[5]==78?2:3;
                if(kind>=0){kinds|=1<<kind;if(reps[kind]<0)reps[kind]=unit;}
            }
            System.err.println(name+"\t"+korean+"\t"+kinds+"\t"+reps[1]+","+reps[2]+","+reps[3]);
            long encoded=0xcbf29ce484222325L,decoded=encoded;int encodes=0,decodes=0;
            for(int first=0;first<256;first++){decoded=decode(decoded,new byte[]{(byte)first},cs);decodes++;}
            for(int pair=0;pair<=65535;pair++){decoded=decode(decoded,new byte[]{(byte)(pair>>>8),(byte)pair},cs);decodes++;}
            byte[] tail={0x52,0x3b,0x44,0x21,15,65,14,0x52,0x3b,0x44,0x21,15};
            for(int state=0;state<(korean?2:4);state++) {
                byte[] prime={27,36,41,(byte)(korean?67:state<2?65:71),(byte)((state&1)==0?15:14)};
                for(int pair=0;pair<=65535;pair++) {
                    byte[] data={(byte)(pair>>>8),(byte)pair};
                    for(byte[] marker:new byte[][]{{},{27},{27,78},{27,79},{27,36}}){decoded=decode(decoded,concat(prime,marker,data,tail),cs);decodes++;}
                }
                for(byte[] suffix:new byte[][]{{27},{27,36},{27,36,41},{27,78},{27,79}}){decoded=decode(decoded,concat(prime,suffix),cs);decodes++;}
                for(int last=0;last<256;last++)for(int ss:new int[]{78,79}){decoded=decode(decoded,concat(prime,new byte[]{27,(byte)ss,(byte)last}),cs);decodes++;}
            }
            if(cs.canEncode()) {
                int allowed=kinds>>>1;
                for(int flags=0;flags<8;flags++)if((flags&~allowed)==0)for(int shift=0;shift<2;shift++)if(shift==0 || (flags&1)!=0) {
                    List<Character> prime=new ArrayList<>();for(int kind=1;kind<4;kind++)if((flags&(1<<(kind-1)))!=0)prime.add((char)reps[kind]);if(shift==0)prime.add('A');
                    List<Character> tailUnits=new ArrayList<>();for(int pass=0;pass<2;pass++){for(int kind=1;kind<4;kind++)if(reps[kind]>=0)tailUnits.add((char)reps[kind]);tailUnits.add('A');if(pass==0)tailUnits.add('\n');}
                    for(int unit=0;unit<=65535;unit++) {char[] input=context(prime,new char[]{(char)unit},tailUnits);encoded=encode(encoded,input,cs);encodes++;}
                    for(int point:new int[]{0x10000,0x1f600,0x2000b,0x10ffff}){encoded=encode(encoded,context(prime,Character.toChars(point),tailUnits),cs);encodes++;}
                    for(char[] body:new char[][]{{0xd800,0xd800,0xdc00},{0xd800,0xdc00,0xd800},{0xdc00,0xd800,0xdc00},{0xd800,10,0xdc00}}){encoded=encode(encoded,context(prime,body,tailUnits),cs);encodes++;}
                }
            }
            System.out.printf("%s\t%d\t%016x\t%d\t%016x%n",name,encodes,encoded,decodes,decoded);
        }
    }
    static char[] context(List<Character> prime,char[] body,List<Character> tail) {
        char[] result=new char[prime.size()+body.length+tail.size()];int i=0;for(char c:prime)result[i++]=c;for(char c:body)result[i++]=c;for(char c:tail)result[i++]=c;return result;
    }
}
