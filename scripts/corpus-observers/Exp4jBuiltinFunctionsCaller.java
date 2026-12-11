import net.objecthunter.exp4j.function.Function;
import net.objecthunter.exp4j.function.Functions;

public final class Exp4jBuiltinFunctionsCaller {
    public static Function difference(String name) {
        return new Difference(name);
    }

    public static Function differenceWithArity(String name, int arity) {
        return new Difference(name, arity);
    }

    public static Function differenceNull() {
        return differenceWithArity(null, 2);
    }

    public static Function lookupNull() {
        return Functions.getBuiltinFunction(null);
    }

    public static double applyEmpty(Function function) {
        return function.apply();
    }

    public static double applyNull(Function function) {
        return function.apply((double[]) null);
    }

    public static Function unary() {
        return new Function("unary") {
            @Override
            public double apply(double... values) {
                return values[0] * 2;
            }
        };
    }

    private static final class Difference extends Function {
        Difference(String name) {
            this(name, 2);
        }

        Difference(String name, int arity) {
            super(name, arity);
        }

        @Override
        public double apply(double... values) {
            return values[0] - values[1];
        }
    }
}
