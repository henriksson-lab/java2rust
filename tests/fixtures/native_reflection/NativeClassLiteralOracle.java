public class NativeClassLiteralOracle {
    public static void main(String[] args) {
        int result = NativeClassLiteralProbe.run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
