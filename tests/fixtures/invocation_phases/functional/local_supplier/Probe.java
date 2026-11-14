public class Probe { static void f(java.util.function.Supplier<Integer> x) { System.out.println(x.get()); } public static void main(String[] a) { f(() -> { int value=17; return value; }); } }
