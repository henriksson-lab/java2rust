package net.objecthunter.exp4j.tokenizer;

public final class Exp4jValueTokensOracle {
    public static void main(String[] args) {
        System.out.println("tags=" + Token.TOKEN_NUMBER + "|" + Token.TOKEN_OPERATOR + "|"
                + Token.TOKEN_FUNCTION + "|" + Token.TOKEN_PARENTHESES_OPEN + "|"
                + Token.TOKEN_PARENTHESES_CLOSE + "|" + Token.TOKEN_VARIABLE + "|" + Token.TOKEN_SEPARATOR);
        NumberToken zero = new NumberToken(-0.0);
        NumberToken sliced = new NumberToken("xx12.5yy".toCharArray(), 2, 4);
        Token numberParent = sliced;
        System.out.println("number=" + bits(zero.getValue()) + "|" + bits(sliced.getValue())
                + "|" + Exp4jValueTokenCaller.tag(numberParent));
        NumberToken smallest = new NumberToken("x4.9e-324".toCharArray(), 1, 8);
        System.out.println("subnormal=" + bits(smallest.getValue()));
        String name = new String("coordinate");
        VariableToken variable = new VariableToken(name);
        Token variableParent = variable;
        System.out.println("variable=" + variable.getName() + "|" + (variable.getName() == name)
                + "|" + Exp4jValueTokenCaller.tag(variableParent));
        System.out.println("null-name=" + Exp4jValueTokenCaller.nullName());
        System.out.println("slice-order=" + Exp4jValueTokenCaller.sliceOrder());
        failure("bad-number", () -> new NumberToken(new char[] {'x'}, 0, 1));
        failure("bounds", () -> new NumberToken(new char[] {'1'}, 1, 1));
        failure("null-array", () -> new NumberToken(null, 0, 0));
    }

    private static String bits(double number) {
        return Long.toHexString(Double.doubleToLongBits(number));
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=returned");
        } catch (RuntimeException error) {
            System.out.println(label + "=" + error.getClass().getName());
        }
    }
}
