package net.objecthunter.exp4j.tokenizer;

public final class Exp4jValueTokenCaller {
    public static int tag(Token token) {
        return token.getType();
    }

    public static int numberTag(double value) {
        return tag(new NumberToken(value));
    }

    public static int variableTag(String name) {
        return tag(new VariableToken(name));
    }

    public static boolean nullName() {
        return new VariableToken(null).getName() == null;
    }

    public static String sliceOrder() {
        char[] input = {'x', '1', '2', 'y'};
        return String.valueOf(input, offset(input), count(input));
    }

    private static int offset(char[] input) {
        input[1] = '6';
        return 1;
    }

    private static int count(char[] input) {
        input[2] = '4';
        return input[1] == '6' ? 2 : 1;
    }
}
