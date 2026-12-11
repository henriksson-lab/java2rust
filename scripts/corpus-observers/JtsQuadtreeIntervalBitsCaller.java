import org.locationtech.jts.index.quadtree.DoubleBits;

public final class JtsQuadtreeIntervalBitsCaller {
    public static int nullPeer() {
        return new DoubleBits(1.25).numCommonMantissaBits(null);
    }

    public static String maskedDisplay() {
        DoubleBits value = new DoubleBits(1.25);
        value.zeroLowerBits(52);
        return value.toString();
    }
}
