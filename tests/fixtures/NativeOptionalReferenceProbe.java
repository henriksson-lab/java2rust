import java.util.NoSuchElementException;
import java.util.Optional;

public class NativeOptionalReferenceProbe {
    static class Value {
        final int id;
        int touches;
        Value(int id) { this.id = id; }
        int touch() { return ++touches; }
    }
    static class Holder {
        Optional<Value> option;
        int effects;
        Holder(Optional<Value> option) { this.option = option; }
        Value clear(Value fallback) {
            effects++;
            option = null;
            return fallback;
        }
        Value rebind(Optional<Value> replacement, Value fallback) {
            effects++;
            option = replacement;
            return fallback;
        }
    }
    static int arguments;
    static int receivers;
    static boolean wrapperPresent(Optional<Value> option) { return option.isPresent(); }
    static Value argument(Value value) { arguments++; return value; }
    static Optional<Value> throwingReceiver() {
        receivers++;
        throw new IllegalStateException("receiver");
    }
    static Value throwingArgument() {
        arguments++;
        throw new IllegalArgumentException("argument");
    }
    public static int run() {
        arguments = 0;
        receivers = 0;
        Value value = new Value(7);
        Value fallback = new Value(9);
        Optional<Value> empty = Optional.empty();
        Optional<Value> present = Optional.of(value);
        try { wrapperPresent(null); return 1; }
        catch (NullPointerException expected) { }
        if (wrapperPresent(empty) || !wrapperPresent(present)) return 2;
        try { empty.get(); return 3; }
        catch (NoSuchElementException expected) { }
        Optional<Value> absentReference = null;
        try { absentReference.get(); return 4; }
        catch (NullPointerException expected) { }
        if (present.get() != value || present.get().touch() != 1 || value.touches != 1) return 5;
        try { Optional.<Value>of(null); return 6; }
        catch (NullPointerException expected) { }
        if (present.orElse(argument(fallback)) != value || arguments != 1) return 7;
        if (empty.orElse(argument(fallback)) != fallback || arguments != 2) return 8;
        try { absentReference.orElse(argument(fallback)); return 9; }
        catch (NullPointerException expected) { }
        if (arguments != 3) return 10;

        Holder holder = new Holder(present);
        if (holder.option.orElse(holder.clear(fallback)) != value || holder.option != null || holder.effects != 1) return 11;
        holder.option = present;
        Optional<Value> replacement = Optional.of(fallback);
        if (holder.option.orElse(holder.rebind(replacement, fallback)) != value || holder.option != replacement || holder.effects != 2) return 12;
        if (holder.option.get() != fallback || value.touch() != 2 || value.touches != 2) return 13;
        holder.option = empty;
        if (holder.option.orElse(holder.clear(fallback)) != fallback || holder.option != null || holder.effects != 3) return 14;

        try { throwingReceiver().orElse(argument(fallback)); return 15; }
        catch (IllegalStateException expected) { }
        if (receivers != 1 || arguments != 3) return 16;
        try { absentReference.orElse(throwingArgument()); return 17; }
        catch (IllegalArgumentException expected) { }
        if (arguments != 4 || receivers != 1 || holder.effects != 3) return 18;
        holder.option = present;
        try { holder.option.orElse(throwingArgument()); return 19; }
        catch (IllegalArgumentException expected) { }
        if (arguments != 5 || holder.option != present || present.get() != value || value.touches != 2) return 20;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
