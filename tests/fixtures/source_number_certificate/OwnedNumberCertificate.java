package p;
// A real unrelated SOURCE shadow. Only the qualified JDK parent is numeric.
class Number { }
class Shadow extends Number { }
class Good extends java.lang.Number {
    int state = 3;
    public int intValue() { state++; return state; }
    public long longValue() { return state; }
    public float floatValue() { return state; }
    public double doubleValue() { return state; }
}
class Written extends java.lang.Number {
    int state = 4;
    public int intValue() { state++; return state; }
    public long longValue() { return state; }
    public float floatValue() { return state; }
    public double doubleValue() { return state; }
    public byte byteValue() { return 9; }
}
class Holder {
    static Good retained = new Good();
    static Written written = new Written();
    static java.lang.Number overridden() { return written; }
    static java.lang.Number number() { return retained; }
}
