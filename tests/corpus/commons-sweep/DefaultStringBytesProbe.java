public class DefaultStringBytesProbe {
    java.util.function.Function<String, byte[]> stored = String::getBytes;
    static byte[] encode(String text) { return text.getBytes(); }
    static java.util.function.Function<String, byte[]> factory() { return String::getBytes; }
    public static int run() {
        byte[] terminal = encode("\uD800");
        if (terminal.length != 1 || terminal[0] != 63) return 1;
        byte[] supplementary = encode("\uD83D\uDE00");
        if (supplementary.length != 4 || supplementary[0] != -16 || supplementary[3] != -128) return 2;
        byte[] first = encode("");
        byte[] second = encode("");
        if (first == second || first.length != 0) return 3;
        byte[] throughCallback = factory().apply("\u00e9");
        if (throughCallback.length != 2 || throughCallback[0] != -61 || throughCallback[1] != -87) return 4;
        try { encode(null); return 5; }
        catch (NullPointerException expected) { }
        DefaultStringBytesProbe owner = new DefaultStringBytesProbe();
        byte[] fromField = owner.stored.apply("\u00e9");
        if (fromField.length != 2 || fromField[0] != -61 || fromField[1] != -87) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
