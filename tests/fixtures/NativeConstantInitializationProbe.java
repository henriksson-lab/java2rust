public class NativeConstantInitializationProbe {
    static class Tracker { static int events; static void mark(int value) { events = events * 10 + value; } }
    static class Values { static final int C = 7; static { Tracker.mark(1); } }
    static class Names {
        static final String NAME = make();
        static String make() { Tracker.mark(2); return "UTF-8"; }
    }
    static class Alias {
        static final int C = Values.C;
        static final String NAME = Names.NAME;
        static { Tracker.mark(3); }
    }
    static class Box { static final Integer VALUE = 7; static { Tracker.mark(4); } }
    static class Recursive {
        static final String VALUE = read();
        static String read() { return VALUE == null ? "ready" : "bad"; }
    }
    static class Unpaired { static final String VALUE = "\uD800"; static { Tracker.mark(5); } }
    static class Ternary {
        static final int C = true ? 7 : runtime();
        static int runtime() { Tracker.mark(6); return 8; }
        static { Tracker.mark(7); }
    }

    public static int run() {
        if (Alias.C != 7 || Tracker.events != 0) return 1;
        if (Unpaired.VALUE.length() != 1 || Unpaired.VALUE.charAt(0) != 0xd800
            || Unpaired.VALUE != "\uD800" || Tracker.events != 0) return 2;
        if (!Alias.NAME.equals("UTF-8") || Tracker.events != 23) return 3;
        if (Alias.NAME != Names.NAME || Tracker.events != 23) return 4;
        if (Box.VALUE.intValue() != 7 || Box.VALUE != Integer.valueOf(7) || Tracker.events != 234) return 5;
        if (!Recursive.VALUE.equals("ready") || Tracker.events != 234) return 6;
        if (Ternary.C != 7 || Tracker.events != 2347) return 7;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
