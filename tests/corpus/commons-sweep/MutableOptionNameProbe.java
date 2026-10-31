class Option {
    private int value;
    Option(int value) { this.value = value; }
    int read() { return value; }
    void set(int value) { this.value = value; }
    Option same() { return this; }
    Option sameViaThis() { return same(); }
    class View { Option outer() { return same(); } }
    View view() { return new View(); }
    static Option make(int value) { return new Option(value); }
}
public class MutableOptionNameProbe {
    static int read(Option value) { return value == null ? -1 : value.read(); }
    static void increment(Option value) { value.set(value.read() + 1); }
    static int unchecked(Option value) { return value.read(); }
    public static int run() {
        Option value = Option.make(7);
        Option alias = value.sameViaThis();
        Option.View view = value.view();
        if (view.outer() != value) return 4;
        if (alias != value || read(null) != -1) return 1;
        increment(alias);
        if (read(value) != 8 || read(alias) != 8) return 2;
        try { unchecked(null); return 3; }
        catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
