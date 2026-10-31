import java.util.function.Supplier;

public class NumberValueProbe {
    private Number value;
    NumberValueProbe(Number value) { this.value = value; }
    Number get() { return value; }
    void replace(Number value) { this.value = value; }
    static Number retain(Number value) { return value; }
    static SourceNumberProviderProbe.Mutable optional(boolean present, SourceNumberProviderProbe.Mutable owner) {
        return present ? owner : null;
    }
    static Supplier<Number> escape(SourceNumberProviderProbe.Mutable owner) { return () -> owner; }
    public static int run() {
        SourceNumberProviderProbe.Mutable owner = SourceNumberProviderProbe.make(7);
        Number left = retain(owner);
        Number right = left;
        if (left != right || left != owner || retain(left) != owner) return 1;
        Number cast = (Number) owner;
        Number nullCast = (Number) optional(false, owner);
        if (cast != left || nullCast != null) return 10;
        NumberValueProbe holder = new NumberValueProbe(left);
        Number snapshot = holder.get();
        holder.replace(null);
        if (holder.get() != null || snapshot != left) return 2;
        holder.replace(snapshot);
        SourceNumberProviderProbe.assign(owner, 11);
        if (holder.get().getClass() != SourceNumberProviderProbe.Mutable.class) return 3;
        if (left.intValue() != 11 || left.longValue() != 11 || left.floatValue() != 11.0f
            || left.doubleValue() != 11.0 || left.byteValue() != 12 || left.shortValue() != 11) return 4;
        if (SourceNumberProviderProbe.reads(owner) != 6) return 5;
        Supplier<Number> escaped = escape(owner);
        Number later = escaped.get();
        SourceNumberProviderProbe.assign(owner, 13);
        if (later != left || later.longValue() != 13) return 6;
        SourceNumberProviderProbe.reenter(owner);
        if (later.byteValue() != 14 || SourceNumberProviderProbe.reads(owner) != 9) return 7;
        SourceNumberProviderProbe.fail(owner);
        boolean caught = false;
        try { later.shortValue(); } catch (IllegalStateException expected) { caught = true; }
        if (!caught || SourceNumberProviderProbe.reads(owner) != 10) return 8;
        Number absent = retain(null);
        caught = false;
        try { absent.intValue(); } catch (NullPointerException expected) { caught = true; }
        if (!caught || SourceNumberProviderProbe.reads(owner) != 10) return 9;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
