public final class JahmmRandomStaticCaller {
    private static final class Random {
        int nextInt(int bound) {
            return bound + 700;
        }
    }

    private static final java.util.Random STOCK = new java.util.Random(1);
    private static final int FIRST = STOCK.nextInt(16);

    public static String exercise() {
        Random source = new Random();
        java.util.Random alias = STOCK;
        return FIRST + "|" + alias.nextInt(37) + "|" + source.nextInt(16) + "|" + (alias == STOCK);
    }
}
