package be.ac.ulg.montefiore.run.distributions;

public final class JahmmGaussianDistributionOracle {
    public static void main(String[] args) {
        GaussianDistribution unit = new GaussianDistribution();
        GaussianDistribution shifted = new GaussianDistribution(-1.5, 4.0);
        GaussianDistribution signed = new GaussianDistribution(-0.0, 0.25);
        System.out.println("parameters=" + unit.mean() + "|" + unit.variance() + "|"
                + shifted.mean() + "|" + shifted.variance() + "|"
                + Long.toHexString(Double.doubleToLongBits(signed.mean())) + "|" + signed.variance());
        row("unit-center", unit, 0.0);
        row("unit-one", unit, 1.0);
        row("unit-negative-one", unit, -1.0);
        row("shifted-center", shifted, -1.5);
        row("shifted-one-deviation", shifted, 0.5);
        row("shifted-two-deviations", shifted, -5.5);
        row("narrow", signed, 0.5);
        row("infinite-observation", unit, Double.POSITIVE_INFINITY);
        row("nan-observation", unit, Double.NaN);
        row("nan-variance", new GaussianDistribution(0.0, Double.NaN), 1.0);
        RandomDistribution asInterface = shifted;
        System.out.println("interface=" + scaled(asInterface.probability(-0.5)) + "|"
                + roundTrip(asInterface, -0.5) + "|" + Double.isFinite(asInterface.generate()));
        reject("zero-variance", 0.0);
        reject("negative-zero-variance", -0.0);
        reject("negative-variance", -0.5);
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

    private static void reject(String name, double variance) {
        try {
            new GaussianDistribution(3.0, variance);
            System.out.println(name + "=accepted");
        } catch (IllegalArgumentException ex) {
            System.out.println(name + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }
}
