public class NativeConstructorStorageOracle {
    public static void main(String[] args) throws Exception {
        int result = NativeConstructorStorageProbe.run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
