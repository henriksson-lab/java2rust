import java.util.function.DoubleSupplier;
import java.util.function.IntSupplier;

public class AnonymousCellCompoundProbe {
    static DoubleSupplier live;
    static boolean reenter;
    static boolean inside;
    static boolean throwing;
    static int rhsCalls;
    static int calls;

    static double rhs(double factor) {
        rhsCalls++;
        if (reenter && !inside) {
            inside = true;
            live.getAsDouble();
            inside = false;
        }
        if (throwing && !inside) {
            throw new IllegalStateException("rhs");
        }
        return factor;
    }

    static DoubleSupplier make(double seed, double factor) {
        return new DoubleSupplier() {
            private double result = seed;
            @Override public double getAsDouble() {
                calls++;
                result *= rhs(factor);
                return result;
            }
        };
    }

    static IntSupplier narrow() {
        return new IntSupplier() {
            private byte value = 120;
            @Override public int getAsInt() {
                value += 10;
                return value;
            }
        };
    }

    static void observe(String name, boolean ok) {
        if (!ok) throw new AssertionError(name);
        System.out.println(name + ":true");
    }

    public static void main(String[] args) {
        live = make(2, 3);
        DoubleSupplier alias = live;
        observe("alias", alias == live && alias.getAsDouble() == 6 && live.getAsDouble() == 18);
        DoubleSupplier other = make(2, 3);
        observe("independent", other != live && other.getAsDouble() == 6 && alias.getAsDouble() == 54);
        DoubleSupplier escaped = make(4, 2);
        observe("capture", escaped.getAsDouble() == 8 && escaped.getAsDouble() == 16);

        live = make(2, 3);
        reenter = true;
        rhsCalls = 0;
        calls = 0;
        observe("reentry", live.getAsDouble() == 6 && rhsCalls == 2 && calls == 2 && !inside);

        live = make(2, 3);
        throwing = true;
        rhsCalls = 0;
        calls = 0;
        boolean caught = false;
        try {
            live.getAsDouble();
        } catch (IllegalStateException expected) {
            caught = true;
        }
        throwing = false;
        reenter = false;
        observe("throw", caught && rhsCalls == 2 && calls == 2 && !inside && live.getAsDouble() == 18);
        observe("narrow", narrow().getAsInt() == -126);
    }
}
