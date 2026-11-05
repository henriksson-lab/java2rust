public class BoxedPrimitiveBirthEffectsProbe {
    static String trace="";
    static Object[] shared;
    static int value(String name, int value, boolean fail) {
        trace+=name;
        if(fail) throw new IllegalStateException(name);
        return value;
    }
    public static int run() {
        trace="";
        Object[] values={value("a",-1,false),value("b",1,false)};
        if(!trace.equals("ab") || values[0]!=Integer.valueOf(-1) || values[1]!=Integer.valueOf(1)) return 1;
        try { values=new Object[]{value("c",2,false),value("d",3,true),value("e",4,false)}; return 2; }
        catch(IllegalStateException error) {if(!error.getMessage().equals("d")) return 3;}
        if(!trace.equals("abcd") || values[0]!=Integer.valueOf(-1)) return 4;
        trace="";
        shared=new Object[]{value("a",-1,false),value("b",1,false)};
        Object[] alias=shared;
        try {shared=new Object[]{value("c",2,false),value("d",3,true),value("e",4,false)}; return 5;}
        catch(IllegalStateException error) {if(!error.getMessage().equals("d")) return 6;}
        if(!trace.equals("abcd") || shared!=alias || alias[1]!=Integer.valueOf(1)) return 7;
        return 0;
    }
    public static void main(String[] args) {System.out.println(run());}
}
