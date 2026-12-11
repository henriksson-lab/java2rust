import net.objecthunter.exp4j.operator.Operator;
import net.objecthunter.exp4j.operator.Operators;

public final class Exp4jBuiltinOperatorsDirectOracle {
    public static void main(String[] args) {
        call('+', 2, 1.5, 2.25);
        call('-', 2, 1.5, 2.25);
        call('*', 2, 2.5, -4.0);
        call('/', 2, 3.0, 2.0);
        call('^', 2, -2.0, 3.0);
        call('^', 2, -2.0, 0.5);
        call('%', 2, -7.0, 2.0);
        call('%', 2, -4.0, 2.0);
        call('+', 1, -0.0);
        call('-', 1, 0.0);
        call('-', 1, -0.0);
        call('/', 2, 1.0, 0.0);
        call('/', 2, 1.0, -0.0);
        call('%', 2, 1.0, 0.0);
        call('%', 2, 1.0, -0.0);
        call('/', 2, 1.0, Double.NaN);

        System.out.println("arity-lookup=" + (operator('+', 0) == operator('+', 2))
                + "|" + (operator('-', -1) == operator('-', 2))
                + "|" + (operator('/', 1) == operator('/', 2))
                + "|" + (operator('^', 19) == operator('^', 2))
                + "|" + (operator('+', 1) != operator('+', 2)));
        System.out.println("unknown=" + (operator('?', 2) == null) + "|" + (operator('!', 2) == null)
                + "|" + (operator('\u00a7', 1) == null));
        System.out.println("allowed=" + Operator.ALLOWED_OPERATOR_CHARS.length
                + "|" + Operator.isAllowedOperatorChar('+') + "|" + Operator.isAllowedOperatorChar('!')
                + "|" + Operator.isAllowedOperatorChar('\u00a7') + "|" + Operator.isAllowedOperatorChar('?')
                + "|" + Operator.isAllowedOperatorChar('\u2212'));
        char initial = Operator.ALLOWED_OPERATOR_CHARS[0];
        try {
            Operator.ALLOWED_OPERATOR_CHARS[0] = '?';
            System.out.println("array-alias=" + Operator.isAllowedOperatorChar('?')
                    + "|" + Operator.isAllowedOperatorChar('+') + "|" + (operator('+', 2) != null));
        } finally {
            Operator.ALLOWED_OPERATOR_CHARS[0] = initial;
        }
        System.out.println("restored=" + Operator.isAllowedOperatorChar('+') + "|" + Operator.isAllowedOperatorChar('?'));

    }
    private static Operator operator(char symbol, int arity) {
        return Operators.getBuiltinOperator(symbol, arity);
    }

    private static String metadata(Operator value) {
        return value.getSymbol() + "|" + value.getNumOperands() + "|" + value.isLeftAssociative()
                + "|" + value.getPrecedence();
    }

    private static void call(char symbol, int arity, double... values) {
        Operator operator = operator(symbol, arity);
        String label = symbol + ":" + arity + "=" + metadata(operator) + "|";
        try {
            System.out.println(label + bits(operator.apply(values)));
        } catch (ArithmeticException ex) {
            System.out.println(label + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    private static String bits(double number) {
        return Long.toHexString(Double.doubleToLongBits(number));
    }
}
