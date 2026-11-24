package fixture;
public class Constructors {
    private int initialized = initialize();
    private final String key;
    private final Object tail;
    private int after;
    public Constructors(String key) { this(key, null); }
    public Constructors(String key, Object tail) {
        after = 3;
        this.key = key;
        after = 4;
        this.tail = tail;
        after = 5;
    }
    private static int initialize() { return 7; }
}
class MessageException extends Exception {
    MessageException(String message) { super(message); }
    MessageException(java.util.List<String> messages) { super(createMessage(messages)); }
    private static String createMessage(java.util.List<String> values) { return values.toString(); }
}
