package be.ac.ulg.montefiore.run.distributions;

public final class JahmmExponentialDistributionOracle {
    public static void main(String[] args) {
        ExponentialDistribution unit = new ExponentialDistribution(1.0);
        ExponentialDistribution half = new ExponentialDistribution(0.5);
        ExponentialDistribution twice = new ExponentialDistribution(2.0);
        System.out.println("rates=" + unit.rate() + "|" + half.rate() + "|" + twice.rate());
        row("unit-origin", unit, 0.0);
        row("half-origin", half, -0.0);
        row("twice-origin", twice, 0.0);
        row("unit-positive", unit, 0.5);
        row("half-positive", half, 1.0);
        row("twice-positive", twice, 1.5);
        row("negative-unclamped", twice, -0.5);
        row("positive-infinity", unit, Double.POSITIVE_INFINITY);
        row("nan-input", unit, Double.NaN);
        row("nan-rate", new ExponentialDistribution(Double.NaN), 1.0);
        RandomDistribution asInterface = twice;
        System.out.println("interface=" + scaled(asInterface.probability(0.5)) + "|"
                + roundTrip(asInterface, 0.5) + "|" + (asInterface.generate() >= 0.0));
        reject("zero", 0.0);
        reject("negative-zero", -0.0);
        reject("negative", -1.0);
    }

    private static void row(String name, RandomDistribution distribution, double input) {
        System.out.println(name + "=" + scaled(distribution.probability(input)) + "|"
                + scaled(distribution.logProbability(input)));
    }

    private static boolean roundTrip(RandomDistribution distribution, double input) {
        return Math.abs(Math.log(distribution.probability(input)) - distribution.logProbability(input)) < 1.0e-12;
    }

    private static String scaled(double value) {
        if (Double.isNaN(value)) return "nan";
        if (value == Double.POSITIVE_INFINITY) return "+inf";
        if (value == Double.NEGATIVE_INFINITY) return "-inf";
        return Long.toString(Math.round(value * 1_000_000_000_000.0));
    }

    private static void reject(String name, double rate) {
        try {
            new ExponentialDistribution(rate);
            System.out.println(name + "=accepted");
        } catch (IllegalArgumentException ex) {
            System.out.println(name + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }
}
