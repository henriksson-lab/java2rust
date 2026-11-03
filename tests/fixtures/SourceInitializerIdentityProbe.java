public class SourceInitializerIdentityProbe {
    static final class Value { final int value; Value(int value){this.value=value;} }
    static Object[] stored;
    public static void main(String[] args){
        Value value=new Value(7);
        stored=new Object[]{value,value};
        if(stored[0]!=stored[1])throw new AssertionError(1);
        if(((Value)stored[0]).value!=7)throw new AssertionError(2);
        System.out.println("0");
    }
}
