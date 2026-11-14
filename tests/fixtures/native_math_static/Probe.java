package p;
import java.util.function.DoubleUnaryOperator;
public class Probe {
    static double invoke(double x, DoubleUnaryOperator op) { return op.applyAsDouble(x); }
    static double floor(double x) { return invoke(x, Math::floor); }
    static double ceil(double x) { return invoke(x, java.lang.Math::ceil); }
    public static void main(String[] args) {
        double[] inputs = {-0.0, 0.0, -0.25, 0.25, -1.0, 1.0, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY};
        for (double x : inputs) {
            System.out.println(Double.doubleToRawLongBits(Math.floor(x)) + ":" + Double.doubleToRawLongBits(floor(x)) + ":" + Double.doubleToRawLongBits(Math.ceil(x)) + ":" + Double.doubleToRawLongBits(ceil(x)));
        }
    }
}
