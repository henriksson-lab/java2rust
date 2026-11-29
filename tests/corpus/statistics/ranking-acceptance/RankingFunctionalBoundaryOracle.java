import java.util.Arrays;
import java.util.function.Function;
import java.util.function.UnaryOperator;
import org.apache.commons.statistics.ranking.*;
public class RankingFunctionalBoundaryOracle {
    static int events;
    static void check(boolean condition) { if (!condition) throw new AssertionError(); }
    public static int run() {
        RankingAlgorithm ranking = new NaturalRanking();
        UnaryOperator<double[]> unary = ranking;
        Function<double[], double[]> function = ranking;
        double[] input = {3, 1, 2};
        check(Arrays.equals(unary.apply(input), new double[]{3, 1, 2}));
        check(Arrays.equals(function.apply(input), ranking.apply(input)));
        Function<double[], double[]> before = values -> {
            events = events * 10 + 1;
            values[0] = 0;
            return values;
        };
        Function<double[], double[]> after = values -> {
            events = events * 10 + 2;
            values[0] += 10;
            return values;
        };
        Function<double[], double[]> directBefore = ranking.compose(before);
        check(Arrays.equals(directBefore.apply(new double[]{3, 1, 2}), new double[]{1, 2, 3}));
        Function<double[], double[]> directAfter = ranking.andThen(after);
        check(Arrays.equals(directAfter.apply(new double[]{3, 1, 2}), new double[]{13, 1, 2}));
        NaturalRanking concrete = new NaturalRanking();
        Function<double[], double[]> concreteBefore = concrete.compose(before);
        check(Arrays.equals(concreteBefore.apply(new double[]{3, 1, 2}), new double[]{1, 2, 3}));
        Function<double[], double[]> concreteAfter = concrete.andThen(after);
        check(Arrays.equals(concreteAfter.apply(new double[]{3, 1, 2}), new double[]{13, 1, 2}));
        check(events == 1212);
        events = 0;
        boolean directNullBefore = false;
        try { ranking.compose(null); } catch (NullPointerException expected) { directNullBefore = true; }
        boolean directNullAfter = false;
        try { ranking.andThen(null); } catch (NullPointerException expected) { directNullAfter = true; }
        boolean concreteNullBefore = false;
        try { concrete.compose(null); } catch (NullPointerException expected) { concreteNullBefore = true; }
        boolean concreteNullAfter = false;
        try { concrete.andThen(null); } catch (NullPointerException expected) { concreteNullAfter = true; }
        check(directNullBefore && directNullAfter && concreteNullBefore && concreteNullAfter && events == 0);
        Function<double[], double[]> composed = function.compose(before).andThen(after);
        double[] data = {3, 1, 2};
        check(Arrays.equals(composed.apply(data), new double[]{11, 2, 3}));
        check(events == 12 && data[0] == 0);
        boolean nullBefore = false;
        try { function.compose(null); } catch (NullPointerException expected) { nullBefore = true; }
        boolean nullAfter = false;
        try { function.andThen(null); } catch (NullPointerException expected) { nullAfter = true; }
        check(nullBefore && nullAfter && events == 12);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
