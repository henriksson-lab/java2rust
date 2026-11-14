public class Probe { static int value; static void f(Runnable x) { x.run(); System.out.println(value); } public static void main(String[] a) { f(() -> value=9); } }
