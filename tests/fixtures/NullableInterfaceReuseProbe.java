import java.util.function.Supplier;

interface ReuseParent<T> { T get(); }
interface ReuseChild<T> extends ReuseParent<T> { void set(T value); }
class ReuseValue implements ReuseChild<String> {
    String value = "before";
    public String get() { return value; }
    public void set(String next) { value = next; }
}
public class NullableInterfaceReuseProbe {
    static ReuseChild<String> make() { return new ReuseValue(); }
    static ReuseParent<String> upcast(ReuseChild<String> value) { return value; }
    static int run() {
        ReuseChild<String> child = make();
        ReuseParent<String> parent = child;
        ReuseParent<String> castParent = (ReuseParent<String>) child;
        Supplier<ReuseParent<String>> escaped = () -> child;
        Supplier<ReuseParent<String>> block = () -> { return child; };
        ReuseParent<String> captured = escaped.get();
        child.set("after");
        if (!parent.get().equals("after") || !castParent.get().equals("after")) return 1;
        if (!captured.get().equals("after") || !escaped.get().get().equals("after")) return 2;
        if (parent != child || castParent != child || captured != child) return 3;
        if (block.get() != child || block.get() != child) return 7;
        ReuseChild<String> absent = null;
        ReuseParent<String> missing = absent;
        Supplier<ReuseParent<String>> missingSupplier = () -> absent;
        if (missing != null || upcast(absent) != null) return 4;
        if (missingSupplier.get() != null || missingSupplier.get() != null) return 8;
        if (!upcast(make()).get().equals("before")) return 5;
        if (!child.get().equals("after")) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
