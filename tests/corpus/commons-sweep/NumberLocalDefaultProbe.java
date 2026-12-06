public class NumberLocalDefaultProbe {
    static final Number DEFAULT = Integer.valueOf(7);

    static class Mutable extends Number {
        int value;
        public int intValue() { return ++value; }
        public long longValue() { return value; }
        public float floatValue() { return value; }
        public double doubleValue() { return value; }
    }

    static class Holder {
        final Number value;
        Holder() { this.value = DEFAULT; }
        Holder(Number value) { this.value = value; }
        Number get() { return this.value; }
    }

    static Number forward(Holder holder) { return holder.get(); }

    public static int exercise() {
        Holder builtin = new Holder();
        Mutable original = new Mutable();
        Holder custom = new Holder(original);
        if (builtin.get() != DEFAULT) return -1;
        if (custom.get() != original) return -2;
        Number forwarded = forward(custom);
        Number alias = forwarded;
        original.value = 40;
        int first = alias.intValue();
        if (custom.get().intValue() != 42) return -3;
        Holder empty = new Holder(null);
        if (empty.get() != null) return -4;
        return builtin.get().intValue() + first + original.value;
    }
}
