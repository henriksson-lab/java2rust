public class NextDownShadowProbe {
    static class Math {
        static double nextDown(double value) { return value + 2.0; }
        static String nextDown(float value) { return "source overload"; }
    }
    public static int run() {
        if (!"source overload".equals(Math.nextDown(2.0f))) return 2;
        return Math.nextDown(5.0) == 7.0 ? 0 : 1;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
        if (NextDownPeerProbe.run() != 0) throw new AssertionError("peer Math binding");
    }
}
