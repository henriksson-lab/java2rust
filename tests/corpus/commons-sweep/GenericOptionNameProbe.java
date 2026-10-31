class Option<T> {
    private T token;
    private int value;
    Option(T token, int value) { this.token = token; this.value = value; }
    int read() { return value; }
    void set(int value) { this.value = value; }
    Option<T> same() { return this; }
    int viaThis() { return read(); }
}
public class GenericOptionNameProbe {
    static int read(Option<Object> value) { return value == null ? -1 : value.read(); }
    public static int run() {
        Option<Object> value = new Option<Object>(new Object(), 7);
        Option<Object> alias = value.same();
        if (alias != value || read(null) != -1) return 1;
        value.set(value.read() + 1);
        if (read(value) != 8 || alias.viaThis() != 8) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
