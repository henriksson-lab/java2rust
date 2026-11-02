
import java.math.BigInteger;
class BigIntegerSyncByteArrayProbe {
    static byte[] saved;
    static byte[] store(BigInteger value) { saved = value.toByteArray(); return saved; }
    static int run() {
        BigInteger value = new BigInteger("128");
        byte[] first = store(value);
        byte[] second = store(value);
        if (first == second || saved != second) return 1;
        first[0] = 7;
        if (second[0] != 0 || saved[0] != 0 || first[0] != 7) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
