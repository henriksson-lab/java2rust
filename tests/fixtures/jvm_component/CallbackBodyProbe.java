public class CallbackBodyProbe {
    private int value = 7;
    private char[] units = {'a', 'b'};

    public CallbackBodyProbe(int value) { value++; this.value = value; }
    public int get() { return value; }
    public void set(int value) { this.value = value; }
    public char first() { return units[0]; }
    public void write(char unit) { units[0] = unit; }
    public char[] getUnits() { return units; }
    public int sum() {
        int total = value;
        for (char unit : units) { total += unit; }
        return total;
    }
    public int shift(int distance) {
        int result = value;
        result >>>= distance;
        return result;
    }
    public boolean truth() { value = value + 1; return true; }
    public boolean orLazy(boolean left, CallbackBodyProbe right) { return left || right.truth(); }
    public boolean andLazy(boolean left, CallbackBodyProbe right) { return left && right.truth(); }
    private static boolean mixed(char[] chars, char unit) { return chars[0] == unit; }
    public boolean classified(char unit) { return Character.isJavaIdentifierPart(unit) || mixed(units, unit); }
    public boolean guarded(char unit) { return Character.isJavaIdentifierPart(unit) && mixed(units, unit); }
    public String formatted(char first, char second) { return String.format("%s:%s", first, second); }
    public int parsedPlus(String input, int right) { return Integer.parseInt(input) + right; }
    public String label() { return "callback"; }
    public String maybe(boolean present) {
        if (present) { return label(); }
        return null;
    }
    public void check(boolean invalid) {
        if (invalid) { throw new IllegalArgumentException("invalid"); }
    }
}
