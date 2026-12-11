import org.locationtech.jts.index.quadtree.DoubleBits;
import org.locationtech.jts.index.quadtree.IntervalSize;

public final class JtsQuadtreeIntervalBitsOracle {
    public static void main(String[] args) {
        for (int exponent : new int[] {-1023, -1022, -3, 0, 17, 1023, 1024}) {
            try {
                double power = DoubleBits.powerOf2(exponent);
                System.out.println("power=" + exponent + "|" + bits(power) + "|" + DoubleBits.exponent(power));
            } catch (IllegalArgumentException ex) {
                System.out.println("power=" + exponent + "|" + ex.getClass().getName() + "|" + ex.getMessage());
            }
        }
        for (double value : new double[] {0.0, -0.0, Double.MIN_VALUE, -5.75, 3.125,
                Double.POSITIVE_INFINITY, Double.longBitsToDouble(0x7ff0000000000001L)}) {
            DoubleBits parsed = new DoubleBits(value);
            System.out.println("decode=" + bits(value) + "|" + parsed.biasedExponent() + "|"
                    + parsed.getExponent() + "|" + parsed.getBit(63) + "|" + bits(parsed.getDouble())
                    + "|" + bits(DoubleBits.truncateToPowerOfTwo(value)));
        }
        DoubleBits a = new DoubleBits(1.25);
        DoubleBits b = new DoubleBits(1.5);
        System.out.println("common=" + a.numCommonMantissaBits(b) + "|" + a.numCommonMantissaBits(a)
                + "|" + bits(DoubleBits.maximumCommonMantissa(1.25, 1.5))
                + "|" + bits(DoubleBits.maximumCommonMantissa(1.25, 2.5))
                + "|" + bits(DoubleBits.maximumCommonMantissa(-0.0, 2.5)));
        a.zeroLowerBits(52);
        a.zeroLowerBits(64);
        System.out.println("mask=" + bits(a.getDouble()) + "|" + a.getBit(52) + "|" + a.getBit(116));
        System.out.println("binary=" + DoubleBits.toBinaryString(-3.125));
        System.out.println("width=" + IntervalSize.isZeroWidth(1.0, 1.0)
                + "|" + IntervalSize.isZeroWidth(-0.0, 0.0)
                + "|" + IntervalSize.isZeroWidth(1.0, Math.nextUp(1.0))
                + "|" + IntervalSize.isZeroWidth(1.0, 1.0 + 0x1.0p-50)
                + "|" + IntervalSize.isZeroWidth(1.0, 1.0 + 0x1.0p-49)
                + "|" + IntervalSize.isZeroWidth(-1024.0, -1023.0));
    }

    private static String bits(double number) {
        return Long.toHexString(Double.doubleToLongBits(number));
    }
}
