public class ReferenceArrayBirthProbe {
    static Object[] values;
    static int effects;
    static int size(int n) { effects=effects*10+1; return n; }
    static String text(int digit) { effects=effects*10+digit; return "value"; }
    static String fail(int digit) { effects=effects*10+digit; throw new IllegalStateException(); }
    static Object[] local(int n) { return new Object[size(n)]; }
    static void reset(int n) { values=new Object[size(n)]; }
    static void check(boolean value,int code) { if(!value)throw new AssertionError(code); }
    public static void main(String[] args) {
        effects=0; reset(0);
        check(values.length==0 && effects==1,1);
        effects=0; reset(3);
        check(values.length==3 && effects==1,2);
        check(values[0]==null && values[1]==null && values[2]==null,3);
        Object[] saved=values;
        effects=0;
        try { reset(-1); throw new AssertionError(4); }
        catch(NegativeArraySizeException expected){check(effects==1,5);}
        check(values==saved && values.length==3,6);
        effects=0;
        values=new Object[]{text(1),text(2)};
        check(effects==12 && values.length==2,7);
        check(values[0]=="value" && values[1]=="value",8);
        saved=values; effects=0;
        try { values=new Object[]{text(1),fail(2),text(3)}; throw new AssertionError(9); }
        catch(IllegalStateException expected){check(effects==12,10);}
        check(values==saved && values.length==2,11);
        effects=0;
        Object[] ordinary=local(2);
        check(ordinary.length==2 && ordinary[0]==null && effects==1,12);
        ordinary[0]="local";
        Object[] alias=ordinary;
        alias[1]="second";
        check(ordinary[0]=="local" && ordinary[1]=="second",13);
        check(values[0]=="value" && values[1]=="value",14);
        System.out.println("0");
    }
}
