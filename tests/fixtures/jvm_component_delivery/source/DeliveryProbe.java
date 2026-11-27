public class DeliveryProbe {
    public static final String TOKEN = DeliveryState.boot();
    public int value = initialize();
    public Object ref;
    public final Object kept;
    private int initialize() { DeliveryState.marks = DeliveryState.marks * 10 + 1; return 3; }
    public DeliveryProbe(Object input) {
        this.kept = input;
        this.ref = input;
        DeliveryState.marks = DeliveryState.marks * 10 + 2;
        this.value = this.value + 4;
    }
    public Object alias(Object next) { Object previous = ref; ref = next; return previous; }
    public int change(int delta) { value = value + delta; return value; }
    public String token() { return TOKEN; }
    public void fail(RuntimeException error) { ref = kept; throw error; }
}
