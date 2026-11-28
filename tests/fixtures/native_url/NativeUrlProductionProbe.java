import java.net.URL;
import java.net.MalformedURLException;
import java.io.Serializable;

public class NativeUrlProductionProbe {
    interface Equality { boolean test(Object other); }
    interface UnboundEquality { boolean test(URL receiver, Object other); }
    interface Converter<T, E extends Throwable> { T apply(String input) throws E; }
    private static final Converter<URL, MalformedURLException> URL_CONVERTER = URL::new;
    private static <T> T apply(Converter<T, MalformedURLException> converter, String value) throws MalformedURLException {
        return converter.apply(value);
    }
    public static Object boxed(String value) throws MalformedURLException {
        return apply(URL_CONVERTER, value);
    }
    public static int run() throws MalformedURLException {
        URL first = apply(URL_CONVERTER, "http://Example/path?q#r");
        URL second = (URL) boxed("HTTP://example:80/path?q#r");
        if (first == second) return 1;
        if (!first.equals(second)) return 2;
        if (first.hashCode() != second.hashCode()) return 3;
        if (first.getPath() != first.getPath()) return 4;
        if (first.toExternalForm() == first.toExternalForm()) return 5;
        Object nonUrl = "not a URL";
        if (first.equals("not a URL") || first.equals(nonUrl) || first.equals(null)) return 24;
        Equality bound = first::equals;
        UnboundEquality unbound = URL::equals;
        if (bound.test(nonUrl) || unbound.test(first, null)) return 25;
        if (!bound.test(second) || !unbound.test(first, second)) return 26;
        try { first.sameFile(null); return 27; }
        catch (NullPointerException expected) {
            if (!expected.getMessage().equals("Cannot invoke \"java.net.URL.getProtocol()\" because \"u2\" is null")) return 28;
        }
        Object erased = first;
        Object other = second;
        if (!erased.equals(other)) return 6;
        if (erased.hashCode() != other.hashCode()) return 7;
        if (!(erased instanceof URL)) return 8;
        if (!(erased instanceof Serializable)) return 9;
        URL replayed = (URL) erased;
        if (replayed != first) return 10;
        if (first.getClass() != URL.class) return 11;
        if (first.getPort() != -1 || first.getDefaultPort() != 80) return 12;
        if (!first.getProtocol().equals("http")) return 13;
        if (!first.getFile().equals("/path?q")) return 14;
        if (!first.getPath().equals("/path")) return 15;
        if (!first.getRef().equals("r")) return 16;
        if (!first.sameFile(second)) return 17;
        URL file = new URL("file:/private");
        if (file.getFile() != file.getPath()) return 18;
        try { URL_CONVERTER.apply(null); return 19; }
        catch (MalformedURLException failure) {
            if (!(failure.getCause() instanceof NullPointerException)) return 20;
            if (failure.getCause() != failure.getCause()) return 21;
        }
        try { new URL("without-protocol"); return 22; }
        catch (MalformedURLException failure) { if (failure.getCause() != null) return 23; }
        return 0;
    }
}
