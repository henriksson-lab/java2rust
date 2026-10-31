import java.io.*;
import java.util.*;

public class LocaleDataOracle {
    static String read(String encoded) {
        if(encoded.isEmpty())return "";
        String[] parts=encoded.split(",");char[] units=new char[parts.length];
        for(int i=0;i<parts.length;i++)units[i]=(char)Integer.parseInt(parts[i],16);
        return new String(units);
    }
    static String units(String text) {
        StringJoiner out=new StringJoiner(",");
        for(int i=0;i<text.length();i++)out.add(Integer.toHexString(text.charAt(i)));
        return out.toString();
    }
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new AssertionError("pinned JDK required");
        BufferedReader input=new BufferedReader(new InputStreamReader(System.in));String line;
        String sample="IİiıΣAภาษาไทยΣ";
        while((line=input.readLine())!=null) {
            if(line.equals("K")) {
                String[] names={"ROOT","ENGLISH","FRENCH","GERMAN","ITALIAN","JAPANESE","KOREAN","CHINESE",
                    "SIMPLIFIED_CHINESE","TRADITIONAL_CHINESE","FRANCE","GERMANY","ITALY","JAPAN","KOREA",
                    "UK","US","CANADA","CANADA_FRENCH","CHINA","PRC","TAIWAN"};
                Locale[] constants=new Locale[names.length];
                for(int i=0;i<names.length;i++)constants[i]=(Locale)Locale.class.getField(names[i]).get(null);
                StringJoiner out=new StringJoiner("|");
                for(Locale value:constants) {
                    out.add(units(value.getLanguage()));out.add(units(value.getCountry()));
                    out.add(units(value.getScript()));out.add(units(value.toString()));out.add(Integer.toString(value.hashCode()));
                    StringBuilder identities=new StringBuilder();
                    for(Locale other:constants)identities.append(value==other?'1':'0');
                    out.add(identities);
                }
                System.out.println(out);continue;
            }
            String[] parts=line.split("\\|",-1);
            Locale value=new Locale(read(parts[0]),read(parts[1]),read(parts[2]));
            Locale other=new Locale(read(parts[0]),read(parts[1]),read(parts[2]));
            String extension=value.getExtension('u');
            StringJoiner out=new StringJoiner("|");
            for(String field:new String[]{value.getLanguage(),value.getCountry(),value.getVariant(),value.getScript(),
                extension==null?"":"u-"+extension,value.toString()})out.add(units(field));
            out.add(Integer.toString(value.hashCode()));
            out.add(Boolean.toString(value.equals(other)));
            out.add(Boolean.toString(value==other));
            out.add(Boolean.toString(value.equals(value.clone())));
            out.add(Boolean.toString(value==value.clone()));
            Locale factory=Locale.of(read(parts[0]),read(parts[1]),read(parts[2]));
            out.add(Boolean.toString(value.equals(factory)));
            out.add(Boolean.toString(value==factory));
            out.add(Boolean.toString(factory==Locale.of(read(parts[0]),read(parts[1]),read(parts[2]))));
            out.add(Boolean.toString(factory==Locale.ENGLISH));
            out.add(Boolean.toString(factory==Locale.US));
            out.add(units(sample.toLowerCase(value)));out.add(units(sample.toUpperCase(value)));
            System.out.println(out);
        }
    }
}
