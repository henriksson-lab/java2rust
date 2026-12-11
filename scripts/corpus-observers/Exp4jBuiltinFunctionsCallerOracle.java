import net.objecthunter.exp4j.function.Function;
import net.objecthunter.exp4j.function.Functions;

public final class Exp4jBuiltinFunctionsCallerOracle {
    public static void main(String[] args) {
        failure("lookup-null", Exp4jBuiltinFunctionsCaller::lookupNull);
        Function abs = Functions.getBuiltinFunction("abs");
        failure("apply-empty", () -> Exp4jBuiltinFunctionsCaller.applyEmpty(abs));
        failure("apply-null-array", () -> Exp4jBuiltinFunctionsCaller.applyNull(abs));

        Function callback = Exp4jBuiltinFunctionsCaller.difference(new String("_difference"));
        print("callback", callback, callback.apply(4.0, 1.25));
        Function unary = Exp4jBuiltinFunctionsCaller.unary();
        print("default-arity", unary, unary.apply(1.25));

        failure("negative-arity", () -> Exp4jBuiltinFunctionsCaller.differenceWithArity("bad-name", -1));
        failure("invalid-name", () -> Exp4jBuiltinFunctionsCaller.differenceWithArity("bad-name", 2));
        failure("null-name", Exp4jBuiltinFunctionsCaller::differenceNull);
    }

    private static void print(String label, Function function, double value) {
        System.out.println(label + "=" + function.getName() + "|" + function.getNumArguments()
            + "|" + Long.toHexString(Double.doubleToLongBits(value)));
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
}
