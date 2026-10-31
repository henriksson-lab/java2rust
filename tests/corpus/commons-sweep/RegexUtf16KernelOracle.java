import java.util.regex.*;
public class RegexUtf16KernelOracle {
    static String units(String value) {
        StringBuilder out = new StringBuilder();
        for (int i=0;i<value.length();i++) out.append(String.format("%04x",(int)value.charAt(i)));
        return out.toString();
    }
    public static void main(String[] args) {
        String[] inputs = {"a\ud83d\ude00b", "\ud83d\ude00", "a\ud83db", "a\ude00b", "a\nb", "a\n"};
        String[] patterns = {".", "", "\ud83d", "\ude00", "[\ud83d]", "[\ude00]", "\ud83d\ude00", "(.)", ".*$", "^.*$", "\\x{1F600}", "\\uD83D\\uDE00", "\\uD83D", "\\uDE00", "[\\uD83D\\uDE00]"};
        for (int p=0;p<patterns.length;p++) for(int i=0;i<inputs.length;i++) {
            Pattern pattern=Pattern.compile(patterns[p]);
            Matcher matcher=pattern.matcher(inputs[i]);
            int n=0;
            while (matcher.find()) {
                if (++n>32) throw new AssertionError("find does not terminate");
                System.out.println(p+":"+i+":"+n+"="+matcher.start()+","+matcher.end()+","+units(matcher.group()));
            }
            System.out.println(p+":"+i+":end="+n);
            if (inputs[i].length()>1) {
                matcher.reset();
                boolean found=matcher.find(1);
                System.out.println(p+":"+i+":from1="+(found ? matcher.start()+","+matcher.end()+","+units(matcher.group()) : "none"));
            }
        }
    }
}
