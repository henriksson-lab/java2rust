public class ReferenceArrayShorthandBirthProbe {
    static Object[] shared={null,1,"static"};
    Object[] values={"instance",null};
    Object[] empty={};
    static String trace="";
    Object[] get(){return values;}
    Object[] getEmpty(){return empty;}
    static void check(boolean condition){if(!condition)throw new AssertionError("shorthand");}
    static int value(String mark,boolean fail){trace+=mark;if(fail)throw new IllegalStateException(mark);return 7;}
    public static int run(){
        Object[] local={null,-1,"local"};Object[] alias=local;
        check(local.getClass()==Object[].class && local.length==3 && local[0]==null);
        check(local[1]==Integer.valueOf(-1));alias[1]=3;check(local[1]==Integer.valueOf(3));
        Object[] none={};Object[] other={};check(none.length==0 && none!=other && none.getClass()==Object[].class);
        Object[] maybe=null;check(maybe==null);Object[] nullableElement={null};maybe=nullableElement;
        check(maybe==nullableElement && maybe[0]==null && maybe.getClass()==Object[].class);
        Object[] sharedAlias=shared;check(sharedAlias.getClass()==Object[].class && sharedAlias[0]==null);
        sharedAlias[1]=2;check(shared[1]==Integer.valueOf(2));
        ReferenceArrayShorthandBirthProbe owner=new ReferenceArrayShorthandBirthProbe();
        Object[] first=owner.get();Object[] again=owner.get();check(first==again && first[1]==null);
        first[0]="changed";check(owner.get()[0].equals("changed"));
        check(owner.getEmpty().length==0 && owner.getEmpty()!=new ReferenceArrayShorthandBirthProbe().getEmpty());
        trace="";
        try {Object[] failed={value("a",false),value("b",true),value("c",false)};return 1;}
        catch(IllegalStateException error){check(error.getMessage().equals("b"));}
        check(trace.equals("ab") && local==alias && local[1]==Integer.valueOf(3));
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
