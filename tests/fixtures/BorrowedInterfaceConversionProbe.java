interface BorrowedValue<T> {
    T value();
}
class BorrowedValueImpl implements BorrowedValue<String> {
    static final BorrowedValueImpl INSTANCE = new BorrowedValueImpl();
    public String value() { return "value"; }
    static BorrowedValueImpl get() { BorrowedInterfaceConversionProbe.trace = BorrowedInterfaceConversionProbe.trace * 10 + 1; return INSTANCE; }
    static BorrowedValueImpl absent() { BorrowedInterfaceConversionProbe.trace = BorrowedInterfaceConversionProbe.trace * 10 + 1; return null; }
}
class BorrowedInterfaceConversionProbe {
    static int trace;
    static int next() { trace = trace * 10 + 2; return 7; }
    static <T> T read(BorrowedValue<T> value, int ignored) { return value.value(); }
    static <T> boolean identical(BorrowedValue<T> a, BorrowedValue<T> b) { return a == b; }
    static <T> boolean missing(BorrowedValue<T> value, int ignored) { return value == null; }
    static int run() {
        trace = 0;
        if (!read(BorrowedValueImpl.get(), next()).equals("value") || trace != 12) return 1;
        BorrowedValue<String> alias = BorrowedValueImpl.INSTANCE;
        if (!identical(BorrowedValueImpl.get(), alias)) return 2;
        trace = 0;
        if (!missing(BorrowedValueImpl.absent(), next()) || trace != 12) return 3;
        trace = 0;
        try { read(BorrowedValueImpl.absent(), next()); return 4; }
        catch (NullPointerException expected) { if (trace != 12) return 5; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
