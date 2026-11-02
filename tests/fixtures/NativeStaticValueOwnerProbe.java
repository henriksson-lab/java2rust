public class NativeStaticValueOwnerProbe {
    static int run() {
        java.util.Objects Objects = null;
        return Objects.requireNonNull(7);
    }
    static int parse() {
        java.lang.Integer Integer = null;
        return Integer.parseInt("12");
    }
    public static void main(String[] args) {
        if (run() != 7 || parse() != 12) throw new AssertionError();
        System.out.println(0);
    }
}
