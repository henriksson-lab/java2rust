import java.util.Arrays;
import java.util.Optional;

public class BorrowedArrayFindFirstProbe {
    interface Read { int read(); }
    static class Value implements Read {
        int count;
        public int read() { return ++count; }
    }
    static Optional<Value> first(Value[] values) { return Arrays.stream(values).findFirst(); }
    static Optional<Read> firstRead(Read[] values) { return Arrays.stream(values).findFirst(); }
    static Optional<Optional<?>> firstOptional(Optional<?>[] values) {
        return Arrays.stream(values).findFirst();
    }
    public static int run() {
        Value value = new Value();
        Value[] empty = new Value[0];
        if (first(empty).isPresent()) return 1;
        Value[] values = new Value[]{ value };
        Optional<Value> found = first(values);
        if (!found.isPresent()) return 2;
        if (found.get() != value) return 3;
        if (found.get().read() != 1 || value.count != 1) return 4;
        values[0] = null;
        if (found.get() != value || found.get().read() != 2) return 5;
        boolean rejected = false;
        try { first(values); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 6;
        Optional<?> nativeEmpty = Optional.empty();
        Optional<?>[] nativeValues = new Optional<?>[]{nativeEmpty};
        Optional<Optional<?>> nativeFound = firstOptional(nativeValues);
        if (!nativeFound.isPresent() || nativeFound.get().isPresent()) return 7;
        nativeValues[0] = null;
        if (nativeFound.get().isPresent()) return 8;
        rejected = false;
        try { firstOptional(nativeValues); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 9;
        if (firstOptional(new Optional<?>[0]).isPresent()) return 10;
        Read reader = value;
        Read[] readers = new Read[]{reader};
        Optional<Read> sourceFound = firstRead(readers);
        if (!sourceFound.isPresent()) return 11;
        if (sourceFound.get() != reader) return 12;
        if (sourceFound.get().read() != 3 || value.count != 3) return 13;
        readers[0] = null;
        reader = null;
        if (sourceFound.get().read() != 4 || value.count != 4) return 14;
        rejected = false;
        try { firstRead(readers); }
        catch (NullPointerException ex) { rejected = true; }
        if (!rejected) return 15;
        if (firstRead(new Read[0]).isPresent()) return 16;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
