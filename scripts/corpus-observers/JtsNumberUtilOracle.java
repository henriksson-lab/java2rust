import org.locationtech.jts.util.NumberUtil;

public final class JtsNumberUtilOracle {
    public static void main(String[] args) {
        row("same-finite", 5.0, 5.0, 0.0);
        row("within", 3.0, 3.125, 0.25);
        row("boundary", 3.0, 3.25, 0.25);
        row("outside", 3.0, 3.5, 0.25);
        row("reversed", 3.25, 3.0, 0.25);
        row("negative-tolerance", 3.0, 3.0, -0.5);
        row("negative-zero-tolerance", -0.0, 0.0, -0.0);
        row("nan-operand", Double.NaN, 0.0, Double.POSITIVE_INFINITY);
        row("nan-tolerance", 0.0, 0.0, Double.NaN);
        row("same-infinity", Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY, 0.5);
        row("unbounded-tolerance", Double.POSITIVE_INFINITY, 1.0, Double.POSITIVE_INFINITY);
        row("very-small", Double.MIN_VALUE, 0.0, Double.MIN_VALUE);
    }

    private static void row(String name, double a, double b, double tolerance) {
        System.out.println(name + "=" + NumberUtil.equalsWithTolerance(a, b, tolerance));
    }
}
