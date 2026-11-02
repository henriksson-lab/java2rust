public class BoxedBooleanGuardProbe {
    Boolean flag;
    int calls;
    BoxedBooleanGuardProbe(Boolean flag) { this.flag = flag; }
    boolean off() { return flag != null && flag; }
    boolean on() { return flag == null || flag; }
    static boolean localOff(Boolean value) { return value != null && value; }
    static boolean localOn(Boolean value) { return value == null || value; }
    Boolean read() { calls++; return flag; }
    boolean callOff() { return flag != null && read(); }
    boolean callOn() { return flag == null || read(); }
    boolean required() { return flag; }
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    static void verify(Boolean flag, boolean off, boolean on, int calls) {
        BoxedBooleanGuardProbe probe = new BoxedBooleanGuardProbe(flag);
        check(probe.off() == off);
        check(probe.on() == on);
        check(localOff(flag) == off);
        check(localOn(flag) == on);
        check(probe.callOff() == off);
        check(probe.callOn() == on);
        check(probe.calls == calls);
    }
    public static void main(String[] args) {
        verify(null, false, true, 0);
        verify(false, false, false, 2);
        verify(true, true, true, 2);
        boolean failed = false;
        try { new BoxedBooleanGuardProbe(null).required(); }
        catch (NullPointerException expected) { failed = true; }
        check(failed);
        System.out.println(0);
    }
}
