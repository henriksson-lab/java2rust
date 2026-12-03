public class NativeSourceThrowableDisplayProbe {
    static int unrelatedCalls;
    static final class PlainFault extends Exception {
        PlainFault(String message) { super(message); }
        public String getMessage(int ignored) { unrelatedCalls++; return "wrong-overload"; }
        public String get_message() { unrelatedCalls++; return "wrong-Java-name"; }
        public String to_string() { unrelatedCalls++; return "ordinary-snake"; }
    }
    static class RootFault extends Exception {
        RootFault(String message) { super(message); }
    }
    static final class ChildFault extends RootFault {
        ChildFault(String message) { super(message); }
    }
    static final class OverrideFault extends Exception {
        int calls;
        OverrideFault() { super("ignored-base-message"); }
        public String toString() { calls++; return "override-" + calls; }
    }
    static final class PlainValue {
        public int hashCode() { return 29; }
        public String to_string() { throw new IllegalStateException("ordinary-snake-is-not-Object-display"); }
    }
    static int checkPlain(PlainFault value, String expected) {
        if (!expected.equals(value.toString())) return 1;
        Object erased = value;
        if (!expected.equals(erased.toString())) return 2;
        if (!expected.equals(String.valueOf(erased))) return 3;
        if (!expected.equals(new StringBuilder().append(erased).toString())) return 4;
        if (!expected.equals("" + erased)) return 5;
        if (erased != value) return 6;
        return 0;
    }
    public static int run() {
        String plainName = "NativeSourceThrowableDisplayProbe$PlainFault";
        if (checkPlain(new PlainFault(null), plainName) != 0) return 10;
        if (checkPlain(new PlainFault(""), plainName + ": ") != 0) return 11;
        if (checkPlain(new PlainFault("message"), plainName + ": message") != 0) return 12;
        String units = "\uD800x\uDC00";
        if (checkPlain(new PlainFault(units), plainName + ": " + units) != 0) return 13;
        if (unrelatedCalls != 0) return 14;
        if (!"ordinary-snake".equals(new PlainFault("ignored").to_string()) || unrelatedCalls != 1) return 15;

        ChildFault child = new ChildFault("child-message");
        RootFault parent = child;
        Object erasedChild = parent;
        String childText = "NativeSourceThrowableDisplayProbe$ChildFault: child-message";
        if (!childText.equals(child.toString()) || !childText.equals(parent.toString())) return 20;
        if (!childText.equals(erasedChild.toString()) || !childText.equals(String.valueOf(erasedChild))) return 21;
        if (child != parent || erasedChild != child) return 22;

        OverrideFault overridden = new OverrideFault();
        Object erasedOverride = overridden;
        if (!"override-1".equals(overridden.toString())) return 30;
        if (!"override-2".equals(erasedOverride.toString())) return 31;
        if (!"override-3".equals(String.valueOf(erasedOverride))) return 32;
        if (!"override-4".equals(new StringBuilder().append(erasedOverride).toString())) return 33;
        if (!"override-5".equals("" + erasedOverride)) return 34;
        if (overridden.calls != 5 || erasedOverride != overridden) return 35;
        Object ordinary = new PlainValue();
        if (!"NativeSourceThrowableDisplayProbe$PlainValue@1d".equals(ordinary.toString())) return 40;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
