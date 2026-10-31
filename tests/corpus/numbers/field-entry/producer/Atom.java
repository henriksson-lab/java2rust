package producer;
public final class Atom {
    public static final Atom ZERO = new Atom(0);
    public static final Atom ONE = new Atom(1);
    private final int value;
    private Atom(int value) { this.value = value; }
    public int read() { return value; }
}
