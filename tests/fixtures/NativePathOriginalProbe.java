import java.io.File;
import java.io.Serializable;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.Watchable;
import java.util.HashMap;
import java.util.Map;

public class NativePathOriginalProbe {
    interface Converter<T, E extends Throwable> { T apply(String input) throws E; }
    private static final Map<Class<?>, Converter<?, ? extends Throwable>> DEFAULTS = defaults();
    static int inputs;
    private static Map<Class<?>, Converter<?, ? extends Throwable>> defaults() {
        Map<Class<?>, Converter<?, ? extends Throwable>> map = new HashMap<>();
        map.put(Path.class, Paths::get);
        return map;
    }
    @SuppressWarnings("unchecked")
    private static <T> Converter<T, ?> converter(Class<T> key) {
        return (Converter<T, ?>) DEFAULTS.get(key);
    }
    static String input(String value) { inputs++; return value; }
    static Path converted(String value) throws Throwable { return converter(Path.class).apply(value); }
    public static int run() throws Throwable {
        if (!Path.class.isInterface() || !Watchable.class.isInterface()) return 1;
        Converter<Path, ?> converter = converter(Path.class);
        inputs = 0;
        Path first = converter.apply(input("a//b/"));
        if (inputs != 1 || !first.toString().equals("a/b")) return 2;
        if (!first.getClass().getName().equals("sun.nio.fs.UnixPath") || first.getClass().isInterface()) return 3;
        Object object = first;
        if (!Path.class.isInstance(object) || !Watchable.class.isInstance(object)
                || !Comparable.class.isInstance(object) || !Iterable.class.isInstance(object)
                || Serializable.class.isInstance(object)) return 4;
        if ((Path) object != first || !object.equals(first)) return 5;
        Path equal = converted("a/b");
        if (equal == first || !equal.equals(first) || equal.hashCode() != first.hashCode()) return 6;
        if (!Paths.get("a", "/b").equals(first)) return 7;
        if (converted("\u00e9").hashCode() != 6214) return 8;
        if (!first.getFileName().toString().equals("b") || !first.getParent().toString().equals("a")) return 9;
        File file = new File("a//b/");
        Path cached = file.toPath();
        if (cached != file.toPath() || cached == new File("a/b").toPath() || !cached.equals(first)) return 10;
        if (cached.toFile().getPath() != cached.toString()) return 11;
        inputs = 0;
        try { converter.apply(input(null)); return 12; }
        catch (NullPointerException expected) { if (inputs != 1 || expected.getMessage() != null) return 13; }
        String invalid = "bad\0path";
        try { converted(invalid); return 14; }
        catch (InvalidPathException expected) {
            if (expected.getInput() != invalid || expected.getIndex() != -1
                    || expected.getReason() != "Nul character not allowed") return 15;
        }
        try { Path wrong = (Path) (Object) "wrong"; return 16; }
        catch (ClassCastException expected) { }
        String malformed = "bad\ud800";
        try { converted(malformed); return 17; }
        catch (InvalidPathException expected) {
            if (expected.getInput() != malformed || expected.getReason()
                    != "Malformed input or input contains unmappable characters") return 18;
        }
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
