public class MostSpecificDefaultProbe {
    interface U { default long pick(long n) { return 10 + n; } }
    interface R extends U { }
    interface S extends U { default long pick(long n) { return 20 + n; } }
    static class Core implements R { }
    static class Leaf extends Core implements S { }
    static class OtherOrder extends Core implements R, S { }
    static class Explicit extends Core implements S {
        public long pick(long n) { return 30 + n; }
    }
    interface Generic<T> { default T echo(T value) { return value; } }
    interface GenericChild<T> extends Generic<T> {
        default T echo(T value) { return value; }
    }
    static class StringChild implements GenericChild<String> { }
    public static int run() {
        Leaf leaf = new Leaf();
        U view = leaf;
        if (leaf.pick(2) != 22 || view.pick(3) != 23) return 1;
        if (new Core().pick(2) != 12) return 2;
        if (new Explicit().pick(2) != 32) return 3;
        if (new OtherOrder().pick(2) != 22) return 4;
        if (!new StringChild().echo("hello").equals("hello")) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
