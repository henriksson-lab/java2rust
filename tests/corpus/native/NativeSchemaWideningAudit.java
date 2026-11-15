import java.math.BigInteger;

class NativeSchemaWideningAudit {
    static int sink(BigInteger value) { return value.intValue(); }
    static int run() {
        return sink(BigInteger.valueOf(3))
            + sink(BigInteger.valueOf(3L))
            + sink(BigInteger.valueOf((byte) 3))
            + sink(BigInteger.valueOf('x'));
    }
    public static void main(String[] args) {
        if (run() != 129) throw new AssertionError("native factory widening");
        System.out.println(0);
    }
}
