import java.util.regex.*;
public class RegexObjectOracle {
    interface Action { Object run(); }
    static void observe(String tag, Action action) {
        try { Object value=action.run();System.out.println(tag+"="+(value==null?"null":value)); }
        catch(Throwable error) {System.out.println(tag+"="+error.getClass().getSimpleName()+":"+error.getMessage());}
    }
    static String units(String value) {
        StringBuilder out=new StringBuilder();for(int i=0;i<value.length();i++)out.append(String.format("%04x",(int)value.charAt(i)));return out.toString();
    }
    public static void main(String[] args) {
        String text=new String("(a)");Pattern pattern=Pattern.compile(text);
        System.out.println("pattern-text="+(pattern.pattern()==text)+","+(pattern.toString()==text));
        System.out.println("pattern-alias="+(pattern==pattern)+","+(pattern==Pattern.compile(text)));
        String input=new String("a");Matcher matcher=pattern.matcher(input);Matcher alias=matcher;
        observe("before.group",()->matcher.group());
        observe("before.group-bad",()->matcher.group(9));
        observe("before.group-name",()->matcher.group("missing"));
        observe("before.group-null",()->matcher.group((String)null));
        observe("before.start",()->matcher.start());
        observe("before.end-bad",()->matcher.end(9));
        System.out.println("first-find="+matcher.find());
        System.out.println("capture-identity="+(matcher.group()==input)+","+(matcher.group(1)==input));
        System.out.println("alias-find="+alias.find());
        observe("failed.group",()->matcher.group());
        matcher.reset();matcher.find();
        observe("matched.group-bad",()->matcher.group(9));
        observe("matched.group-negative",()->matcher.group(-1));
        observe("matched.group-name",()->matcher.group("missing"));
        observe("matched.group-null",()->matcher.group((String)null));
        observe("matched.start-bad",()->matcher.start(9));
        observe("matched.end-negative",()->matcher.end(-1));
        observe("bad-find-index",()->matcher.find(-1));
        observe("after-bad-find.group",()->matcher.group());
        Matcher absent=Pattern.compile("(a)?b").matcher("b");absent.find();
        System.out.println("absent="+absent.group(1)+","+absent.start(1)+","+absent.end(1));
        Matcher middle=Pattern.compile("()").matcher(input);middle.find();
        System.out.println("empty-capture-interned="+(middle.group(1)==""));
        Matcher empty=Pattern.compile("").matcher(input);
        System.out.println("empty-finds="+empty.find()+","+empty.find()+","+empty.find());
        observe("empty-failed.group",()->empty.group());
        observe("empty-failed.start",()->empty.start());
        Matcher mixed=Pattern.compile("a").matcher("aba");
        System.out.println("mixed="+mixed.find()+","+mixed.matches()+","+mixed.find()+","+mixed.start());
        StringBuilder live=new StringBuilder("ab");Matcher retry=Pattern.compile("a").matcher(live);
        System.out.println("retry-first="+retry.find()+","+retry.find());live.setCharAt(1,'a');
        System.out.println("retry-mutated="+retry.find()+","+retry.start());
        String noMatch=new String("abc");
        System.out.println("no-match-identity="+(Pattern.compile("z").matcher(noMatch).replaceAll("x")==noMatch)+","+(noMatch.replaceAll("z","x")==noMatch));
        System.out.println("matcher-no-match-identity="+(Pattern.compile("z").matcher(noMatch).replaceAll("x")==noMatch));
        observe("compile-null",()->Pattern.compile(null));
        observe("compile-null-badflags",()->Pattern.compile(null,0x40000000));
        observe("compile-badflags",()->Pattern.compile("a",0x40000000));
        observe("matcher-null",()->pattern.matcher(null));
        Matcher replacement=Pattern.compile("a").matcher("a");
        observe("replace-null",()->replacement.replaceAll((String)null));
        observe("replace-bad-group",()->replacement.replaceAll("$9"));
        observe("replace-bad-dollar",()->replacement.replaceAll("$"));
        observe("replace-first-null",()->replacement.replaceFirst((String)null));
        observe("replace-first-null-nomatch",()->Pattern.compile("z").matcher(noMatch).replaceFirst((String)null));
        observe("replace-all-null-nomatch",()->Pattern.compile("z").matcher(noMatch).replaceAll((String)null));
        observe("replace-digit-tail",()->Pattern.compile("(a)").matcher("a").replaceAll("$12"));
        observe("replace-empty-name",()->replacement.replaceAll("${}"));
        observe("replace-unclosed-name",()->replacement.replaceAll("${name"));
        observe("replace-digit-name",()->replacement.replaceAll("${1}"));
        observe("replace-named",()->Pattern.compile("(?<n>a)").matcher("a").replaceAll("${n}${n}"));
        String raw=new String(new char[]{'\ud800'});
        System.out.println("raw-replacement-units="+units(Pattern.compile("(.)").matcher(raw).replaceAll("$1$1")));
        System.out.println("matcher-alias="+(matcher==alias)+","+(matcher==pattern.matcher(input)));
    }
}
