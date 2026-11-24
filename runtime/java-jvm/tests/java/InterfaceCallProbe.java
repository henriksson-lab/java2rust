import java.util.Collections;
import java.util.List;

/** Original JVM data/dispatch fixture; no translated SOURCE algorithms. */
public final class InterfaceCallProbe {
    private static int initialized;
    private static int arguments;
    private static int recorded;
    private static final RuntimeException FAILURE = new IllegalStateException("retained");
    public static Object initialize() { initialized++; return new Object(); }
    public interface Contract {
        Object INITIALIZER = initialize();
        int number(int value);
        boolean yes(boolean value);
        char unit(char value);
        void record(int value);
        Object echo(Object value);
        String text(String value);
        Object[] array(Object... values);
        Object fail();
    }
    public interface DefaultContract {
        default int defaultValue() { return 31; }
    }
    public interface PrivateMethods {
        private int secret() { return 9; }
        static int staticValue() { return 10; }
    }
    interface Hidden { int number(int value); }
    public static final class Implementation implements Contract, DefaultContract {
        public int number(int value) { return value; }
        public boolean yes(boolean value) { return value; }
        public char unit(char value) { return value; }
        public void record(int value) { recorded = value; }
        public Object echo(Object value) { return value; }
        public String text(String value) { return value; }
        public Object[] array(Object... values) { return values; }
        public Object fail() { throw FAILURE; }
    }
    public static Object failure() { return FAILURE; }
    public static Object argument(Object value) { arguments++; return value; }
    public static int initialized() { return initialized; }
    public static int arguments() { return arguments; }
    public static int recorded() { return recorded; }
    public static List<?> emptyList() { return Collections.emptyList(); }
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) {
        Contract receiver = new Implementation();
        check(initialized == 0);
        check(receiver.number(Integer.MIN_VALUE) == Integer.MIN_VALUE);
        check(receiver.yes(true) && !receiver.yes(false));
        check(receiver.unit('\uffff') == '\uffff' && receiver.unit('\ud800') == '\ud800');
        receiver.record(73); check(recorded == 73);
        Object token = new Object();
        check(receiver.echo(token) == token && receiver.echo(null) == null);
        String text = "A\ud800B"; check(receiver.text(text) == text);
        Object[] retained = {token, text}; check(receiver.array(retained) == retained);
        Throwable caught = null;
        try { receiver.fail(); } catch (Throwable error) { caught = error; }
        check(caught == FAILURE);
        caught = null;
        try { ((Contract) null).echo(argument(token)); }
        catch (Throwable error) { caught = error; }
        check(caught instanceof NullPointerException && arguments == 1);
        check(((DefaultContract) receiver).defaultValue() == 31);
        check(emptyList().size() == 0 && initialized == 0);
        System.out.println("interface-mechanics=0");
    }
}
