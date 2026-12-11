import htsjdk.tribble.util.MathUtils.RunningStat;

public final class TribbleMathOracle {
    private static String bits(double number) {
        return Long.toHexString(Double.doubleToRawLongBits(number));
    }

    private static void row(String name, RunningStat stat) {
        System.out.println(name + "|" + stat.numDataValues() + "|" + bits(stat.mean())
            + "|" + bits(stat.variance()) + "|" + bits(stat.standardDeviation()));
    }

    public static void main(String[] args) {
        RunningStat stat = new RunningStat();
        row("empty", stat);
        stat.push(8);
        row("first", stat);
        stat.push(10);
        row("second", stat);
        stat.push(12);
        row("third", stat);

        RunningStat independent = new RunningStat();
        independent.push(-6);
        independent.push(-2);
        independent.push(2);
        row("independent", independent);

        stat.clear();
        row("cleared", stat);
        stat.push(-4);
        row("reused", stat);
        stat.push(4);
        row("reused-second", stat);
        row("independent-retained", independent);
    }
}
