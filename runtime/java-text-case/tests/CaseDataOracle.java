import java.io.*;
import java.text.*;
import java.util.*;

public class CaseDataOracle {
    static String units(String text) {
        StringBuilder result=new StringBuilder();
        for(int i=0;i<text.length();i++) {
            if(i!=0) result.append(',');
            result.append(Integer.toHexString(text.charAt(i)));
        }
        return result.toString();
    }
    public static void main(String[] args) throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2")) throw new AssertionError("oracle JDK must match pinned case data");
        BufferedReader reader=new BufferedReader(new InputStreamReader(System.in));
        String line;
        while((line=reader.readLine())!=null) {
            if(line.startsWith("M ")) {
                int point=Integer.parseInt(line.substring(2),16);
                String value=new String(Character.toChars(point));
                String lower=value.toLowerCase(Locale.ROOT),upper=value.toUpperCase(Locale.ROOT);
                System.out.println(units(lower)+"|"+units(upper)+"|"+(lower==value)+"|"+(upper==value));
            } else if(line.startsWith("W ")) {
                String[] request=line.substring(2).split("\\|",-1);String payload=request[1];String[] parts=payload.isEmpty() ? new String[0] : payload.split(",");
                char[] value=new char[parts.length];for(int i=0;i<parts.length;i++)value[i]=(char)Integer.parseInt(parts[i],16);
                BreakIterator words=BreakIterator.getWordInstance(Locale.forLanguageTag(request[0]));words.setText(new String(value));
                StringBuilder output=new StringBuilder();
                for(int i=words.first();i!=BreakIterator.DONE;i=words.next()) {
                    if(output.length()!=0)output.append(',');output.append(i);
                }
                System.out.println(output);
            } else if(line.startsWith("B ")) {
                String[] request=line.substring(2).split("\\|",2);
                String[] payload=request[1].split("\\|",-1);
                String[] parts=payload[0].isEmpty() ? new String[0] : payload[0].split(",");
                char[] value=new char[parts.length];for(int i=0;i<parts.length;i++)value[i]=(char)Integer.parseInt(parts[i],16);
                BreakIterator words=BreakIterator.getWordInstance(Locale.forLanguageTag(request[0]));words.setText(new String(value));
                StringBuilder output=new StringBuilder();
                for(String index:payload[1].split(","))output.append(words.isBoundary(Integer.parseInt(index)) ? '1' : '0');
                System.out.println(output);
            } else if(line.startsWith("C ")) {
                String[] payload=line.substring(2).split("\\|",-1);
                String[] parts=payload[1].isEmpty() ? new String[0] : payload[1].split(",");
                char[] value=new char[parts.length];for(int i=0;i<parts.length;i++)value[i]=(char)Integer.parseInt(parts[i],16);
                String text=new String(value);Locale locale=Locale.forLanguageTag(payload[0]);
                String lower=text.toLowerCase(locale),upper=text.toUpperCase(locale);
                System.out.println(units(lower)+"|"+units(upper)+"|"+(lower==text)+"|"+(upper==text));
            } else throw new AssertionError("unknown request");
        }
    }
}
