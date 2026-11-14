import java.util.function.IntBinaryOperator;

public class PrimitiveOperatorProbe {
    static class Order implements IntBinaryOperator {
        int calls;
        public int applyAsInt(int left, int right) {
            calls++;
            return left - right;
        }
    }
    static Order held;
    public static IntBinaryOperator make() {
        held = new Order();
        return held;
    }
    public static int run() {
        IntBinaryOperator operator = make();
        if (operator.applyAsInt(3, 4) != -1) return 1;
        if (held.calls != 1) return 2;
        return 0;
    }
    public static void main(String[] args) {
        System.out.println(run());
    }
}
