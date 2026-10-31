public class ResultDischargeContractsProbe {
    static int events;
    static Builder saved;
    static class Builder {
        Builder alias;
        int value;
        Builder() { alias = this; }
        Builder set(int next) {
            record(4);
            if (next < 0) throw new IllegalArgumentException("set");
            value = next;
            return this;
        }
        Builder checked(boolean fail) {
            record(8);
            if (fail) throw new IllegalStateException("fresh");
            return this;
        }
        int build() { record(5); return value; }
    }
    static void record(int digit) { events = events * 10 + digit; }
    static int mark(int digit) { record(digit); return digit; }
    static Builder builder() { record(1); saved = new Builder(); return saved; }
    static final int READY = builder().set(mark(2)).set(mark(3)).checked(false).build();

    interface Field<T> { T add(T first, T second); }
    static class Value {
        int number;
        Value(int n) { number = n; }
    }
    static class AddField implements Field<Value> {
        AddField alias;
        AddField() { alias = this; }
        public Value add(Value first, Value second) {
            record(6);
            if (first == null) return null;
            if (second == null) throw new IllegalStateException("second");
            first.number += second.number;
            return first;
        }
    }
    static <T> T add(Field<T> field, T first, T second) {
        record(2);
        if (field == null) throw new IllegalArgumentException("field");
        return field.add(first, second);
    }
    static Object escaped(Field<Value> field, Value first, Value second) {
        return add(field, first, second);
    }
    static Field<Value> throwingField() { record(1); throw new IllegalArgumentException("producer"); }
    static Value throwingValue() { record(3); throw new IllegalArgumentException("value"); }
    static Value nextValue(int digit) { record(digit); return new Value(digit); }

    public static int run() {
        if (READY != 3 || events != 1243485) return 1;
        if (saved.alias != saved || saved.value != 3) return 2;
        Builder retained = saved;
        events = 0;
        if (builder().set(mark(2)).set(mark(3)).build() != 3 || events != 124345) return 3;
        if (retained == saved || retained.value != 3) return 4;
        events = 0;
        boolean caught = false;
        try { builder().set(-1).set(mark(3)).build(); }
        catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || events != 14 || saved.value != 0) return 5;
        events = 0;
        caught = false;
        try { builder().set(7).checked(true).build(); }
        catch (IllegalStateException expected) { caught = true; }
        if (!caught || events != 148 || saved.value != 7) return 6;

        Field<Value> field = new AddField();
        Value first = new Value(2);
        Value second = new Value(3);
        events = 0;
        Object result = escaped(field, first, second);
        if (result != first || first.number != 5 || events != 26) return 7;
        first.number = 9;
        if (((Value)result).number != 9) return 8;
        events = 0;
        if (escaped(field, null, second) != null || events != 26) return 9;
        events = 0;
        caught = false;
        try { escaped(field, first, null); }
        catch (IllegalStateException expected) { caught = true; }
        if (!caught || events != 26 || first.number != 9) return 10;
        events = 0;
        caught = false;
        try { escaped(null, first, second); }
        catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || events != 2 || first.number != 9) return 11;
        events = 0;
        caught = false;
        try { escaped(throwingField(), nextValue(3), nextValue(4)); }
        catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || events != 1) return 12;
        events = 0;
        caught = false;
        try { escaped(field, throwingValue(), nextValue(4)); }
        catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || events != 3) return 13;
        events = 0;
        Object again = escaped(field, first, second);
        if (again != result || first.number != 12 || events != 26) return 14;
        events = 0;
        if (saved.set(5).checked(false).build() != 5 || events != 485) return 15;
        if (READY != 3 || saved.alias != saved) return 16;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
