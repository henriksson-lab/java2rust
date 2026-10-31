// Functional case/word data for the same JDK as GenerateJavaCaseFold.java.
// No JDK implementation source is copied. See runtime/java-text-case/README.md.
import java.io.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.security.*;
import java.text.*;
import java.util.*;

public class GenerateJavaCaseData {
    static final class Output implements AutoCloseable {
        final DataOutputStream out;
        Output(Path path) throws IOException { out = new DataOutputStream(Files.newOutputStream(path)); }
        void integer(int value) throws IOException { out.writeInt(Integer.reverseBytes(value)); }
        void units(String value) throws IOException {
            integer(value.length());
            for (int i=0;i<value.length();i++) out.writeShort(Short.reverseBytes((short)value.charAt(i)));
        }
        void text(String value) throws IOException {
            byte[] bytes=value.getBytes(java.nio.charset.StandardCharsets.UTF_8);
            integer(bytes.length); out.write(bytes);
        }
        void array(Object array) throws IOException {
            int length=Array.getLength(array); integer(length);
            for(int i=0;i<length;i++) {
                Object value=Array.get(array,i);
                integer(value instanceof Boolean ? ((Boolean)value ? 1 : 0) : ((Number)value).intValue());
            }
        }
        public void close() throws IOException { out.close(); }
    }
    static Field field(Class<?> owner,String name) throws Exception {
        Field result=owner.getDeclaredField(name);result.setAccessible(true);return result;
    }
    static Method method(Class<?> owner,String name,Class<?>... args) throws Exception {
        Method result=owner.getDeclaredMethod(name,args);result.setAccessible(true);return result;
    }
    static String hash(byte[] bytes) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
    }
    static void compact(Output out,Object value) throws Exception {
        out.array(field(value.getClass(),"indices").get(value));
        out.array(field(value.getClass(),"values").get(value));
    }
    static void supplementary(Output out,Object value) throws Exception {
        out.array(field(value.getClass(),"dataTable").get(value));
    }
    static byte[] wordProfile(BreakIterator iterator) throws Exception {
        Path temporary=Files.createTempFile("java2rust-word-profile-", ".bin");
        try(Output out=new Output(temporary)) {
            Class<?> base=Class.forName("sun.text.RuleBasedBreakIterator");
            out.integer((Integer)field(base,"numCategories").get(iterator));
            compact(out,field(base,"charCategoryTable").get(iterator));
            supplementary(out,field(base,"supplementaryCharCategoryTable").get(iterator));
            for(String name:new String[]{"stateTable","backwardsStateTable","endStates","lookaheadStates"})
                out.array(field(base,name).get(iterator));
            boolean dictionary=iterator.getClass().getName().equals("sun.text.DictionaryBasedBreakIterator");
            out.integer(dictionary ? 1 : 0);
            if(dictionary) {
                Class<?> owner=iterator.getClass();
                out.array(field(owner,"categoryFlags").get(iterator));
                Object dict=field(owner,"dictionary").get(iterator);
                Class<?> type=dict.getClass();
                compact(out,field(type,"columnMap").get(dict));
                supplementary(out,field(type,"supplementaryCharColumnMap").get(dict));
                out.integer((Integer)field(type,"numCols").get(dict));
                out.integer((Integer)field(type,"numColGroups").get(dict));
                for(String name:new String[]{"table","rowIndex","rowIndexFlags","rowIndexFlagsIndex","rowIndexShifts"})
                    out.array(field(type,name).get(dict));
            }
        }
        byte[] bytes=Files.readAllBytes(temporary);Files.delete(temporary);return bytes;
    }
    public static void main(String[] args) throws Exception {
        if(args.length!=1) throw new IllegalArgumentException("output directory required");
        String version=System.getProperty("java.version");
        if(!version.equals("19.0.2")) throw new IllegalStateException("expected pinned JDK19.0.2, found "+version);
        Path root=Path.of(args[0]);Files.createDirectories(root);
        List<Integer> points=new ArrayList<>();List<String> lower=new ArrayList<>(),upper=new ArrayList<>();
        int[] allocations=new int[Character.MAX_CODE_POINT+1];
        for(int point=0;point<=Character.MAX_CODE_POINT;point++) {
            String value=new String(Character.toChars(point));
            String lo=value.toLowerCase(Locale.ROOT),up=value.toUpperCase(Locale.ROOT);
            allocations[point]=(lo!=value ? 1024 : 0) | (up!=value ? 2048 : 0);
            if(!lo.equals(value)||!up.equals(value)) { points.add(point);lower.add(lo);upper.add(up); }
        }
        Class<?> special=Class.forName("java.lang.ConditionalSpecialCasing");
        Method cased=method(special,"isCased",int.class),soft=method(special,"isSoftDotted",int.class);
        Method combining=method(Class.forName("sun.text.Normalizer"),"getCombiningClass",int.class);
        List<int[]> properties=new ArrayList<>();int start=0,previous=0;
        for(int point=0;point<=Character.MAX_CODE_POINT+1;point++) {
            int value=0;
            if(point<=Character.MAX_CODE_POINT)
                value=(Integer)combining.invoke(null,point)
                    | ((Boolean)cased.invoke(null,point) ? 256 : 0)
                    | ((Boolean)soft.invoke(null,point) ? 512 : 0) | allocations[point];
            if(value!=previous) {
                if(previous!=0) properties.add(new int[]{start,point-1,previous});
                start=point;previous=value;
            }
        }
        Object[] conditional=(Object[])field(special,"entry").get(null);
        Map<String,byte[]> profiles=new TreeMap<>();Map<String,String> locales=new TreeMap<>();
        List<Locale> inventory=new ArrayList<>(Arrays.asList(BreakIterator.getAvailableLocales()));
        inventory.add(Locale.ROOT);
        inventory.sort(Comparator.comparing(Locale::toLanguageTag));
        for(Locale locale:inventory) {
            BreakIterator iterator=BreakIterator.getWordInstance(locale);
            byte[] bytes=wordProfile(iterator);String key=hash(bytes);
            profiles.putIfAbsent(key,bytes);locales.put(locale.toLanguageTag(),key);
        }
        Path binary=root.resolve("jdk19-case.bin");
        try(Output out=new Output(binary)) {
            out.out.write("J2CASE02".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            out.integer(points.size());
            for(int i=0;i<points.size();i++){out.integer(points.get(i));out.units(lower.get(i));out.units(upper.get(i));}
            out.integer(properties.size());for(int[] row:properties)for(int value:row)out.integer(value);
            out.integer(conditional.length);
            for(Object entry:conditional) {
                Class<?> type=entry.getClass();
                out.integer((Integer)field(type,"ch").get(entry));
                String language=(String)field(type,"lang").get(entry);out.text(language==null ? "" : language);
                out.integer((Integer)field(type,"condition").get(entry));
                out.units(new String((char[])field(type,"lower").get(entry)));
                out.units(new String((char[])field(type,"upper").get(entry)));
            }
            out.integer(profiles.size());
            for(var entry:profiles.entrySet()){out.text(entry.getKey());out.integer(entry.getValue().length);out.out.write(entry.getValue());}
            out.integer(locales.size());for(var entry:locales.entrySet()){out.text(entry.getKey());out.text(entry.getValue());}
        }
        StringBuilder metadata=new StringBuilder("{\n  \"jdk\": \""+version+"\",\n");
        metadata.append("  \"generator_sha256\": \"").append(hash(Files.readAllBytes(Path.of("scripts/GenerateJavaCaseData.java")))).append("\",\n");
        metadata.append("  \"binary_sha256\": \"").append(hash(Files.readAllBytes(binary))).append("\",\n");
        metadata.append("  \"code_points_examined_including_surrogates\": 1114112,\n  \"nonidentity_mapping_rows\": ").append(points.size()).append(",\n");
        metadata.append("  \"property_ranges\": ").append(properties.size()).append(",\n  \"conditional_entries\": ").append(conditional.length).append(",\n");
        metadata.append("  \"distinct_word_profiles\": ").append(profiles.size()).append(",\n  \"word_locale_tags\": ").append(locales.size()).append(",\n");
        metadata.append("  \"jdk_class_sha256\": {\n");
        String[] classes={"java/lang/Character.class","java/lang/String.class","java/lang/StringLatin1.class","java/lang/StringUTF16.class","java/lang/ConditionalSpecialCasing.class","java/lang/ConditionalSpecialCasing$Entry.class","java/text/BreakIterator.class","sun/text/Normalizer.class","sun/text/RuleBasedBreakIterator.class","sun/text/DictionaryBasedBreakIterator.class","sun/text/BreakDictionary.class","sun/text/CompactByteArray.class","sun/text/SupplementaryCharacterData.class"};
        for(int i=0;i<classes.length;i++) {
            try(InputStream input=ClassLoader.getSystemResourceAsStream(classes[i])) {
                metadata.append("    \"").append(classes[i]).append("\": \"").append(hash(input.readAllBytes())).append('"').append(i+1==classes.length ? "\n" : ",\n");
            }
        }
        metadata.append("  }\n}\n");Files.writeString(root.resolve("provenance.json"),metadata);
        System.out.print(metadata);
    }
}
