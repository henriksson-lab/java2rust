public class URL {
    private final int count;
    public URL(String value) { count = value.length(); }
    static java.net.URL nativeValue(java.net.URL value) { return value; }
    public static int run() {
        URL source = new URL("abc");
        return source.count == 3 && nativeValue(null) == null ? 0 : 1;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
