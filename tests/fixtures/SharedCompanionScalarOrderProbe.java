public class SharedCompanionScalarOrderProbe {
    interface Parent { int read(); int peek(); }
    interface Child extends Parent { }
    static class Value implements Child {
        int count;
        public int read() { return ++count; }
        public int peek() { return count; }
    }
    static class Receiver {
        int state;
        int scalar(int value) { record(4); ++entries; return value; }
        int pair(int first, int second) { record(4); ++entries; return first + second; }
        int ignore(Parent unused, int value) { record(4); ++entries; return value; }
        int use(Parent value, int extra) { record(4); ++entries; return value.read() + extra; }
        Parent echo(Parent value, int unused) { record(4); ++entries; return value; }
        int bump() { return ++state; }
        int constant(int unused) { record(4); return 17; }
    }
    static class Holder { Receiver receiver; }
    static Receiver saved;
    static Child stored;
    static Holder holder;
    static int events;
    static int entries;
    static void record(int digit) { events = events * 10 + digit; }
    static Receiver receiver(int mode) {
        record(1);
        if (mode == 2) throw new IllegalStateException("receiver");
        return mode == 1 ? null : saved;
    }
    static int scalar(int digit) { record(digit); return digit; }
    static int failScalar() { record(2); throw new IllegalArgumentException("argument"); }
    static Child child(boolean absent) { record(2); return absent ? null : stored; }
    static int clearScalar() { record(2); holder.receiver = null; return 2; }
    static int reenterScalar() { record(2); return saved.bump(); }
    static Holder nextHolder() { record(1); return holder; }
    public static int run() {
        Value value = new Value();
        stored = value;
        saved = new Receiver();
        holder = new Holder();
        holder.receiver = saved;
        Receiver alias = saved;
        events = 0;
        entries = 0;
        if (receiver(0).scalar(scalar(2)) != 2 || events != 124 || entries != 1) return 1;
        events = 0;
        boolean caught = false;
        try { receiver(1).scalar(scalar(2)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 12 || entries != 1) return 2;
        events = 0;
        caught = false;
        try { receiver(2).scalar(scalar(2)); }
        catch (IllegalStateException expected) { caught = true; }
        if (!caught || events != 1 || entries != 1) return 3;
        events = 0;
        caught = false;
        try { receiver(1).scalar(failScalar()); }
        catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || events != 12 || entries != 1) return 4;
        events = 0;
        if (nextHolder().receiver.scalar(clearScalar()) != 2 || events != 124) return 5;
        if (holder.receiver != null || entries != 2) return 6;
        holder.receiver = saved;
        events = 0;
        if (nextHolder().receiver.scalar(reenterScalar()) != 1 || events != 124) return 7;
        if (alias.state != 1 || entries != 3) return 8;
        events = 0;
        if (receiver(0).pair(scalar(2), scalar(3)) != 5 || events != 1234) return 9;
        events = 0;
        caught = false;
        try { receiver(1).pair(scalar(2), scalar(3)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 123 || entries != 4) return 10;
        events = 0;
        if (receiver(0).ignore((Parent)child(true), scalar(3)) != 3 || events != 1234) return 11;
        if (entries != 5 || value.count != 0) return 12;
        events = 0;
        caught = false;
        try { receiver(0).use((Parent)child(true), scalar(3)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 1234 || entries != 6 || value.count != 0) return 13;
        events = 0;
        Parent retained = receiver(0).echo((Parent)child(false), scalar(3));
        if (events != 1234 || entries != 7 || retained != value) return 14;
        stored = null;
        if (retained.read() != 1 || value.count != 1) return 15;
        events = 0;
        caught = false;
        try { Parent ignored = receiver(1).echo((Parent)child(true), scalar(3)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 123 || entries != 7) return 16;
        events = 0;
        caught = false;
        try { String ignored = String.valueOf(receiver(1).scalar(scalar(2))); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 12 || entries != 7) return 17;
        events = 0;
        String rendered = String.valueOf(receiver(0).scalar(scalar(2)));
        if (!rendered.equals("2") || events != 124 || entries != 8) return 18;
        events = 0;
        caught = false;
        try { receiver(1).constant(scalar(2)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 12) return 19;
        Integer boxed = null;
        events = 0;
        caught = false;
        try { receiver(0).pair((int)boxed, scalar(3)); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught || events != 1 || entries != 8) return 20;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
