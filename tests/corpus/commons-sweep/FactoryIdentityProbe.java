public class FactoryIdentityProbe {
    private static class Value {
        private final int number;
        private Value(int number) { this.number = number; }
        static Value create(int number) { return new Value(number); }
        Value withValue(int number) { return new Value(number); }
        int number() { return number; }
    }
    public static int run() {
        Value original = Value.create(3);
        Value separate = original.withValue(3);
        if (original == separate) return 1;
        if (!(original != separate)) return 2;
        if (Value.create(3) == Value.create(3)) return 3;
        if (!(Value.create(3) != Value.create(3))) return 4;
        if (original != original || !(original == original)) return 5;
        if (original == null || !(original != null)) return 6;
        if (original.number() != separate.number()) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
