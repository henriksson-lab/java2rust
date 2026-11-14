public class Probe { static void f(Runnable x) {} public static void main(String[] a) { f(() -> { return 1; }); } }
