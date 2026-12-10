import java.util.function.IntSupplier;
import org.broadinstitute.hellbender.utils.collections.SetSizeUtils;

public final class GatkCollectionSizingOracle {
    private static String observe(IntSupplier sizing) {
        try {
            return Integer.toString(sizing.getAsInt());
        } catch (IllegalArgumentException ex) {
            return ex.getMessage();
        }
    }

    public static void main(String[] args) {
        for (int size : SetSizeUtils.legalSizes) {
            System.out.println("table=" + size + "|" + observe(() -> SetSizeUtils.getLegalSizeAbove(size - 1L))
                    + "|" + observe(() -> SetSizeUtils.getLegalSizeAbove(size))
                    + "|" + observe(() -> SetSizeUtils.getLegalSizeBelow(size))
                    + "|" + observe(() -> SetSizeUtils.getLegalSizeBelow(size + 1L)));
        }
        for (long size : new long[] {-1, 0, 125, 250, 251, 252, 1000, 100000, Long.MAX_VALUE}) {
            for (double factor : new double[] {0.5, 0.75, 1.5}) {
                System.out.println("load=" + size + "," + factor
                        + "|" + observe(() -> SetSizeUtils.getLegalSizeAbove(size, factor))
                        + "|" + observe(() -> SetSizeUtils.getLegalSizeBelow(size, factor)));
            }
        }
        int original = SetSizeUtils.legalSizes[0];
        try {
            SetSizeUtils.legalSizes[0] = 257;
            System.out.println("arrayMutation=" + SetSizeUtils.getLegalSizeAbove(250)
                    + "|" + SetSizeUtils.getLegalSizeBelow(258));
        } finally {
            SetSizeUtils.legalSizes[0] = original;
        }
    }
}
