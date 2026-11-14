package p;

class FP64 extends Number {
    int value;
    FP64(int value) { this.value = value; }
    void bump() { value++; }
    public int intValue() { return value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
    public boolean equals(Object other) { return other == this; }
    public String toString() { return "FP64:" + value; }
}
class Fraction extends Number {
    final int value;
    Fraction(int value) { this.value = value; }
    public int intValue() { return value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
}
class Field<T> { T value; Field(T value) { this.value = value; } }

public class SourceFieldHeaderProbe {
    static FP64 mutable = new FP64(7);
    static Fraction immutable = new Fraction(11);
    static int calls;
    static FP64 mutableValue(boolean empty) { calls++; return empty ? null : mutable; }
    static Fraction immutableValue(boolean empty) { calls++; return empty ? null : immutable; }
    static <T> T identity(Field<T> field, T value) { return value; }
    static <T> boolean same(Field<T> field, T value) { return field.value == value; }
    static <T> boolean missing(Field<T> field, T value) { return value == null; }
    static <T> int requireNumber(Field<T> field, T value) { return ((Number) value).intValue(); }
    static p.FP64 canonical(p.FP64 value) { return value; }
    public static int run() {
        Field<FP64> mf = new Field<FP64>(mutable);
        Field<Fraction> im = new Field<Fraction>(immutable);
        if (!same(mf, mutableValue(false)) || !same(im, immutableValue(false))) return 1;
        if (calls != 2) return 2;
        if (!missing(mf, mutableValue(true)) || !missing(im, immutableValue(true))) return 3;
        if (calls != 4) return 4;
        FP64 alias = identity(mf, mutableValue(false));
        alias.bump();
        if (alias != mutable || mutable.intValue() != 8 || calls != 5) return 5;
        Fraction sameImmutable = identity(im, immutableValue(false));
        if (sameImmutable != immutable || calls != 6) return 6;
        Object erased = canonical(mutable);
        if (!mutable.equals(erased) || !"FP64:8".equals(erased.toString())) return 7;
        try { requireNumber(mf, mutableValue(true)); return 8; }
        catch (NullPointerException expected) { if (calls != 7) return 9; }
        try { requireNumber(im, immutableValue(true)); return 10; }
        catch (NullPointerException expected) { if (calls != 8) return 11; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
