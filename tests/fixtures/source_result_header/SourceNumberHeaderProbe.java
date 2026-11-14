package p;

class MutableNumber extends Number {
    int value;
    static final MutableNumber ZERO = new MutableNumber(0);
    MutableNumber(int value) { this.value = value; }
    public int intValue() { return value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
    static MutableNumber make(int value) { return new MutableNumber(value); }
    static MutableNumber relay(int value) { return make(value); }
    static MutableNumber pass(MutableNumber value) { return value; }
    static MutableNumber relayPass(MutableNumber value) { return pass(value); }
    static MutableNumber zero() { return ZERO; }
    MutableNumber negate() { return make(-value); }
    MutableNumber abs() { if (value < 0) { return negate(); } return this; }
}

final class FrozenNumber extends Number {
    private final int value;
    static final FrozenNumber ZERO = new FrozenNumber(0);
    FrozenNumber(int value) { this.value = value; }
    public int intValue() { return value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
    static FrozenNumber make(int value) { return new FrozenNumber(value); }
    static FrozenNumber relay(int value) { return make(value); }
    static FrozenNumber pass(FrozenNumber value) { return value; }
    static FrozenNumber relayPass(FrozenNumber value) { return pass(value); }
    static FrozenNumber zero() { return ZERO; }
    FrozenNumber negate() { return make(-value); }
    FrozenNumber abs() { if (value < 0) { return negate(); } return this; }
}

class PlainHeader {
    int value;
    static final PlainHeader ZERO = new PlainHeader(0);
    PlainHeader(int value) { this.value = value; }
    static PlainHeader make(int value) { return new PlainHeader(value); }
    static PlainHeader relay(int value) { return make(value); }
    static PlainHeader pass(PlainHeader value) { return value; }
}

public class SourceNumberHeaderProbe {
    public static int run() {
        MutableNumber original = MutableNumber.relay(-7);
        MutableNumber positive = original.abs();
        MutableNumber alias = MutableNumber.relayPass(original);
        if (positive.intValue() != 7 || alias != original) { return 1; }
        alias.value = 9;
        if (original.intValue() != 9 || positive.intValue() != 7) { return 2; }
        FrozenNumber frozen = FrozenNumber.relay(-4);
        FrozenNumber frozenPositive = frozen.abs();
        if (FrozenNumber.relayPass(frozen) != frozen || frozenPositive.intValue() != 4) { return 3; }
        if (MutableNumber.zero() != MutableNumber.ZERO || FrozenNumber.zero() != FrozenNumber.ZERO) { return 4; }
        PlainHeader plain = PlainHeader.relay(12);
        if (PlainHeader.pass(plain) != plain || plain.value != 12) { return 5; }
        MutableNumber missing = MutableNumber.pass(null);
        if (missing != null) { return 6; }
        try { missing.intValue(); return 7; } catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) { throw new AssertionError(result); }
        System.out.println(result);
    }
}
