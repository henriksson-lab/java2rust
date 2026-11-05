public class ConstructorNativeViewFieldProbe {
    static CharSequence saved;
    static int trace;
    static int arguments;
    static int constructions;
    final java.lang.String value;
    ConstructorNativeViewFieldProbe(java.lang.String input) {
        trace=trace*10+2;constructions++;
        value=input;
        saved=input;
    }
    java.lang.String escape() {return value;}
    static java.lang.String argument(java.lang.String input) {trace=trace*10+1;arguments++;return input;}
    static void row(java.lang.String label,boolean pass) {System.out.println(label+":"+pass);if(!pass)throw new AssertionError(label);}
    public static void main(java.lang.String[] args) {
        java.lang.String original=new java.lang.String("same");
        java.lang.String distinct=new java.lang.String("same");
        trace=0;arguments=0;
        ConstructorNativeViewFieldProbe first=new ConstructorNativeViewFieldProbe(argument(original));
        row("alias-order",saved==original && first.escape()==original && trace==12 && arguments==1 && constructions==1);
        trace=0;arguments=0;
        ConstructorNativeViewFieldProbe second=new ConstructorNativeViewFieldProbe(argument(distinct));
        row("distinct-equal",saved==distinct && saved!=original && distinct.equals(original) && second.escape()==distinct && trace==12 && arguments==1 && constructions==2);
        trace=0;arguments=0;
        ConstructorNativeViewFieldProbe empty=new ConstructorNativeViewFieldProbe(argument(null));
        row("null-order",saved==null && empty.escape()==null && trace==12 && arguments==1 && constructions==3);
        row("retained-headers",first.escape()==original && second.escape()==distinct && first.escape()!=second.escape());
    }
}
