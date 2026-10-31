import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

public class NumericStorageProbe {
    static class Holder<T> {
        T value;
        Holder(T value) { this.value = value; }
        T get() { return value; }
    }
    private Long value;
    NumericStorageProbe(Long value) { this.value = value; }
    Long get() { return value; }
    void replace(Long value) { this.value = value; }
    static Byte boxByte(byte value) { return value; }
    static Short boxShort(short value) { return value; }
    static Integer boxInt(int value) { return value; }
    static Long boxLong(long value) { return value; }
    static Float boxFloat(float value) { return value; }
    static Double boxDouble(double value) { return value; }
    static byte readByte(Byte value) { return value; }
    static short readShort(Short value) { return value; }
    static int readInt(Integer value) { return value; }
    static long readLong(Long value) { return value; }
    static float readFloat(Float value) { return value; }
    static double readDouble(Double value) { return value; }
    public static int run() {
        Byte b = boxByte((byte)-7);
        Short s = boxShort((short)255);
        Integer i = boxInt(65537);
        Long l = boxLong(Long.MAX_VALUE);
        Float f = boxFloat(1.25f);
        Double d = boxDouble(-0.0);
        if (readByte(b) != -7 || readShort(s) != 255 || readInt(i) != 65537
            || readLong(l) != Long.MAX_VALUE || readFloat(f) != 1.25f
            || Double.doubleToRawLongBits(readDouble(d)) != Long.MIN_VALUE) return 1;
        if (b + s != 248 || i + l != Long.MIN_VALUE + 65536L || f + d != 1.25) return 2;
        Long owner = Long.valueOf(17);
        NumericStorageProbe holder = new NumericStorageProbe(owner);
        Long snapshot = holder.get();
        holder.replace(null);
        if (holder.get() != null || snapshot != owner) return 3;
        holder.replace(owner);
        Long[] slots = {owner, null};
        Long[] alias = slots;
        if (slots[0] != owner || slots[1] != null) return 4;
        alias[0] = null;
        if (slots[0] != null || holder.get() != owner) return 5;
        Holder<Long> generic = new Holder<Long>(owner);
        if (generic.get() != owner) return 6;
        List<Long> values = new ArrayList<Long>();
        values.add(owner);
        Supplier<Long> escape = () -> values.get(0);
        if (escape.get() != owner) return 7;
        Object object = boxLong(1000);
        Object other = boxLong(1000);
        if (!object.equals(other) || object.hashCode() != 1000 || object.getClass() != Long.class) return 8;
        Long absent = holder.get();
        holder.replace(null);
        if (readLong(absent) != 17) return 9;
        boolean caught = false;
        try { readLong(holder.get()); } catch (NullPointerException expected) { caught = true; }
        if (!caught) return 10;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
