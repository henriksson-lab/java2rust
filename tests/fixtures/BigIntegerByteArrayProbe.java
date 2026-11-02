import java.math.BigInteger;
public class BigIntegerByteArrayProbe {
    static int trace;
    static boolean same(byte[] actual, byte[] expected) {
        if (actual.length != expected.length) return false;
        for (int i = 0; i < actual.length; i++) if (actual[i] != expected[i]) return false;
        return true;
    }
    static BigInteger receiver(BigInteger value) { trace = trace * 10 + 2; return value; }
    static int mark(int value) { trace = trace * 10 + value; return value; }
    static int take(int first, byte[] bytes, int last) { return bytes.length; }
    static byte[] output(BigInteger value) { return value.toByteArray(); }
    public static int run() {
        if (!same(new BigInteger("0").toByteArray(), new byte[] {0})) return 1;
        if (!same(new BigInteger("1").toByteArray(), new byte[] {1})) return 2;
        if (!same(new BigInteger("-1").toByteArray(), new byte[] {-1})) return 3;
        if (!same(new BigInteger("127").toByteArray(), new byte[] {127})) return 4;
        if (!same(new BigInteger("128").toByteArray(), new byte[] {0, -128})) return 5;
        if (!same(new BigInteger("129").toByteArray(), new byte[] {0, -127})) return 6;
        if (!same(new BigInteger("255").toByteArray(), new byte[] {0, -1})) return 7;
        if (!same(new BigInteger("256").toByteArray(), new byte[] {1, 0})) return 8;
        if (!same(new BigInteger("-127").toByteArray(), new byte[] {-127})) return 9;
        if (!same(new BigInteger("-128").toByteArray(), new byte[] {-128})) return 10;
        if (!same(new BigInteger("-129").toByteArray(), new byte[] {-1, 127})) return 11;
        if (!same(new BigInteger("-255").toByteArray(), new byte[] {-1, 1})) return 12;
        if (!same(new BigInteger("-256").toByteArray(), new byte[] {-1, 0})) return 13;
        if (!same(new BigInteger("32767").toByteArray(), new byte[] {127, -1})) return 14;
        if (!same(new BigInteger("32768").toByteArray(), new byte[] {0, -128, 0})) return 15;
        if (!same(new BigInteger("-32768").toByteArray(), new byte[] {-128, 0})) return 16;
        if (!same(new BigInteger("-32769").toByteArray(), new byte[] {-1, 127, -1})) return 17;
        if (!same(new BigInteger("18446744073709551616").toByteArray(), new byte[] {1, 0, 0, 0, 0, 0, 0, 0, 0})) return 18;
        if (!same(new BigInteger("-18446744073709551616").toByteArray(), new byte[] {-1, 0, 0, 0, 0, 0, 0, 0, 0})) return 19;
        if (!same(new BigInteger("170141183460469231731687303715884105727").toByteArray(), new byte[] {127, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1})) return 20;
        if (!same(new BigInteger("170141183460469231731687303715884105728").toByteArray(), new byte[] {0, -128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0})) return 21;
        if (!same(new BigInteger("-170141183460469231731687303715884105728").toByteArray(), new byte[] {-128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0})) return 22;
        if (!same(new BigInteger("-170141183460469231731687303715884105729").toByteArray(), new byte[] {-1, 127, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1})) return 23;
        BigInteger value = new BigInteger("128");
        byte[] first = value.toByteArray();
        byte[] second = value.toByteArray();
        byte[] alias = first;
        if (first == second || first != alias) return 24;
        alias[0] = 7;
        if (first[0] != 7 || second[0] != 0) return 25;
        if (!same(output(value), new byte[] {0, -128})) return 26;
        if (!same(value.toByteArray(), new byte[] {0, -128})) return 27;
        trace = 0;
        if (take(mark(1), receiver(value).toByteArray(), mark(3)) != 2 || trace != 123) return 28;
        trace = 0;
        try { take(mark(1), receiver(null).toByteArray(), mark(3)); return 29; }
        catch (NullPointerException expected) { if (trace != 12) return 30; }
        if (!same(value.toByteArray(), second)) return 31;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
