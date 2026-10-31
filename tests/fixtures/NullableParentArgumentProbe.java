public class NullableParentArgumentProbe {
    interface Base { int read(); }
    interface Child extends Base { }
    static class Counter implements Child {
        int count;
        public int read() { return ++count; }
    }
    static int invoke(Base value) { return value == null ? -1 : value.read(); }
    static Base retain(Child value) { return value; }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        if (invoke(child) != 1 || counter.count != 1) return 1;
        child = null;
        if (invoke(child) != -1 || counter.count != 1) return 2;
        if (retain(child) != null || counter.count != 1) return 3;
        child = counter;
        Base retained = retain(child);
        child = null;
        if (retained.read() != 2 || counter.count != 2) return 4;
        if (invoke(retained) != 3 || counter.count != 3) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
