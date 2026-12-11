public final class JtsQuadtreeIntervalBitsCallerOracle {
    public static void main(String[] args) {
        try {
            JtsQuadtreeIntervalBitsCaller.nullPeer();
            System.out.println("null-peer=returned");
        } catch (NullPointerException ex) {
            System.out.println("null-peer=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
        System.out.println("masked-display=" + JtsQuadtreeIntervalBitsCaller.maskedDisplay());
    }
}
