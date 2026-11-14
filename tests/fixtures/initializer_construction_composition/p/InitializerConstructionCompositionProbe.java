package p;
import java.util.HashSet;
public class InitializerConstructionCompositionProbe {
    static class Parent {
        static Parent saved;
        int base;
        int early;
        {
            HashSet<String> values = new HashSet<>();
            values.add("same");
            values.add("same");
            base = values.size();
        }
        Parent() { saved = this; early = read(); }
        int read() { return -1; }
        int baseValue() { return base; }
        int earlyValue() { return early; }
    }
    static class Child extends Parent {
        int value = 7;
        { value += 2; }
        int read() { return value; }
    }
    public static int run() {
        Parent.saved = null;
        Child child = new Child();
        if (child.baseValue() != 1) return 1;
        if (child.earlyValue() != 0) return 2;
        if (child.read() != 9) return 3;
        Parent first = Parent.saved;
        if (first != child || first.read() != 9) return 4;
        ((Child) first).value = 11;
        if (child.read() != 11 || first.read() != 11) return 5;
        Child second = new Child();
        if (second == child || Parent.saved != second) return 6;
        if (second.baseValue() != 1 || second.earlyValue() != 0 || second.read() != 9) return 7;
        if (first.read() != 11 || child.read() != 11) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
