import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.*;

/** Learns stateless one/two-byte token actions through public JDK codecs. */
public class GenerateJavaDoubleByteData {
    static final int ERROR = 0x80000000;
    static final int UNMAPPABLE = 0x40000000;
    static final Set<String> DECODERS = Set.of("sun.nio.cs.DoubleByte$Decoder",
        "sun.nio.cs.DoubleByte$Decoder_DBCSONLY", "sun.nio.cs.DoubleByte$Decoder_EUC_SIM");
    static final Set<String> HKSCS = Set.of("Big5-HKSCS", "x-Big5-HKSCS-2001", "x-MS950-HKSCS", "x-MS950-HKSCS-XP");
    static final Set<String> JIS = Set.of("x-SJIS_0213", "x-MS932_0213");
    static final List<String> sequences = new ArrayList<>();
    static final TreeMap<Long,Integer> combinations = new TreeMap<>();
    static boolean sequenceMode;
    static final ByteBuffer input = ByteBuffer.allocate(8);
    static final CharBuffer output = CharBuffer.allocate(1);
    static int action(CharsetDecoder decoder, int first, int second) {
        input.clear(); input.put((byte)first);
        if (second >= 0) input.put((byte)second);
        input.flip(); output.clear(); decoder.reset();
        CoderResult result = decoder.decode(input, output, true);
        if (output.position() == 1) {
            int consumed = input.position();
            if (consumed < 1 || consumed > 2) throw new AssertionError("non-token consumption");
            return (consumed << 24) | output.get(0);
        }
        if (result.isOverflow() && output.position() == 0) {
            input.rewind(); decoder.reset();
            CharBuffer pair = CharBuffer.allocate(2);
            result = decoder.decode(input, pair, true);
            if (pair.position() != 2 || input.position() != 2) throw new AssertionError("non-two-unit token");
            if (Character.isSurrogatePair(pair.get(0), pair.get(1))) return (2 << 24) | Character.toCodePoint(pair.get(0), pair.get(1));
            if (!sequenceMode || Character.isSurrogate(pair.get(0)) || Character.isSurrogate(pair.get(1))) throw new AssertionError("non-scalar token");
            String sequence = new String(new char[]{pair.get(0),pair.get(1)});
            int index = sequences.indexOf(sequence);
            if (index < 0) { index=sequences.size(); sequences.add(sequence); }
            return (2 << 24) | 0x800000 | index;
        }
        if (!result.isError() || input.position() != 0) throw new AssertionError("stateful/non-token decoder");
        return ERROR | (result.isUnmappable() ? UNMAPPABLE : 0) | (result.length() << 24);
    }
    static void little(DataOutputStream out, int value) throws IOException {
        out.writeByte(value); out.writeByte(value >>> 8); out.writeByte(value >>> 16); out.writeByte(value >>> 24);
    }
    static String model(byte[] bytes, int[][] rows, int[] singles, String replacement) {
        StringBuilder units = new StringBuilder();
        for (int i=0; i<bytes.length;) {
            int first = bytes[i]&255;
            int action = i+1 == bytes.length ? singles[first] : rows[first][bytes[i+1]&255];
            if ((action & ERROR) != 0) units.append(replacement);
            else if ((action & 0x800000) != 0) units.append(sequences.get(action & 0x1fffff));
            else units.appendCodePoint(action & 0x1fffff);
            i += (action >>> 24) & 63;
        }
        return units.toString();
    }
    static byte[] model(char[] units, int[] encoded, byte[] replacement) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (int i=0;i<units.length;i++) {
            char unit = units[i];
            if (i+1 < units.length) {
                Integer combined = combinations.get(((long)unit<<16) | units[i+1]);
                if (combined != null) {
                    if (combined >>> 16 == 2) out.write(combined >>> 8);
                    out.write(combined); i++; continue;
                }
            }
            int point = unit;
            if (Character.isSurrogate(unit)) {
                if (Character.isHighSurrogate(unit) && i+1<units.length && Character.isLowSurrogate(units[i+1])) point=Character.toCodePoint(unit,units[++i]);
                else { out.writeBytes(replacement); continue; }
            }
            {
                int value = point < encoded.length ? encoded[point] : 0, length = value >>> 16;
                if (length == 0) out.writeBytes(replacement);
                else {
                    if (length == 2) out.write(value >>> 8);
                    out.write(value);
                }
            }
        }
        return out.toByteArray();
    }
    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        Path root = Path.of(args[0]); Files.createDirectories(root);
        boolean jis = args.length == 2 && args[1].equals("jis");
        boolean supplementary = jis || (args.length == 2 && args[1].equals("hkscs"));
        sequenceMode = jis;
        int profiles = 0;
        try (PrintWriter manifest = new PrintWriter(Files.newBufferedWriter(root.resolve("double-byte.tsv")))) {
            manifest.println("#java.version=19.0.2; JDB"+(jis ? "3" : supplementary ? "2" : "1")+" little-endian token tables");
            for (Charset charset : Charset.availableCharsets().values()) {
                CharsetDecoder decoder = charset.newDecoder();
                if (jis ? !JIS.contains(charset.name()) : supplementary ? !HKSCS.contains(charset.name()) : !DECODERS.contains(decoder.getClass().getName())) continue;
                sequences.clear(); combinations.clear();
                CharsetEncoder encoder = charset.newEncoder();
                if (encoder.maxBytesPerChar() != 2) throw new AssertionError("non-two-byte encoder");
                int[] singles = new int[256]; int[][] rows = new int[256][256];
                for (int first=0;first<256;first++) {
                    singles[first] = action(decoder,first,-1);
                    for (int second=0;second<256;second++) rows[first][second] = action(decoder,first,second);
                }
                int[] encoded = new int[supplementary ? 0x110000 : 65536];
                CharBuffer chars = CharBuffer.allocate(2); ByteBuffer bytes = ByteBuffer.allocate(8);
                int mapped = 0;
                for (int unit=0;unit<=65535;unit++) {
                    chars.clear(); chars.put((char)unit).flip(); bytes.clear(); encoder.reset();
                    CoderResult result = encoder.encode(chars,bytes,true);
                    if (result.isUnderflow()) result = encoder.flush(bytes);
                    if (result.isError()) {
                        if (chars.position()!=0 || bytes.position()!=0 || result.length()!=1) throw new AssertionError("non-token encoder");
                    } else {
                        if (chars.hasRemaining() || bytes.position()<1 || bytes.position()>2 || Character.isSurrogate((char)unit)) throw new AssertionError("non-BMP token");
                        int value = bytes.position()<<16;
                        for(int i=0;i<bytes.position();i++) value |= (bytes.get(i)&255) << (8*(bytes.position()-i-1));
                        encoded[unit]=value; mapped++;
                    }
                    byte[] expected = new String(new char[]{(char)unit}).getBytes(charset);
                    if (!Arrays.equals(expected,model(new char[]{(char)unit},encoded,encoder.replacement()))) throw new AssertionError("single-unit mismatch");
                }
                // Do not infer supplementary support from a provider class name.
                for(int point=0x10000;point<=0x10ffff;point++) {
                    chars.clear(); chars.put(Character.toChars(point)).flip(); bytes.clear(); encoder.reset();
                    CoderResult result = encoder.encode(chars,bytes,true);
                    if (supplementary && !result.isError()) {
                        if (!result.isUnderflow()) throw new AssertionError("incomplete supplementary encoding");
                        result = encoder.flush(bytes);
                        if (!result.isUnderflow() || chars.hasRemaining() || bytes.position()<1 || bytes.position()>2) throw new AssertionError("non-two-byte supplementary token");
                        int value=bytes.position()<<16;
                        for (int j=0;j<bytes.position();j++) value |= (bytes.get(j)&255) << (8*(bytes.position()-j-1));
                        encoded[point]=value; mapped++;
                    } else if (!result.isUnmappable() || result.length()!=2 || chars.position()!=0 || bytes.position()!=0) throw new AssertionError("unexpected supplementary result: "+charset.name());
                    if (supplementary && !Arrays.equals(new String(Character.toChars(point)).getBytes(charset),model(Character.toChars(point),encoded,encoder.replacement()))) throw new AssertionError("supplementary snapshot mismatch");
                }
                if (jis) {
                    // Observe consumed-without-output bases through the public
                    // streaming API, then query every possible UTF16 successor.
                    List<Integer> pending = new ArrayList<>();
                    for(int unit=0;unit<=65535;unit++) {
                        chars.clear(); chars.put((char)unit).flip(); bytes.clear(); encoder.reset();
                        CoderResult result = encoder.encode(chars,bytes,false);
                        if (result.isUnderflow() && chars.position()==1 && bytes.position()==0) pending.add(unit);
                    }
                    for(int base:pending) for(int next=0;next<=65535;next++) {
                        char[] pair={(char)base,(char)next};
                        byte[] observed=new String(pair).getBytes(charset);
                        if (Arrays.equals(observed,model(pair,encoded,encoder.replacement()))) continue;
                        if (Character.isSurrogate((char)next) || observed.length<1 || observed.length>2) throw new AssertionError("contextual error/replacement sequence: "+charset.name()+" "+base+" "+next);
                        chars.clear(); chars.put(pair).flip(); bytes.clear(); encoder.reset();
                        CoderResult result=encoder.encode(chars,bytes,true);
                        if (result.isUnderflow()) result=encoder.flush(bytes);
                        if (!result.isUnderflow() || chars.hasRemaining() || bytes.position()!=observed.length) throw new AssertionError("non-token combination");
                        int value=observed.length<<16;
                        for(int i=0;i<observed.length;i++) value |= (observed[i]&255) << (8*(observed.length-i-1));
                        combinations.put(((long)base<<16)|next,value);
                        if (!Arrays.equals(observed,model(pair,encoded,encoder.replacement()))) throw new AssertionError("combination mismatch");
                    }
                    System.out.println(charset.name()+": "+pending.size()+" pending bases, "+combinations.size()+" combined encodings, "+sequences.size()+" two-BMP-unit decoder outputs");
                }
                // Independent whole-string API checks exercise errors, reentry,
                // adjacent mappings and longer contexts beyond learned tokens.
                for(int pair=0;pair<=65535;pair++) {
                    byte[] value={(byte)(pair>>>8),(byte)pair};
                    if (!new String(value,charset).equals(model(value,rows,singles,decoder.replacement()))) throw new AssertionError("pair mismatch: "+charset.name()+" "+pair);
                }
                Random random = new Random(0x5eedc0de);
                for(int sample=0;sample<32768;sample++) {
                    byte[] value = new byte[3+sample%29]; random.nextBytes(value);
                    if (!new String(value,charset).equals(model(value,rows,singles,decoder.replacement()))) throw new AssertionError("contextual decoder: "+charset.name()+" "+sample);
                    char[] units = new char[2+sample%13];
                    for(int i=0;i<units.length;i++) units[i]=(char)random.nextInt(65536);
                    if (!Arrays.equals(new String(units).getBytes(charset),model(units,encoded,encoder.replacement()))) throw new AssertionError("contextual encoder: "+charset.name()+" "+sample);
                }
                List<int[]> unique = new ArrayList<>(); int[] indices = new int[256];
                for(int i=0;i<256;i++) {
                    if ((singles[i] & ERROR) == 0) {
                        for (int value : rows[i]) if (value != singles[i]) throw new AssertionError("contextual single-byte prefix");
                        // Prefix entries can directly hold a successful unit;
                        // their tag is separate from token error flags.
                        indices[i] = 0x80000000 | singles[i];
                        continue;
                    }
                    int index=0; while(index<unique.size() && !Arrays.equals(unique.get(index),rows[i])) index++;
                    if(index==unique.size()) unique.add(rows[i]); indices[i]=index;
                }
                String file=charset.name()+".jdb";
                try(DataOutputStream out=new DataOutputStream(Files.newOutputStream(root.resolve(file)))) {
                    out.writeBytes(jis ? "JDB3" : supplementary ? "JDB2" : "JDB1"); little(out,unique.size()); little(out,mapped);
                    for(int value:singles) little(out,value);
                    for(int value:indices) little(out,value);
                    for(int[] row:unique) for(int value:row) little(out,value);
                    for(int unit=0;unit<encoded.length;unit++) if(encoded[unit]!=0) { little(out,unit); little(out,encoded[unit]); }
                    if (jis) {
                        little(out,sequences.size());
                        for(String sequence:sequences) { little(out,sequence.charAt(0)); little(out,sequence.charAt(1)); }
                        little(out,combinations.size());
                        for(var entry:combinations.entrySet()) { little(out,entry.getKey().intValue()); little(out,entry.getValue()); }
                    }
                }
                manifest.println(charset.name()+"\t"+file+"\t"+unique.size()+"\t"+mapped);
                long supplemental = supplementary ? Arrays.stream(encoded,65536,encoded.length).filter(value->value!=0).count() : 0;
                System.out.println(charset.name()+": "+unique.size()+" decoder rows, "+mapped+" encodings ("+supplemental+" supplementary); complete supplementary REPORT/snapshot audit");
                profiles++;
            }
        }
        if(profiles != (jis ? 2 : supplementary ? 4 : 27)) throw new AssertionError("unexpected profile census: "+profiles);
    }
}
