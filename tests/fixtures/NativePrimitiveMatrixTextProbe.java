import java.util.Arrays;

public final class NativePrimitiveMatrixTextProbe {
    private static String text(double[][] matrix) {
        if (matrix != null && matrix.length > 0) {
            double[] first = matrix[0];
            matrix[0] = first;
        }
        return Arrays.deepToString(matrix);
    }

    public static int run() {
        if (text(null) != "null") return 1;
        double[][] empty = new double[0][];
        String emptyText = text(empty);
        if (!emptyText.equals("[]") || emptyText == "[]" || emptyText == text(empty)) return 2;

        double[] row = new double[] {1.0, -0.0, 0.0, Double.NaN, Double.POSITIVE_INFINITY};
        double[][] matrix = new double[][] {row, null, new double[0], row};
        String jagged = text(matrix);
        if (!jagged.equals("[[1.0, -0.0, 0.0, NaN, Infinity], null, [], [1.0, -0.0, 0.0, NaN, Infinity]]")) return 3;
        if (jagged == text(matrix)) return 4;
        if (!Arrays.toString(row).equals("[1.0, -0.0, 0.0, NaN, Infinity]")) return 5;
        float[] floats = new float[] {1.0f, -0.0f, 0.0f, Float.NaN, Float.NEGATIVE_INFINITY};
        if (!Arrays.toString(floats).equals("[1.0, -0.0, 0.0, NaN, -Infinity]")) return 6;

        row[0] = 9.0;
        if (!text(matrix).equals("[[9.0, -0.0, 0.0, NaN, Infinity], null, [], [9.0, -0.0, 0.0, NaN, Infinity]]")) return 7;
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
