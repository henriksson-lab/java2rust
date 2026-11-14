public class OwningParentTransferProbe {
    static final class A extends contract.Parent {
        int count;
        public int step() { return ++count; }
    }
    static final class B extends contract.Parent {
        int count;
        public int step() { count += 2; return count; }
    }
    public static int run() {
        A value = new A();
        contract.Parent alias = value;
        if (alias.step() != 1 || value.count != 1) { return 1; }
        value.count = 7;
        if (alias.step() != 8 || value.count != 8) { return 2; }
        B other = new B();
        contract.Parent second = other;
        if (second.step() != 2 || other.count != 2 || value.count != 8) { return 3; }
        alias = second;
        if (alias.step() != 4 || other.count != 4 || value.count != 8) { return 4; }
        if (value.step() != 9) { return 5; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
