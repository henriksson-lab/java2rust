import java.math.BigDecimal;
import java.math.RoundingMode;
public class MappedRoundingModeProbe {
    static int arguments;
    static int scale() { arguments++; return 1; }
    static double round(double x, int scale, RoundingMode mode) {
        return new BigDecimal(Double.toString(x)).setScale(scale, mode).doubleValue();
    }
    static double required(double x) { return round(x, 1, RoundingMode.HALF_UP); }
    static double nullable(RoundingMode mode) {
        return new BigDecimal("1.25").setScale(scale(), mode).doubleValue();
    }
    public static int run() {
        if (required(1.25) != 1.3) return 1;
        if (round(1.25, 1, RoundingMode.HALF_DOWN) != 1.2) return 2;
        if (nullable(RoundingMode.DOWN) != 1.2 || arguments != 1) return 3;
        try { nullable(null); return 4; } catch (NullPointerException expected) {}
        if (arguments != 2) return 5;
        try { round(1.25, 1, RoundingMode.UNNECESSARY); return 6; } catch (ArithmeticException expected) {}
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
