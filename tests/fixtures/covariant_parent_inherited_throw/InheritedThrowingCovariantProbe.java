package p;
class Value { int state; }
class Sub extends Value { int onlySub() { return state + 100; } }
interface A { Value value() throws Exception; }
interface B { Sub value() throws Exception; }
interface Both extends A, B { }
class BaseImplementation {
    final Sub retained = new Sub();
    int calls;
    boolean empty;
    boolean fail;
    public Sub value() throws Exception {
        calls++;
        if (fail) { throw new Exception("stop"); }
        return empty ? null : retained;
    }
}
class Implementation extends BaseImplementation implements Both { }
public class InheritedThrowingCovariantProbe {
    public static int run() throws Exception {
        Implementation original = new Implementation();
        Both view = original;
        A parent = view;
        Sub first = view.value();
        Value base = parent.value();
        if (first != base || original.calls != 2) { return 1; }
        base.state = 7;
        if (first.onlySub() != 107) { return 2; }
        original.empty = true;
        if (parent.value() != null || original.calls != 3) { return 3; }
        original.fail = true;
        try { parent.value(); return 4; }
        catch (Exception expected) {
            if (original.calls != 4) { return 5; }
            if (!expected.getClass().getName().equals("java.lang.Exception")) { return 6; }
            if (!expected.getMessage().equals("stop")) { return 7; }
        }
        original.fail = false;
        original.empty = false;
        if (parent.value() != base || original.calls != 5) { return 8; }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
