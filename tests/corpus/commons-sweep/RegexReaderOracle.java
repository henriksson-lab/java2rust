import java.util.regex.*;
public class RegexReaderOracle {
    static final class Sequence implements CharSequence {
        final StringBuilder text;
        final int failAt;
        boolean changeOnRead;
        Sequence(String value, int failAt) { text=new StringBuilder(value); this.failAt=failAt; }
        public int length() { return text.length(); }
        public char charAt(int index) {
            if(index>=failAt) throw new IllegalStateException("unit"+index);
            if(changeOnRead && index==0) {changeOnRead=false;text.setCharAt(1,'c');}
            return text.charAt(index);
        }
        public CharSequence subSequence(int start,int end) { return text.subSequence(start,end); }
        public String toString() { return text.toString(); }
    }
    static void observe(String pattern, String text, int failAt) {
        Sequence source=new Sequence(text,failAt);
        Matcher matcher=Pattern.compile(pattern).matcher(source);
        try {
            if(matcher.find()) System.out.println(pattern+"="+matcher.start()+","+matcher.end()+","+matcher.group());
            else System.out.println(pattern+"=none");
        } catch(RuntimeException expected) {System.out.println(pattern+"="+expected.getClass().getSimpleName()+":"+expected.getMessage());}
    }
    static String units(String value) {
        StringBuilder out=new StringBuilder();
        for(int i=0;i<value.length();i++) out.append(String.format("%04x",(int)value.charAt(i)));
        return out.toString();
    }
    static void backtracking() {
        String[][] cases={{"(a|ab)b","abb"},{"(a|aa)*","aaaa"},{"(a(b)?)+","aba"},
            {".{0,2}","a\ud83d\ude00b"},{"(a?){2}","a"},{"(a?){0,3}","a"},
            {"((a)?)*","a"},{"(())+",""},{"((a|b)*)b","abab"},{"(^)*a","a"},{"((?:)*)*",""},
            {"(^)+a","a"},{"(^){0,3}a","a"},{"(^){2}a","a"},{"()*a","a"},{"()+a","a"},
            {"(())*a","a"},{"(?:(^))*a","a"},{"((^))*a","a"},{"(a{0})*a","a"},{"(a?)*a","a"},
            {"((?:)*)*a","a"},{"(?:(^)|a)*a","a"},{"(a|)*a","a"},{"(a*)*a","a"}};
        for(int i=0;i<cases.length;i++) for(String mode:new String[]{"find","matches"}) {
            Matcher matcher=Pattern.compile(cases[i][0]).matcher(cases[i][1]);
            boolean found=mode.equals("find")?matcher.find():matcher.matches();
            String prefix="backtrack:"+i+":"+mode;
            System.out.println(prefix+"="+(found?matcher.start()+","+matcher.end():"none"));
            if(found) for(int g=0;g<=matcher.groupCount();g++) {
                String group=matcher.group(g);
                System.out.println(prefix+":group"+g+"="+(group==null?"null":units(group)));
            }
        }
        String line="a".repeat(131072);
        Matcher matcher=Pattern.compile("(.*)").matcher(line);
        boolean full=matcher.matches();
        System.out.println("long-line="+full+","+matcher.start()+","+matcher.end()+","+matcher.group(1).length());
    }
    public static void main(String[] args) {
        observe("(a|..)","ab",1);
        observe("(a|..)$","ab",1);
        observe("(z|..)","ab",1);
        observe("a+","aaaa",3);
        observe("a?","ab",1);
        observe("z","ab",1);
        Sequence changing=new Sequence("ab",3);changing.changeOnRead=true;
        System.out.println("live-mutation="+Pattern.compile("ab").matcher(changing).matches());
        Sequence growing=new Sequence("a",3);Matcher bounded=Pattern.compile("b").matcher(growing);
        growing.text.append('b');
        System.out.println("before-reset="+bounded.find());
        bounded.reset();System.out.println("after-reset="+bounded.find()+","+bounded.start()+","+bounded.end());
        backtracking();
    }
}
