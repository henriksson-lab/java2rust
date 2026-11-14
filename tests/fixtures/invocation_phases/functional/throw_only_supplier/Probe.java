public class Probe { static void f(java.util.function.Supplier<Integer> x) {} public static void main(String[] a) { f(() -> { throw new RuntimeException(); }); } }
