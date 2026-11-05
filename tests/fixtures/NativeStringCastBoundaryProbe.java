public class NativeStringCastBoundaryProbe {
    static class String {}
    static java.lang.String trace = "";
    static java.lang.String original = new java.lang.String("same");
    static Object[] cells = {original};
    Object[] items;
    NativeStringCastBoundaryProbe(Object[] value) {items=value;}
    static void mark(java.lang.String value) {trace += value;}
    static Object[] source(boolean fail) {mark("A"); if(fail)throw new IllegalStateException("source"); return cells;}
    static NativeStringCastBoundaryProbe holder() {mark("H"); return new NativeStringCastBoundaryProbe(cells);}
    static int index(int value,boolean fail) {mark("I"); if(fail)throw new IllegalArgumentException("index"); return value;}
    static java.lang.String result(boolean fail) {return (java.lang.String)source(fail)[index(0,false)];}
    static boolean argument(java.lang.String value) {mark("C");return value==original;}
    static Object get() {mark("G"); return cells[0];}
    static void row(java.lang.String name,boolean value) {System.out.println(name+":"+value);if(!value)throw new AssertionError(name);}
    public static void main(java.lang.String[] args) {
        trace=""; java.lang.String local=(java.lang.String)source(false)[index(0,false)];
        row("local-alias-once",local==original && trace.equals("AI"));
        trace=""; java.lang.String returned=result(false);
        row("return-alias-once",returned==original && trace.equals("AI"));
        trace=""; boolean accepted=argument((java.lang.String)source(false)[index(0,false)]);
        row("argument-after-completion",accepted && trace.equals("AIC"));
        trace=""; java.lang.String receiver=(java.lang.String)holder().items[index(0,false)];
        row("receiver-before-index",receiver==original && trace.equals("HI"));
        trace=""; java.lang.String getter=(java.lang.String)get();
        row("getter-alias-once",getter==original && trace.equals("G"));
        cells[0]=null;
        trace=""; java.lang.String nullable=(java.lang.String)source(false)[index(0,false)];
        row("null-local",nullable==null && trace.equals("AI"));
        trace=""; row("null-return",result(false)==null && trace.equals("AI"));
        trace=""; row("null-argument",!argument((java.lang.String)source(false)[index(0,false)]) && trace.equals("AIC"));
        cells[0]=Integer.valueOf(1);
        trace=""; try {java.lang.String wrong=(java.lang.String)source(false)[index(0,false)]; throw new AssertionError("CCE absent");}
        catch(ClassCastException expected){row("wrong-cce-after-access",trace.equals("AI"));}
        trace=""; try {argument((java.lang.String)source(false)[index(0,false)]);throw new AssertionError("CCE absent");}
        catch(ClassCastException expected){row("wrong-argument-not-invoked",trace.equals("AI"));}
        trace=""; try {java.lang.String wrong=(java.lang.String)source(false)[index(2,false)];throw new AssertionError("bounds absent");}
        catch(ArrayIndexOutOfBoundsException expected){row("bounds-before-class-check",trace.equals("AI"));}
        trace=""; try {java.lang.String wrong=(java.lang.String)source(true)[index(0,false)];throw new AssertionError("source throw absent");}
        catch(IllegalStateException expected){row("source-throw-before-index",trace.equals("A"));}
        trace=""; try {java.lang.String wrong=(java.lang.String)source(false)[index(0,true)];throw new AssertionError("index throw absent");}
        catch(IllegalArgumentException expected){row("index-throw-before-class-check",trace.equals("AI"));}
        cells=null;
        trace=""; try {java.lang.String wrong=(java.lang.String)source(false)[index(0,false)];throw new AssertionError("NPE absent");}
        catch(NullPointerException expected){row("null-array-index-evaluated",trace.equals("AI"));}
        trace=""; try {java.lang.String wrong=(java.lang.String)source(false)[index(0,true)];throw new AssertionError("index throw absent");}
        catch(IllegalArgumentException expected){row("index-throw-before-array-null",trace.equals("AI"));}
        cells=new Object[]{original};
        row("original-header-still-live",((java.lang.String)cells[0])==original);
    }
}
