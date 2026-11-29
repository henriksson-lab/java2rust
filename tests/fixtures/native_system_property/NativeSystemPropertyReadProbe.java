public class NativeSystemPropertyReadProbe {
    static int defaults;
    static final IllegalStateException failure = new IllegalStateException("default-source");
    static String fallback(String value) { defaults++; return value; }
    static String throwingDefault() { defaults++; throw failure; }
    public static int run(String expected, String alternate) throws Exception {
        if (System.getProperty("native.read.present") != expected) return 1;
        if (System.getProperty("native.read.present") != expected) return 2;
        if (System.getProperty("java.io.tmpdir") != expected) return 3;
        if (System.getProperty("\uD800") != expected) return 4;
        if (System.getProperty("native.read.absent") != null) return 5;
        defaults = 0;
        if (System.getProperty("native.read.present", fallback(alternate)) != expected || defaults != 1) return 6;
        if (System.getProperty("native.read.absent", fallback(alternate)) != alternate || defaults != 2) return 7;
        if (System.getProperty("native.read.absent", (String) null) != null) return 8;
        boolean nullKey = false;
        try { System.getProperty(null); } catch (NullPointerException e) { nullKey = true; }
        if (!nullKey) return 9;
        boolean emptyKey = false;
        try { System.getProperty(""); } catch (IllegalArgumentException e) { emptyKey = true; }
        if (!emptyKey) return 10;
        defaults = 0;
        boolean sameFailure = false;
        try { System.getProperty(null, throwingDefault()); }
        catch (IllegalStateException e) { sameFailure = e == failure; }
        if (!sameFailure || defaults != 1) return 11;
        return 0;
    }
}
