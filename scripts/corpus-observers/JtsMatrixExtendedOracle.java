import java.util.Arrays;
import org.locationtech.jts.math.Matrix;

public final class JtsMatrixExtendedOracle {
    public static void main(String[] args) {
        solve("scalar", new double[][] {{4}}, new double[] {10});
        solve("pivot", new double[][] {{0, 2}, {4, 1}}, new double[] {6, 11});
        solve("eliminate", new double[][] {{2, 1, 0}, {2, 5, 2}, {0, 4, 3}}, new double[] {5, 15, 11});
        solve("singular", new double[][] {{1, 2}, {2, 4}}, new double[] {3, 6});
        solve("signed-zero-pivot", new double[][] {{-0.0}}, new double[] {0.0});
        solve("wrong-rows", new double[][] {{1, 0}}, new double[] {1, 2});
        solve("wrong-columns", new double[][] {{1}, {0, 1}}, new double[] {1, 2});
        solve("empty", new double[][] {}, new double[] {});
        double[] row = new double[] {2, 1};
        double[][] alias = new double[][] {row, new double[] {1, 2}};
        solve("right-side-row-alias", alias, row);
        System.out.println("row-alias=" + (alias[0] == row) + "|" + Arrays.toString(row));
        double[] retained = new double[] {0, 2};
        double[][] pivot = new double[][] {retained, new double[] {4, 1}};
        solve("retained-pivot-row", pivot, new double[] {6, 11});
        System.out.println("row-identity=" + (pivot[0] == retained) + "|" + Arrays.toString(retained));
        aliasingCases();
        double[][] freshMatrix = {{2}};
        double[] freshRight = {4};
        double[] first = Matrix.solve(freshMatrix, freshRight);
        double[] second = Matrix.solve(freshMatrix, freshRight);
        first[0] = 42;
        System.out.println("fresh-result=" + (first != second) + "|" + (second != freshRight) + "|"
            + Arrays.toString(second) + "|" + Arrays.toString(freshRight));
    }

    private static void solve(String label, double[][] a, double[] b) {
        try {
            double[] solution = Matrix.solve(a, b);
            System.out.println(label + "=" + Arrays.toString(solution) + "|" + Arrays.deepToString(a)
                    + "|" + Arrays.toString(b) + "|" + (solution == b));
        } catch (RuntimeException ex) {
            String message = ex instanceof IllegalArgumentException ? ex.getMessage() : "-";
            System.out.println(label + "=" + ex.getClass().getName() + "|" + message);
        }
    }
    private static void aliasingCases() {
        double[] shared = {2, 1};
        double[][] sharedRows = {shared, shared};
        double[] right = {2, 3};
        double[] solved = Matrix.solve(sharedRows, right);
        System.out.println("shared-rows=" + Arrays.toString(solved) + "|" + (sharedRows[0] == sharedRows[1])
            + "|" + (sharedRows[0] == shared) + "|" + Arrays.toString(shared) + "|" + Arrays.toString(right));

        double[] raggedLeft = {0, 2};
        double[] raggedRight = {4};
        double[][] ragged = {raggedLeft, raggedRight};
        double[] raggedVector = {6, 11};
        failure("ragged-pivot", ragged, raggedVector);
        System.out.println("ragged-identity=" + (ragged[0] == raggedLeft) + "|" + (ragged[1] == raggedRight));

        double[][] missingRow = {new double[] {0, 2}, null};
        failure("missing-row", missingRow, new double[] {6, 11});
    }

    private static void failure(String label, double[][] rows, double[] vector) {
        try {
            Matrix.solve(rows, vector);
            System.out.println(label + "=returned");
        } catch (RuntimeException error) {
            System.out.println(label + "=" + error.getClass().getName() + "|" + Arrays.deepToString(rows)
                + "|" + Arrays.toString(vector));
        }
    }
}
