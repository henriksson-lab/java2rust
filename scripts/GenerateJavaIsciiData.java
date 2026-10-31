import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Learns and checks a finite snapshot transducer through public JDK APIs. */
public class GenerateJavaIsciiData {
    static final Charset CHARSET=Charset.forName("x-ISCII91");
    static CharsetDecoder DECODER;
    static long observations;
    static final List<byte[]> suffixes=new ArrayList<>(),representatives=new ArrayList<>();
    static final List<Step[]> rows=new ArrayList<>();static final List<String> terminals=new ArrayList<>();
    static final List<String> pool=new ArrayList<>();static final Map<String,Integer> outputs=new LinkedHashMap<>();
    record Step(int next,String output,int report) {}
    record Sample(String output,int report) {}
    static byte[] append(byte[] prefix,int next) {byte[] bytes=Arrays.copyOf(prefix,prefix.length+1);bytes[prefix.length]=(byte)next;return bytes;}
    static void prime(byte[] prefix) {
        // The pinned ISCII decoder retains context across reset(). Snapshot
        // observations must start from a new instance, as String does.
        DECODER=CHARSET.newDecoder().onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE);
        ByteBuffer input=ByteBuffer.wrap(prefix);CharBuffer out=CharBuffer.allocate(prefix.length*2+16);
        CoderResult result=DECODER.decode(input,out,false);
        if(!result.isUnderflow() || input.hasRemaining())throw new AssertionError("decoder retains input across byte transitions");
    }
    static String tail(byte[] prefix,byte[] suffix) {
        observations++;prime(prefix);ByteBuffer input=ByteBuffer.wrap(suffix);CharBuffer out=CharBuffer.allocate(suffix.length*2+16);
        CoderResult result=DECODER.decode(input,out,true);if(result.isUnderflow())result=DECODER.flush(out);
        if(!result.isUnderflow() || input.hasRemaining())throw new AssertionError("terminal decoder contract");
        return new String(out.array(),0,out.position());
    }
    static Sample step(byte[] prefix,int next) {
        observations++;prime(prefix);DECODER.onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT);
        ByteBuffer input=ByteBuffer.wrap(new byte[]{(byte)next});CharBuffer out=CharBuffer.allocate(16);
        CoderResult result=DECODER.decode(input,out,false);
        int report=input.position()<<8;String raw=new String(out.array(),0,out.position());
        if(result.isError()) {
            if(result.length()!=1)throw new AssertionError("multi-byte error exceeds one-byte transducer");
            report|=result.isMalformed()?1:2;
        }else if(!result.isUnderflow() || input.hasRemaining())throw new AssertionError("input-dependent decoder width");
        prime(prefix);input.rewind();out.clear();result=DECODER.decode(input,out,false);
        if(!result.isUnderflow() || input.hasRemaining())throw new AssertionError("replacement transition");
        String replaced=new String(out.array(),0,out.position());
        if(!replaced.equals(raw+((report&3)==0?"":DECODER.replacement())))throw new AssertionError("policy-dependent output prefix="+Arrays.toString(prefix)+" byte="+next+" report="+report+" raw="+raw.chars().mapToObj(Integer::toHexString).toList()+" replaced="+replaced.chars().mapToObj(Integer::toHexString).toList());
        return new Sample(replaced,report);
    }
    static String signature(byte[] prefix) {
        StringBuilder key=new StringBuilder();
        for(byte[] suffix:suffixes) {String text=tail(prefix,suffix);key.append((char)text.length()).append(text);}
        // Retain REPORT error distinctions even where replacement output agrees.
        for(int next=0;next<256;next++) {Sample value=step(prefix,next);key.append((char)value.report).append((char)value.output.length()).append(value.output);}
        return key.toString();
    }
    static void learn() {
        representatives.clear();rows.clear();terminals.clear();Map<String,Integer> states=new HashMap<>();
        byte[] initial={};states.put(signature(initial),0);representatives.add(initial);
        for(int state=0;state<representatives.size();state++) {
            if(representatives.size()>512)throw new AssertionError("finite context exceeds planned layout");
            byte[] prefix=representatives.get(state);Step[] row=new Step[256];terminals.add(tail(prefix,new byte[0]));
            for(int next=0;next<256;next++) {
                Sample sample=step(prefix,next);byte[] extended=append(prefix,next);String key=signature(extended);
                Integer target=states.get(key);if(target==null){target=representatives.size();states.put(key,target);representatives.add(extended);}
                row[next]=new Step(target,sample.output,sample.report);
            }
            rows.add(row);
        }
    }
    static String model(byte[] input) {StringBuilder out=new StringBuilder();int state=0;for(byte value:input){Step step=rows.get(state)[value&255];out.append(step.output);state=step.next;}return out.append(terminals.get(state)).toString();}
    static byte[] mismatch() {
        byte[] input=new byte[3];
        for(int value=0;value<0x1000000;value++) {
            input[0]=(byte)(value>>>16);input[1]=(byte)(value>>>8);input[2]=(byte)value;
            if(!new String(input,CHARSET).equals(model(input)))return input.clone();
        }
        for(byte[] prefix:representatives)for(int pair=0;pair<=65535;pair++) {
            byte[] bytes=append(append(prefix,pair>>>8),pair&255);
            if(!new String(bytes,CHARSET).equals(model(bytes)))return bytes;
        }
        Random random=new Random(0x5eedc0de);
        for(int sample=0;sample<65536;sample++){byte[] bytes=new byte[1+sample%63];random.nextBytes(bytes);if(!new String(bytes,CHARSET).equals(model(bytes)))return bytes;}
        return null;
    }
    static void refine(byte[] counterexample) {
        int state=0;
        for(int position=0;position<=counterexample.length;position++) {
            byte[] actual=Arrays.copyOf(counterexample,position),suffix=Arrays.copyOfRange(counterexample,position,counterexample.length);
            if(!tail(actual,suffix).equals(tail(representatives.get(state),suffix))) {
                for(byte[] old:suffixes)if(Arrays.equals(old,suffix))throw new AssertionError("counterexample outside context model");
                suffixes.add(suffix);System.out.println("refining continuation length="+suffix.length+" after prefix="+Arrays.toString(actual));return;
            }
            if(position<counterexample.length)state=rows.get(state)[counterexample[position]&255].next;
        }
        throw new AssertionError("whole-String versus chunked decoder differs: "+Arrays.toString(counterexample));
    }
    static int output(String text) {Integer id=outputs.get(text);if(id==null){id=pool.size();pool.add(text);outputs.put(text,id);}return id;}
    static byte[] encode(char[] units,int[] mappings,byte[] replacement) {
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        for(int i=0;i<units.length;i++) {
            char unit=units[i];int value=mappings[unit];
            if(Character.isSurrogate(unit)){if(Character.isHighSurrogate(unit)&&i+1<units.length&&Character.isLowSurrogate(units[i+1]))i++;value=0;}
            if(value==0)out.writeBytes(replacement);else{if(value>>>16==2)out.write(value>>>8);out.write(value);}
        }
        return out.toByteArray();
    }
    static void little(DataOutputStream out,int value)throws IOException{out.writeByte(value);out.writeByte(value>>>8);out.writeByte(value>>>16);out.writeByte(value>>>24);}
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path directory=Path.of(args[0]);Files.createDirectories(directory);suffixes.add(new byte[0]);for(int value=0;value<256;value++)suffixes.add(new byte[]{(byte)value});
        int refinements=0;
        while(true){learn();byte[] failure=mismatch();if(failure==null)break;if(refinements++>=16)throw new AssertionError("state refinement did not converge");refine(failure);}
        int[] mappings=new int[65536];CharsetEncoder encoder=CHARSET.newEncoder();ByteBuffer bytes=ByteBuffer.allocate(8);CharBuffer chars=CharBuffer.allocate(2);int mapped=0;
        for(int point=0;point<=0x10ffff;point++) {
            char[] input=point<=65535?new char[]{(char)point}:Character.toChars(point);encoder.reset();chars.clear();chars.put(input).flip();bytes.clear();
            CoderResult result=encoder.encode(chars,bytes,true);if(result.isUnderflow())result=encoder.flush(bytes);
            if(result.isError()){if(chars.position()!=0||bytes.position()!=0||result.length()!=input.length)throw new AssertionError("encoder error effects");}
            else{
                if(point>65535||Character.isSurrogate((char)point)||!result.isUnderflow()||chars.hasRemaining()||bytes.position()<1||bytes.position()>2)throw new AssertionError("encoder scope");
                int value=bytes.position()<<16;for(int i=0;i<bytes.position();i++)value|=(bytes.get(i)&255)<<(8*(bytes.position()-i-1));mappings[point]=value;mapped++;
            }
            if(!Arrays.equals(new String(input).getBytes(CHARSET),encode(input,mappings,encoder.replacement())))throw new AssertionError("encoder snapshot "+point);
        }
        for(int point=0;point<=65535;point++) {
            char[] input={'\u094d',(char)point,'\u0958','\u0965','A'};
            if(!Arrays.equals(new String(input).getBytes(CHARSET),encode(input,mappings,encoder.replacement())))throw new AssertionError("encoder context");
        }
        int[] terminalIds=new int[rows.size()];int[][] outputIds=new int[rows.size()][256];
        for(int state=0;state<rows.size();state++){terminalIds[state]=output(terminals.get(state));for(int next=0;next<256;next++)outputIds[state][next]=output(rows.get(state)[next].output);}
        try(DataOutputStream out=new DataOutputStream(Files.newOutputStream(directory.resolve("ISCII91.isc")))) {
            out.writeBytes("ISC1");for(int value:new int[]{rows.size(),pool.size(),mapped})little(out,value);
            for(int state=0;state<rows.size();state++){little(out,terminalIds[state]);for(int next=0;next<256;next++){Step step=rows.get(state)[next];little(out,step.next);little(out,outputIds[state][next]);little(out,step.report);}}
            for(String text:pool){little(out,text.length());for(int i=0;i<text.length();i++)little(out,text.charAt(i));}
            for(int point=0;point<65536;point++)if(mappings[point]!=0){little(out,point);little(out,mappings[point]);}
        }
        String meta="#java.version=19.0.2; ISC1 learned context/terminal transducer\nx-ISCII91\t"+rows.size()+"\t"+pool.size()+"\t"+mapped+"\t"+observations+"\t"+refinements+"\t"+suffixes.size()+"\n";
        Files.writeString(directory.resolve("iscii.tsv"),meta);
        System.out.println("ISCII: "+rows.size()+" states, "+pool.size()+" output vectors, "+mapped+" encoder mappings, "+observations+" observations, "+refinements+" refinements; all byte triples/state continuations/random contexts pass");
    }
}
