public final class JahmmRandomObjectCaller {
    private static long rounded(double value) {
        return Math.round(value * 1_000_000_000_000.0);
    }

    public static String exercise() {
        java.util.Random original = new java.util.Random(0);
        java.util.Random alias = original;
        int bounded = original.nextInt(1_073_741_825);
        long following = Double.doubleToRawLongBits(alias.nextDouble());

        original.setSeed(0);
        long first = rounded(alias.nextGaussian());
        long uniform = Double.doubleToRawLongBits(original.nextDouble());
        long cached = rounded(alias.nextGaussian());
        original.setSeed(0);
        long repeated = rounded(alias.nextGaussian());
        return bounded + "|" + following + "|" + first + "|" + uniform + "|" + cached + "|" + repeated;
    }
}
