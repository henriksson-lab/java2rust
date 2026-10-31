public class NumberReferenceRuntimeOracle {
    static class Mutable extends Number {
        int value = 7;
        int reads;
        boolean fail;
        int read() {
            reads++;
            if (fail) throw new IllegalStateException("numeric read");
            return value;
        }
        public int intValue() { return read(); }
        public long longValue() { return read(); }
        public float floatValue() { return read(); }
        public double doubleValue() { return read(); }
        public byte byteValue() { return (byte) (read() + 1); }
    }
    static void observe(Number value) {
        System.out.println(value.getClass().getName() + ":" + value.intValue() + ":" + value.longValue()
            + ":" + value.byteValue() + ":" + value.shortValue()
            + ":" + Float.floatToRawIntBits(value.floatValue())
            + ":" + Double.doubleToRawLongBits(value.doubleValue()) + ":" + value.hashCode());
    }
    @SuppressWarnings("removal")
    public static void main(String[] args) {
        Number[] values = {Byte.valueOf((byte) -7), Short.valueOf((short) 255), Integer.valueOf(65537),
            Long.valueOf(Long.MAX_VALUE), Float.valueOf(1.25f), Double.valueOf(-0.0), Double.valueOf(255.75)};
        for (Number value : values) observe(value);
        Long owner = Long.valueOf(17);
        Number left = owner, right = owner;
        System.out.println(left == right && left == Long.valueOf(17));
        System.out.println(new Long(17) != owner);
        System.out.println(Byte.valueOf((byte) -128) == Byte.valueOf((byte) -128));
        System.out.println(Short.valueOf((short) 127) == Short.valueOf((short) 127));
        System.out.println(Integer.valueOf(-128) == Integer.valueOf(-128));
        System.out.println(!owner.equals(Double.valueOf(17)));
        System.out.println(!Double.valueOf(-0.0).equals(Double.valueOf(0.0)));
        System.out.println(Double.valueOf(Double.NaN).equals(Double.valueOf(Double.longBitsToDouble(0x7ff0000000000001L))));
        Mutable original = new Mutable();
        Number view = original;
        original.value = 11;
        System.out.println(view.getClass() == Mutable.class && view == original);
        System.out.println(view.intValue() + ":" + view.byteValue() + ":" + view.shortValue() + ":" + view.doubleValue() + ":" + original.reads);
        java.util.function.Supplier<Number> escape = () -> view;
        Number later = escape.get();
        original.value = 13;
        System.out.println(later == view && later.longValue() == 13 && original.reads == 5);
        original.fail = true;
        boolean caught = false;
        try { later.floatValue(); } catch (IllegalStateException expected) { caught = true; }
        System.out.println(caught && original.reads == 6);
    }
}
