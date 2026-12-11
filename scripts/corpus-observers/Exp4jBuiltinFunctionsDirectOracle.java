import net.objecthunter.exp4j.function.Function;
import net.objecthunter.exp4j.function.Functions;

public final class Exp4jBuiltinFunctionsDirectOracle {
    public static void main(String[] args) {
        call("sin", -0.0);
        call("cos", 0.0);
        call("tan", -0.0);
        call("cot", 0.0);
        call("cot", -0.0);
        call("cot", Double.NaN);
        call("asin", -0.0);
        call("acos", 1.0);
        call("atan", -0.0);
        call("sinh", -0.0);
        call("cosh", 0.0);
        call("tanh", -0.0);
        call("abs", -3.5);
        call("abs", -0.0);
        call("log", 1.0);
        call("log", 0.0);
        call("log", -1.0);
        call("log10", 100.0);
        call("log2", 2.0);
        call("log1p", -0.0);
        call("ceil", -0.25);
        call("floor", -0.25);
        call("sqrt", 81.0);
        call("sqrt", -1.0);
        call("cbrt", -8.0);
        call("pow", -2.0, 3.0);
        call("pow", -4.0, 0.5);
        call("exp", 0.0);
        call("expm1", -0.0);
        call("signum", -3.0);
        call("signum", 0.25);
        call("signum", -0.0);
        call("signum", Double.NaN);

        System.out.println("lookup=" + (Functions.getBuiltinFunction("sin") == Functions.getBuiltinFunction(new String("sin")))
                + "|" + (Functions.getBuiltinFunction("sin") != Functions.getBuiltinFunction("cos"))
                + "|" + (Functions.getBuiltinFunction("Sin") == null)
                + "|" + (Functions.getBuiltinFunction("unknown") == null));
        failure("apply-empty", () -> Functions.getBuiltinFunction("abs").apply());
        call("abs", -0.25, 99.0);

        for (String name : new String[] {null, "", "_", "x2", "2x", "x-y", "Delta", "\u0394\u0662",
                "\uD801\uDC00", "x y"}) {
            System.out.println("valid=" + String.valueOf(name) + "|" + Function.isValidFunctionName(name));
        }
        char[] allowed = Function.getAllowedFunctionCharacters();
        char[] second = Function.getAllowedFunctionCharacters();
        allowed[0] = '?';
        System.out.println("characters=" + allowed.length + "|" + (allowed != second) + "|" + second[0]
                + "|" + second[25] + "|" + second[26] + "|" + second[51] + "|" + second[52]);


    }

    private static void call(String name, double... values) {
        Function function = Functions.getBuiltinFunction(name);
        String label = name + "=" + function.getName() + "|" + function.getNumArguments() + "|";
        try {
            System.out.println(label + bits(function.apply(values)));
        } catch (ArithmeticException ex) {
            System.out.println(label + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=returned");
        } catch (RuntimeException ex) {
            String detail = ex instanceof IllegalArgumentException ? ex.getMessage() : "-";
            System.out.println(label + "=" + ex.getClass().getName() + "|" + detail);
        }
    }

    private static String bits(double number) {
        return Long.toHexString(Double.doubleToLongBits(number));
    }

}
