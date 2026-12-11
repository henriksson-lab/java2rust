import net.objecthunter.exp4j.operator.Operator;

public final class Exp4jBuiltinOperatorsCallerOracle {
    public static void main(String[] args) {
        System.out.println("shared=" + Exp4jBuiltinOperatorsCaller.changeAllowedCharacter());
        failure("short-args", Exp4jBuiltinOperatorsCaller::applyShort);
        failure("absent-args", Exp4jBuiltinOperatorsCaller::applyEmpty);
        failure("null-args", Exp4jBuiltinOperatorsCaller::applyNull);
        String symbol = new String("custom");
        Operator weighted = Exp4jBuiltinOperatorsCaller.weighted(symbol);
        System.out.println("callback=" + metadata(weighted) + "|"
                + bits(Exp4jBuiltinOperatorsCaller.weightedResult()));
        System.out.println("symbol-identity=" + (weighted.getSymbol() == symbol));
        Operator nullable = Exp4jBuiltinOperatorsCaller.noOperands();
        System.out.println("custom-constructor=" + metadata(nullable) + "|"
                + bits(Exp4jBuiltinOperatorsCaller.noOperandsResult()));
        System.out.println("ignored-null-array=" + bits(nullable.apply((double[]) null)));
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=returned");
        } catch (RuntimeException ex) {
            System.out.println(label + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    private static String metadata(Operator value) {
        return value.getSymbol() + "|" + value.getNumOperands() + "|" + value.isLeftAssociative()
                + "|" + value.getPrecedence();
    }

    private static String bits(double number) {
        return Long.toHexString(Double.doubleToLongBits(number));
    }
}
