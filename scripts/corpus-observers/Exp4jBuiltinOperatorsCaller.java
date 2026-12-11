import net.objecthunter.exp4j.operator.Operator;
import net.objecthunter.exp4j.operator.Operators;

public final class Exp4jBuiltinOperatorsCaller {
    public static boolean changeAllowedCharacter() {
        char[] allowed = Operator.ALLOWED_OPERATOR_CHARS;
        char initial = allowed[0];
        allowed[0] = '?';
        boolean changed = Operator.ALLOWED_OPERATOR_CHARS[0] == '?'
                && Operator.isAllowedOperatorChar('?')
                && !Operator.isAllowedOperatorChar('+');
        allowed[0] = initial;
        return changed && Operator.isAllowedOperatorChar('+');
    }

    public static double applyShort() {
        return Operators.getBuiltinOperator('/', 2).apply(1.0);
    }

    public static double applyEmpty() {
        return Operators.getBuiltinOperator('+', 1).apply();
    }

    public static double applyNull() {
        return Operators.getBuiltinOperator('+', 1).apply((double[]) null);
    }

    public static Operator weighted(String symbol) {
        return new Operator(symbol, 2, false, 37) {
            @Override
            public double apply(double... values) {
                return values[0] * 2.0 + values[1];
            }
        };
    }

    public static double weightedResult() {
        return weighted(new String("custom")).apply(1.0, 0.5);
    }

    public static Operator noOperands() {
        return new Operator(null, -1, true, -7) {
            @Override
            public double apply(double... values) {
                return 0.25;
            }
        };
    }

    public static double noOperandsResult() {
        return noOperands().apply();
    }
}
