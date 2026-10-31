public class ArrayCompoundReadProbe {
    static int calls;
    static double touch() { calls++; return 2.0; }
    public static int run() {
        double[] p = new double[4];
        p[0] = 1;
        for (int n = 1; n < 4; n++) p[n] += 2 * p[n - 1];
        if (p[3] != 8) return 1;
        p[1] += (p[0] = 7);
        if (p[1] != 9 || p[0] != 7) return 2;
        calls = 0;
        try { p[5] += touch(); return 3; }
        catch (ArrayIndexOutOfBoundsException expected) { if (calls != 0) return 4; }
        p[2] += touch();
        if (p[2] != 6 || calls != 1) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
