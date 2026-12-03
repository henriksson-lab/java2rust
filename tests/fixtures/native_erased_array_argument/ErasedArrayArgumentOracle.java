public final class ErasedArrayArgumentOracle {
    public static void main(String[] args) {
        int result = ErasedArrayArgumentProbe.run();
        if (result != 0) { throw new AssertionError(result); }
        System.out.println(result);
    }
}
