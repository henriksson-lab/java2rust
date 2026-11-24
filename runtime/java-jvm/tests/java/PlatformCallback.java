public class PlatformCallback {
    public static native Object invoke(int operation, Object receiver, Object[] slots);
    public PlatformCallback() {}
    public void drive() {
        String text = new String(new char[] {'A', '\ud800', 'B'});
        if (invoke(1, this, new Object[] {text}) != text) throw new AssertionError("callback method/constructor alias");
    }
}
