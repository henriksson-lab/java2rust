public class NativeReflectionFailuresOracle {
    public static void main(String[] args) throws Exception {
        int result = NativeReflectionFailuresProbe.run();
        System.out.println(result);
        if (result != 0) throw new AssertionError("reflection failure probe returned " + result);
    }
}
