package p;
class Payload { int marker; }
abstract class BaseNum<U> extends java.lang.Number {
    final U payload;
    int value;
    int calls;
    BaseNum(U payload, int value) { this.payload = payload; this.value = value; }
    public int intValue() {
        calls++;
        if (value < 0) { throw new IllegalStateException("negative"); }
        return value;
    }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
}
class DefaultNum<U> extends BaseNum<U> {
    DefaultNum(U payload, int value) { super(payload, value); }
}
class OverrideNum<U> extends BaseNum<U> {
    OverrideNum(U payload, int value) { super(payload, value); }
    public byte byteValue() { return (byte)(intValue() + 10); }
    public short shortValue() { return (short)(intValue() + 20); }
}
public class SourceNumberAccessProbe {
    public static int run() {
        DefaultNum<Payload> first = new DefaultNum<Payload>(new Payload(), 5);
        Number plain = first;
        if (plain.intValue() != 5 || plain.longValue() != 5 || plain.floatValue() != 5 || plain.doubleValue() != 5) { return 1; }
        if (plain.byteValue() != 5 || plain.shortValue() != 5 || first.calls != 3) { return 2; }
        OverrideNum<Payload> second = new OverrideNum<Payload>(new Payload(), 7);
        Number overridden = second;
        if (overridden.byteValue() != 17 || overridden.shortValue() != 27 || second.calls != 2) { return 3; }
        first.value = -1;
        try { plain.intValue(); return 4; }
        catch (IllegalStateException expected) { if (first.calls != 4) { return 5; } }
        try { plain.byteValue(); return 6; }
        catch (IllegalStateException expected) { if (first.calls != 5) { return 7; } }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
