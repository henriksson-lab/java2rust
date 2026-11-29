import java.util.Arrays;
import java.util.function.IntUnaryOperator;
import org.apache.commons.statistics.ranking.NaturalRanking;

/** Public behavior of retained callbacks; production ranking stays untouched. */
public final class RankingRandomBoundaryOracle {
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    static void sharedState() {
        int[] calls = {0};
        int[] bounds = new int[6];
        IntUnaryOperator random = bound -> {
            int index = calls[0]++;
            bounds[index] = bound;
            return index < 2 ? 0 : bound - 1;
        };
        NaturalRanking first = new NaturalRanking(random);
        NaturalRanking second = new NaturalRanking(random);
        double[] input = {5, 5, 5};
        check(Arrays.equals(first.apply(input), new double[]{3, 1, 2}));
        check(Arrays.equals(second.apply(input), new double[]{1, 2, 3}));
        check(Arrays.equals(first.apply(input), new double[]{1, 2, 3}));
        check(calls[0] == 6);
        check(Arrays.equals(bounds, new int[]{3, 2, 3, 2, 3, 2}));
        check(Arrays.equals(input, new double[]{5, 5, 5}));
    }

    static void failureAndReuse() {
        int[] calls = {0};
        boolean[] fail = {true};
        IllegalStateException sentinel = new IllegalStateException("random callback");
        NaturalRanking ranking = new NaturalRanking(bound -> {
            calls[0]++;
            if (fail[0] && calls[0] == 2) throw sentinel;
            return 0;
        });
        double[] input = {5, 5, 5};
        boolean caught = false;
        try {
            ranking.apply(input);
        } catch (IllegalStateException error) {
            caught = error == sentinel;
        }
        check(caught && calls[0] == 2);
        check(Arrays.equals(input, new double[]{5, 5, 5}));
        fail[0] = false;
        check(Arrays.equals(ranking.apply(new double[]{7, 7}), new double[]{2, 1}));
        check(calls[0] == 3);
    }

    static void invocationBoundary() {
        int[] calls = {0};
        IllegalStateException sentinel = new IllegalStateException("unexpected random call");
        NaturalRanking ranking = new NaturalRanking(bound -> {
            calls[0]++;
            throw sentinel;
        });
        check(Arrays.equals(ranking.apply(new double[]{3, 1, 2}), new double[]{3, 1, 2}));
        check(ranking.apply(new double[]{}).length == 0);
        check(Arrays.equals(ranking.apply(new double[]{8}), new double[]{1}));
        boolean invalid = false;
        try {
            ranking.apply(new double[]{Double.NaN, 1});
        } catch (IllegalArgumentException expected) {
            invalid = true;
        }
        check(invalid && calls[0] == 0);
        boolean caught = false;
        try {
            ranking.apply(new double[]{4, 4});
        } catch (IllegalStateException error) {
            caught = error == sentinel;
        }
        check(caught && calls[0] == 1);
    }

    public static int run() {
        sharedState();
        failureAndReuse();
        invocationBoundary();
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
