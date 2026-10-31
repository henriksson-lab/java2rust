import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.*;
public class RegexResourceKernelOracle {
    static String decode(String value) {
        StringBuilder out=new StringBuilder();
        for(int i=0;i<value.length();i++) {
            char ch=value.charAt(i);
            if(ch=='\\') { ch=value.charAt(++i); ch=ch=='n'?'\n':ch=='r'?'\r':ch=='t'?'\t':ch; }
            out.append(ch);
        }
        return out.toString();
    }
    static String unhex(String value) {
        StringBuilder out=new StringBuilder();
        for(int i=0;i<value.length();i+=4) out.append((char)Integer.parseInt(value.substring(i,i+4),16));
        return out.toString();
    }
    static String units(String value) {
        StringBuilder out=new StringBuilder();
        for(int i=0;i<value.length();i++) out.append(String.format("%04x",(int)value.charAt(i)));
        return out.toString();
    }
    public static void main(String[] args) throws Exception {
        List<String> patterns=Files.readAllLines(Paths.get(args[0]),StandardCharsets.UTF_8);
        List<String> inputs=Files.readAllLines(Paths.get(args[1]),StandardCharsets.UTF_8);
        for(int p=1;p<patterns.size();p++) {
            String[] fields=patterns.get(p).split("\t",3);
            Pattern pattern=Pattern.compile(decode(fields[2]),Integer.parseInt(fields[1]));
            for(int i=0;i<inputs.size();i++) {
                String input=unhex(inputs.get(i).split("\t",2)[1]);
                Matcher matcher=pattern.matcher(input);
                boolean hasMatch=matcher.find();
                String found=hasMatch?matcher.start()+","+matcher.end()+","+units(matcher.group()):"none";
                System.out.println(p+":"+i+":find="+found);
                if(hasMatch) for(int g=1;g<=matcher.groupCount();g++) {
                    String group=matcher.group(g);
                    System.out.println(p+":"+i+":group"+g+"="+(group==null?"null":matcher.start(g)+","+matcher.end(g)+","+units(group)));
                }
                System.out.println(p+":"+i+":matches="+pattern.matcher(input).matches());
            }
        }
    }
}
