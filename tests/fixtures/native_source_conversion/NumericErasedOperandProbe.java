interface Producer<T,E extends Throwable> {
    T apply(java.lang.String text) throws E;
}
class NumericErasedOperandProbe {
    static int calls;
    static boolean integerOperand(Producer<Integer,RuntimeException> producer) {
        return producer.apply("integer") == 41;
    }
    static boolean byteOperand(Producer<Byte,RuntimeException> producer) {
        return producer.apply("byte") == 127;
    }
    static boolean shortOperand(Producer<Short,RuntimeException> producer) {
        return producer.apply("short") == -32768;
    }
    static int run() {
        calls = 0;
        Producer<Integer,RuntimeException> integers = text -> {
            calls++;
            return Integer.valueOf(41);
        };
        if (!integerOperand(integers) || calls != 1) return 1;
        Producer<Byte,RuntimeException> bytes = text -> {
            calls++;
            return Byte.valueOf((byte)127);
        };
        if (!byteOperand(bytes) || calls != 2) return 2;
        Producer<Short,RuntimeException> shorts = text -> {
            calls++;
            return Short.valueOf((short)-32768);
        };
        if (!shortOperand(shorts) || calls != 3) return 3;
        Producer<Integer,RuntimeException> absent = text -> {
            calls++;
            return null;
        };
        try {
            integerOperand(absent);
            return 4;
        } catch (NullPointerException expected) {
            if (calls != 4) return 5;
        }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
