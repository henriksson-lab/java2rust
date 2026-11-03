import java.util.ArrayList;
import java.util.List;
public class CanonicalEqualsArgumentOrderProbe {
    static int evaluations;
    static class Key {
        int calls;
        public boolean equals(java.lang.Object other) {calls++;return other!=null;}
    }
    static Key create(){return new Key();}
    static java.lang.Object expose(Key value){return value;}
    static List capture(Key value){List values=new ArrayList();values.add(expose(value));return values;}
    static java.lang.Object produce(Key value,boolean fail){evaluations++;if(fail)throw new IllegalStateException("argument");return expose(value);}
    public static void main(String[] args){
        Key value=create();
        if(value.equals(null))throw new AssertionError("null result");
        if(!value.equals(produce(value,false)))throw new AssertionError("ordinary result");
        if(evaluations!=1||value.calls!=2)throw new AssertionError("ordinary evaluation count");
        try{value.equals(produce(value,true));throw new AssertionError("argument throw missing");}catch(IllegalStateException expected){}
        if(evaluations!=2||value.calls!=2)throw new AssertionError("throw evaluation count");
        Key absent=null;
        try{absent.equals(produce(value,true));throw new AssertionError("argument must precede receiver null");}catch(IllegalStateException expected){}
        try{absent.equals(produce(value,false));throw new AssertionError("receiver null missing");}catch(NullPointerException expected){}
        if(evaluations!=4||value.calls!=2||capture(value).size()!=1)throw new AssertionError("final evaluation count");
    }
}
