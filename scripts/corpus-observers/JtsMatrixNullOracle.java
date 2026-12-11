import java.util.Arrays;

public final class JtsMatrixNullOracle {
    public static void main(String[] args) {
        double[] right = {5};
        failure("missing-matrix", () -> JtsMatrixNullCaller.missingMatrix(right));
        System.out.println("right-after=" + Arrays.toString(right));

        double[][] rows = {{2}};
        failure("missing-right", () -> JtsMatrixNullCaller.missingRight(rows));
        System.out.println("rows-after=" + Arrays.deepToString(rows));

        failure("missing-both", JtsMatrixNullCaller::missingBoth);
    }

    private static void failure(String label, Runnable call) {
        try {
            call.run();
            System.out.println(label + "=returned");
        } catch (NullPointerException error) {
            System.out.println(label + "=" + error.getClass().getName() + "|" + error.getMessage());
        }
    }
}
