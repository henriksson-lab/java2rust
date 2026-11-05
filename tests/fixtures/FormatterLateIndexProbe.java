public class FormatterLateIndexProbe {
    static String trace="";
    static final class Marker {
        String name; boolean fail;
        Marker(String name, boolean fail) { this.name=name; this.fail=fail; }
        public String toString() {
            trace+=name.equals("a")?"A":"B";
            if(fail) throw new IllegalStateException("display");
            return name;
        }
    }
    static Object value(String name, boolean fail) {
        trace+=name;
        return new Marker(name,fail);
    }
    static void observe(String label,String template,boolean fail) {
        trace="";
        try { String text=String.format(template,value("a",fail),value("b",false));
            System.out.println(label+"|ok="+text+"|trace="+trace); }
        catch(RuntimeException error) {
            System.out.println(label+"|error="+error.getClass().getSimpleName()+"|trace="+trace);
        }
    }
    public static void main(String[] args) {
        observe("late-zero","%s %0$s",false);
        observe("late-overflow","%s %2147483648$s",false);
        observe("relative-before-zero","%<s %0$s",false);
        observe("late-zero-before-display-throw","%s %0$s",true);
        observe("late-missing-argument","%s %3$s",false);
        observe("missing-relative-runtime","%<s %s",false);
        observe("valid-explicit","%s %2$s",false);
        observe("valid-display-throw","%s %2$s",true);
    }
}
