import java.util.Optional;

public class NativeOptionalOrElseProbe {
    static class Value { int touches; int touch() { return ++touches; } }
    static class Holder {
        Optional<Value> option;
        Holder(Optional<Value> option) { this.option = option; }
        Value clear(Value value) { option = null; return value; }
    }
    static int arguments;
    static Value argument(Value value) { ++arguments; return value; }
    static Value fail() { ++arguments; throw new IllegalArgumentException("argument"); }
    static boolean required(Optional<Value> option) { return option.orElse(null) == null; }
    public static int run() {
        arguments = 0;
        Value value = new Value();
        Value fallback = new Value();
        Value nullable = null;
        Optional<Value> present = Optional.of(value);
        Optional<Value> empty = Optional.empty();
        if (present.orElse(nullable) != value || empty.orElse(nullable) != null) return 1;
        if (present.orElse(fallback) != value || empty.orElse(fallback) != fallback) return 2;
        if (present.orElse(argument(null)) != value || arguments != 1) return 3;
        if (empty.orElse(argument(null)) != null || arguments != 2) return 4;
        if (present.orElse(nullable).touch() != 1 || value.touches != 1) return 5;
        Optional<Value> absent = null;
        try { absent.orElse(argument(fallback)); return 6; }
        catch (NullPointerException expected) { }
        if (arguments != 3) return 7;
        try { absent.orElse(fail()); return 8; }
        catch (IllegalArgumentException expected) { }
        if (arguments != 4) return 9;
        Holder holder = new Holder(present);
        if (holder.option.orElse(holder.clear(null)) != value || holder.option != null) return 10;
        holder.option = empty;
        if (holder.option.isPresent() || holder.option.orElse(fallback) != fallback) return 11;
        if (!required(empty) || required(present)) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
