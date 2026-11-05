public class FormatterIndexSelectionProbe {
    static String trace = "";
    static Object[] live;
    static final class Marker {
        String name;
        int calls;
        Marker(String name) { this.name=name; }
        public String toString() {
            calls++;
            trace += name + calls + ";";
            if (name.equals("A") && calls==1 && live!=null) live[1]=new Marker("C");
            return name + calls;
        }
    }
    static String units(String text) {
        String out="";
        for(int i=0;i<text.length();i++) out += (i==0?"":",") + Integer.toHexString(text.charAt(i));
        return out;
    }
    static void observe(String label,String template,Object[] arguments) {
        trace="";
        try { System.out.println(label+"|ok="+units(String.format(template,arguments))+"|trace="+trace); }
        catch(RuntimeException error) { System.out.println(label+"|error="+error.getClass().getSimpleName()+"|trace="+trace); }
    }
    static Object evaluated(String name,boolean fail) {
        trace+=name;
        if(fail) throw new IllegalStateException(name);
        return new Marker(name);
    }
    public static void main(String[] args) {
        observe("mixed","%2$s|%s|%<s|%s",new Object[]{"a","b"});
        observe("nonarguments","%2$s%%:%<s%n%s:%<s",new Object[]{"a","b"});
        observe("explicit-relative","%s|%2$<s",new Object[]{"a","b"});
        observe("relative-first","%<s",new Object[]{"a"});
        observe("relative-empty","%<s",new Object[]{});
        observe("relative-null","%<s",null);
        observe("explicit-missing","%3$s",new Object[]{"a","b"});
        observe("explicit-null","%3$s",null);
        observe("explicit-zero","%0$s",new Object[]{"a"});
        observe("explicit-overflow","%2147483648$s",new Object[]{"a"});
        observe("range","Range [%d, %<d + %d) out of bounds for length %d",new Object[]{-1,1,3});
        live=new Object[]{new Marker("A"),new Marker("B")};
        observe("live-rerender","%s|%<s|%s|%2$s",live);
        live=null;
        observe("surrogate","%s|%<s",new Object[]{"\ud800"});
        trace="";
        try { String.format("%<s",evaluated("a",false),evaluated("b",false)); }
        catch(RuntimeException error) { System.out.println("value-eval-first|error="+error.getClass().getSimpleName()+"|trace="+trace); }
        trace="";
        try { String.format((String)null,evaluated("a",false),evaluated("b",true)); }
        catch(RuntimeException error) { System.out.println("null-template-throwing-value|error="+error.getClass().getSimpleName()+"|trace="+trace); }
        trace="";
        try { String.format((String)null,evaluated("a",false)); }
        catch(RuntimeException error) { System.out.println("null-template-value|error="+error.getClass().getSimpleName()+"|trace="+trace); }
    }
}
