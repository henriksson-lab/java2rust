import java.util.function.Supplier;
public class StatefulSupplierBranchProbe {
    static class Value {
        private final double value;
        Value(double value) { this.value = value; }
        double read() { return value; }
    }
    static Supplier<Value> make(double a) {
        return new Supplier<Value>() {
            private int n;
            private double value = 123;
            public Value get() {
                final int m = n;
                final double value;
                if ((m & 1) == 0) value = a + m;
                else value = -(a + m);
                n = m + 1;
                return new Value(value);
            }
        };
    }
    public static int run() {
        Supplier<Value> first = make(2);
        Supplier<Value> alias = first;
        if (first.get().read() != 2) return 1;
        if (alias.get().read() != -3) return 2;
        if (first.get().read() != 4) return 3;
        if (make(5).get().read() != 5) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
