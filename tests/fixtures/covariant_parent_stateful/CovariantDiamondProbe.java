package p;
class Value {
    int state;
    void bump() { state++; }
}
class Sub extends Value { int onlySub() { return state + 100; } }
interface A { Value value(); }
interface B { Sub value(); }
interface Both extends A, B { }
class Implementation implements Both {
    final Sub retained = new Sub();
    public Sub value() { return retained; }
}
public class CovariantDiamondProbe {
    public static int run() {
        Both view = new Implementation();
        Sub first = view.value();
        first.state = 7;
        if (view.value().onlySub() != 107) { return 1; }
        Value base = first;
        base.bump();
        if (view.value().onlySub() != 108) { return 2; }
        if (first != view.value()) { return 3; }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) { throw new AssertionError(result); }
        System.out.println(result);
    }
}
