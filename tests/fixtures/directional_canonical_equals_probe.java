import java.util.List;
import java.util.ArrayList;
import java.util.function.Consumer;
public class DirectionalCanonicalEqualsProbe {
    static class Key {
        int calls;
        int mode;
        java.lang.Object retained;
        Consumer<java.lang.Object> hook;
        public boolean equals(java.lang.Object other) {
            calls++;
            if (hook != null) hook.accept(null);
            retained=other;
            if (mode==1) throw new IllegalStateException("query");
            return other!=null;
        }
    }
    static Key create() {return new Key();}
    static java.lang.Object expose(Key value) {return value;}
    static List capture(Key value) {List result=new ArrayList();result.add(expose(value));return result;}
    static boolean routeCanonical(Key value) {return value.equals(expose(value));}
    public static void main(String[] args) {
        Key value=create();
        java.lang.Object string="text";
        if (string.equals(expose(value))) throw new AssertionError("String direction");
        if (value.calls!=0) throw new AssertionError("rhs override ran");
        if (!value.equals(string)) throw new AssertionError("source direction");
        if (value.calls!=1||value.retained!=string) throw new AssertionError("retained argument");
        if (value.equals(null)) throw new AssertionError("source null");
        if (value.calls!=2) throw new AssertionError("source null skipped");
        value.mode=1;
        try {value.equals(string);throw new AssertionError("throw skipped");}
        catch(IllegalStateException expected) {}
        if(value.calls!=3||capture(value).size()!=1)throw new AssertionError("effect count");
    }
}
