class Option {
    private final int value;
    Option(int value) { this.value = value; }
    int read() { return value; }
    static Option make(int value) { return new Option(value); }
}
class MutableOptionValue {
    private int value;
    MutableOptionValue(int value) { this.value = value; }
    int read() { return value; }
    void increment() { value++; }
}
public class OptionNameProbe {
    static int readMutable(MutableOptionValue value) { return value == null ? -1 : value.read(); }
    static int length(int[] value) { return value == null ? -1 : value.length; }
    static int unchecked(Option value) { return value.read(); }
    static int read(Option value) { return value == null ? -1 : value.read(); }
    public static int run() {
        Option value = Option.make(7);
        if (read(value) != 7 || read(null) != -1) return 1;
        Option alias = value;
        if (alias != value || alias.read() != 7) return 2;
        MutableOptionValue mutable = new MutableOptionValue(5);
        mutable.increment();
        if (readMutable(mutable) != 6 || readMutable(null) != -1) return 3;
        if (length(new int[3]) != 3 || length(null) != -1) return 4;
        try { unchecked(null); return 5; }
        catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
