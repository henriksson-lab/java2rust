public class SourceStaticValueOwnerProbe {
    static class CustomFactory {
        static int requireNonNull(int value) { return value + 100; }
    }
    static int run() {
        CustomFactory Objects = new CustomFactory();
        return Objects.requireNonNull(7);
    }
    static int nullValue() {
        CustomFactory Objects = null;
        return Objects.requireNonNull(7);
    }
    public static void main(String[] args) {
        if (run() != 107 || nullValue() != 107) throw new AssertionError();
        System.out.println(0);
    }
}
