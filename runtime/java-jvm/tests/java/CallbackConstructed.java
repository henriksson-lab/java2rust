// Verifier-legal constructor scaffold: Rust supplies initializer/body/RHS;
// the JVM executes the immediate declaring final putfield.
public class CallbackConstructed {
    public int count;
    public final String name;
    public CallbackConstructed() { this(new String(new char[] {'A', '\ud800', 'B'})); }
    public CallbackConstructed(String input) {
        super();
        CallbackProbe.invoke(10, this, new Object[] {input});
        this.name = (String) CallbackProbe.invoke(11, this, new Object[] {input});
        CallbackProbe.invoke(12, this, new Object[] {input});
    }
}
