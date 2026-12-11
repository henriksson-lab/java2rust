import org.locationtech.jts.math.Matrix;

public final class JtsMatrixNullCaller {
    public static double[] missingMatrix(double[] right) {
        return Matrix.solve((double[][]) null, right);
    }

    public static double[] missingRight(double[][] rows) {
        return Matrix.solve(rows, (double[]) null);
    }

    public static double[] missingBoth() {
        return Matrix.solve((double[][]) null, (double[]) null);
    }
}
