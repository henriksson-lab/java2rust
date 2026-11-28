import java.net.URL;
import java.nio.file.*;
import java.util.Locale;
/** Original String/Locale/URL calls only, no native text or URL algorithms. */
public class UrlTextOracle {
    static String hex(String s) {
        if (s.isEmpty()) return "-";
        StringBuilder out = new StringBuilder();
        for (int i=0;i<s.length();i++) { if(i>0)out.append(','); out.append(String.format(Locale.ROOT,"%04x",(int)s.charAt(i))); }
        return out.toString();
    }
    public static void main(String[] args) throws Exception {
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            String[] r=line.split("\\t",-1);
            String a=UrlParserOracle.decode(r[1]),b=UrlParserOracle.decode(r[2]);
            Locale.setDefault(Locale.forLanguageTag(r[3]));
            System.out.println(r[0]+"\t"+a.equalsIgnoreCase(b)+"\t"+hex(a.toLowerCase()));
        }
        Locale.setDefault(Locale.ROOT);
        Locale.setDefault(Locale.Category.FORMAT,Locale.forLanguageTag("tr"));
        URL before=new URL("http://I-NOT-IN-HOSTS/a");
        System.out.println("format-only\t"+before.hashCode());
        URL deferred=new URL("http://I-NOT-IN-HOSTS/a");
        Locale.setDefault(Locale.forLanguageTag("tr"));
        System.out.println("generic-tr\t"+deferred.hashCode());
        Locale.setDefault(Locale.ROOT);
        System.out.println("cached-tr\t"+deferred.hashCode());
        System.out.println("fresh-root\t"+new URL("http://I-NOT-IN-HOSTS/a").hashCode());
        URL a=new URL("http://\u0130-host/a"), b=new URL("http://i-host/a");
        System.out.println("unicode-url\t"+a.equals(b)+"\t"+a.sameFile(b)+"\t"+a.hashCode()+"\t"+b.hashCode());
    }
}
