public class NativeProcessClockOracle {
    public static void main(String[] args) {
        int result = NativeProcessClockProbe.run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
