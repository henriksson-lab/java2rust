public class NextDownPeerProbe {
    public static int run() {
        return Double.doubleToRawLongBits(Math.nextDown(1.0)) == 4607182418800017407L ? 0 : 1;
    }
}
