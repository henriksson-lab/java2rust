class Charset {
    static int forName(String name) { return 7; }
}
public class NativeCharsetShadowProbe {
    public static int run() {
        if (Charset.forName("source") != 7) return 1;
        java.nio.charset.Charset nativeValue = java.nio.charset.Charset.forName("utf8");
        if (!nativeValue.name().equals("UTF-8")) return 2;
        if (nativeValue != java.nio.charset.StandardCharsets.UTF_8) return 3;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
