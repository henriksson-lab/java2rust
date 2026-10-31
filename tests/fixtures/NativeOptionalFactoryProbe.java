import java.util.Optional;
import java.util.OptionalInt;
import java.util.ArrayList;

public class NativeOptionalFactoryProbe {
    static class Value { int count; }
    static Optional<Value> nullable(boolean absent) {
        return absent ? null : Optional.empty();
    }
    public static int run() {
        Optional<Value> empty = Optional.empty();
        Optional<Optional<Value>> nested = Optional.of(empty);
        if (!nested.isPresent()) return 1;
        if (nested.get().isPresent()) return 2;
        Optional<Optional<Value>> nullableEmpty = Optional.ofNullable(empty);
        if (!nullableEmpty.isPresent()) return 3;
        if (nullableEmpty.get().isPresent()) return 4;
        Optional<Value> missing = null;
        if (Optional.ofNullable(missing).isPresent()) return 5;
        boolean rejected = false;
        try { Optional.of(missing); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 6;
        if (java.util.Objects.requireNonNull(empty).isPresent()) return 7;
        rejected = false;
        try { java.util.Objects.requireNonNull(missing); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 8;
        Value value = new Value();
        value.count = 12;
        Optional<Value> present = Optional.of(value);
        if (present.get() != value) return 9;
        present.get().count++;
        if (value.count != 13) return 10;
        if (Optional.of(nullable(false)).get().isPresent()) return 11;
        if (OptionalInt.of(7).getAsInt() != 7) return 12;
        if (OptionalInt.empty().isPresent()) return 13;
        ArrayList<Optional<Value>> values = new ArrayList<>();
        if (values.stream().findFirst().isPresent()) return 14;
        values.add(empty);
        if (values.stream().findFirst().get().isPresent()) return 15;
        values.clear();
        values.add(null);
        rejected = false;
        try { values.stream().findFirst(); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 16;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
