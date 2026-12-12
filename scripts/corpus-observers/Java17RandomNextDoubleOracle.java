import java.util.Random;

public final class Java17RandomNextDoubleOracle {
    public static void main(String[] args) {
        for (long seed : new long[]{0L, 1L, -1L, Long.MIN_VALUE, Long.MAX_VALUE}) {
            Random random = new Random(seed);
            for (int draw = 0; draw < 8; draw++) {
                long bits = Double.doubleToRawLongBits(random.nextDouble());
                System.out.println(seed + "|" + draw + "|" + Long.toHexString(bits));
            }
        }
    }
}
