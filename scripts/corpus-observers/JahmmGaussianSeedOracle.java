package be.ac.ulg.montefiore.run.distributions;

import java.lang.reflect.Field;
import java.util.Random;

public final class JahmmGaussianSeedOracle {
    private static long sample(GaussianDistribution distribution) {
        return Math.round(distribution.generate() * 1_000_000_000_000.0);
    }

    private static String nextDoubleBits(Random random) {
        return Long.toUnsignedString(Double.doubleToRawLongBits(random.nextDouble()), 16);
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        GaussianDistribution unit = new GaussianDistribution();
        GaussianDistribution shifted = new GaussianDistribution(-1.5, 4.0);
        Field field = GaussianDistribution.class.getDeclaredField("randomGenerator");
        field.setAccessible(true);
        Random generator = (Random) field.get(null);
        for (long seed : new long[] {0, 1, -1, 123456789}) {
            generator.setSeed(seed);
            System.out.println("pair|" + seed + "|" + sample(unit) + "|"
                    + sample(shifted) + "|" + nextDoubleBits(generator));
            generator.setSeed(seed);
            long first = sample(unit);
            String uniform = nextDoubleBits(generator);
            long second = sample(shifted);
            System.out.println("cached|" + seed + "|" + first + "|" + uniform + "|" + second);
            generator.setSeed(seed);
            long before = sample(unit);
            generator.setSeed(seed);
            long reset = sample(unit);
            System.out.println("reseed|" + seed + "|" + before + "|" + reset);
        }
    }
}
