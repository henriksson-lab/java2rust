import static java.lang.Math.*;

public final class MathStaticImportChecked {
    public static final class Trace {
        private int events;

        public int events() {
            return events;
        }

        public double base() {
            events = 10 * events + 1;
            return -3.0;
        }

        public int exponent() {
            events = 10 * events + 2;
            return 2;
        }
    }

    public static final class Shadow {
        private static double abs(double value) {
            return 10.0 + value;
        }

        public static double ownAbs(double value) {
            return abs(value);
        }
    }

    public static double power(Trace trace) {
        return pow(trace.base(), trace.exponent());
    }

    public static String powerWithTrace() {
        Trace trace = new Trace();
        return power(trace) + "|" + trace.events();
    }

    public static double nested() {
        return exp(log(1.0));
    }

    public static int intAbs(int value) {
        return abs(value);
    }

    public static long longAbs(long value) {
        return abs(value);
    }

    public static float floatAbs(float value) {
        return abs(value);
    }

    public static double doubleAbs(double value) {
        return abs(value);
    }
}
