import java.util.function.Supplier;
import java.util.function.ToIntBiFunction;
public class NestedSamDescriptorProbe {
    interface Base { int read(int offset); }
    interface Child extends Base { }
    static class Counter implements Child {
        int count;
        public int read(int offset) { return ++count + offset; }
    }
    static Supplier<ToIntBiFunction<Child, Integer>> escaped() { return () -> Base::read; }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        Supplier<ToIntBiFunction<Child, Integer>> factory = escaped();
        if (counter.count != 0) return 1;
        if (factory.get().applyAsInt(child, 5) != 6 || counter.count != 1) return 2;
        try { factory.get().applyAsInt(child, null); return 3; }
        catch (NullPointerException expected) { }
        if (counter.count != 1) return 4;
        if (factory.get().applyAsInt(child, 7) != 9 || counter.count != 2) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
