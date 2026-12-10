import htsjdk.samtools.util.Histogram;
import java.util.Comparator;
import java.util.function.DoubleSupplier;

public final class HtsjdkHistogramOracle {
    private static String bits(double value) {
        return Long.toHexString(Double.doubleToLongBits(value));
    }

    private static void query(String label, DoubleSupplier supplier) {
        try {
            System.out.println(label + "=" + bits(supplier.getAsDouble()));
        } catch (IllegalArgumentException | IllegalStateException | UnsupportedOperationException ex) {
            System.out.println(label + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        Histogram<Integer> histogram = new Histogram<>("coordinate", "n");
        query("emptyPercentile", () -> histogram.getPercentile(0.5));
        histogram.prefillBins(1, 2, 3, 5);
        histogram.increment(1, 2);
        histogram.increment(2, 4);
        histogram.increment(3, 2);
        histogram.increment(5, 1);
        System.out.println("labels=" + histogram.getBinLabel() + "|" + histogram.getValueLabel());
        System.out.println("bins=" + histogram.keySet() + "|" + histogram.get(2).getValue());
        query("count", histogram::getCount);
        query("sum", histogram::getSum);
        query("mean", histogram::getMean);
        query("deviation", histogram::getStandardDeviation);
        query("median", histogram::getMedian);
        query("percentile", () -> histogram.getPercentile(0.75));
        query("probability", () -> histogram.getCumulativeProbability(2));
        query("percentileZero", () -> histogram.getPercentile(0));
        query("percentileOne", () -> histogram.getPercentile(1));

        Histogram<Integer> copy = new Histogram<>(histogram);
        System.out.println("copy=" + (copy.get(2) == histogram.get(2)) + "|" + copy.equals(histogram));
        copy.increment(2);
        copy.increment(8);
        System.out.println("mutation=" + histogram.get(2).getValue() + "|" + histogram.containsKey(8));
        copy.trimByWidth(3);
        System.out.println("width=" + copy.keySet() + "|" + histogram.keySet());
        histogram.trimByTailLimit(2);
        System.out.println("tail=" + histogram.keySet());
        histogram.increment(1, -3);
        query("negative", () -> histogram.getPercentile(0.5));

        Comparator<String> reverse = Comparator.reverseOrder();
        Histogram<String> words = new Histogram<>(reverse);
        words.increment("alpha", 1);
        words.increment("beta", 2);
        System.out.println("comparator=" + (words.comparator() == reverse) + "|" + words.keySet()
                + "|" + words.get("beta").getValue());
        query("nonnumeric", words::getMean);
    }
}
