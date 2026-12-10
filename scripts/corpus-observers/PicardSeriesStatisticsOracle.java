import picard.util.SeriesStats;

public final class PicardSeriesStatisticsOracle {
    private static String bits(double value) {
        return Long.toHexString(Double.doubleToLongBits(value));
    }

    private static void state(String label, SeriesStats stats) {
        System.out.printf("%s=%d,%d|%s,%s,%s|%s,%s,%s|%s,%s,%s%n", label,
                stats.getCount(), stats.getUniq(), bits(stats.getLast()), bits(stats.getMin()),
                bits(stats.getMax()), bits(stats.getMean()), bits(stats.getMedian()), bits(stats.getStd()),
                bits(stats.getPercentile(0)), bits(stats.getPercentile(75)), bits(stats.getPercentile(100)));
    }

    public static void main(String[] args) {
        SeriesStats stats = new SeriesStats();
        state("empty", stats);
        stats.add(2);
        state("single", stats);
        for (double value : new double[] {2, 0, 2, 4, 4, 6, 8}) {
            stats.add(value);
        }
        state("weighted", stats);
        state("repeat", stats);
        SeriesStats zero = new SeriesStats();
        zero.add(-0.0);
        zero.add(0.0);
        zero.add(-0.0);
        state("signedZero", zero);
    }
}
