import java.nio.charset.Charset;
import java.nio.file.*;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;

// ORIGINAL JAVA METADATA ONLY: not native execution or class-loading evidence.
public class NativeMetadataOracle {
    private static final SortedMap<String, Class<?>> classes = new TreeMap<>();
    private static String module(Class<?> c) { return c.getModule().isNamed() ? c.getModule().getName() : "<unnamed>"; }
    private static String loader(Class<?> c) { return c.getClassLoader() == null ? "bootstrap" : Objects.toString(c.getClassLoader().getName(), "<unnamed>"); }
    private static String loaderClass(Class<?> c) { return c.getClassLoader() == null ? "<none>" : c.getClassLoader().getClass().getName(); }
    private static void collect(Class<?> c, SortedSet<String> out) {
        if (c == null || !out.add(c.getName())) return;
        classes.put(c.getName(), c);
        collect(c.getSuperclass(), out);
        for (Class<?> i : c.getInterfaces()) collect(i, out);
    }
    private static String parents(Class<?> c) {
        SortedSet<String> out = new TreeSet<>();
        collect(c, out); out.remove(c.getName()); return String.join(",", out);
    }
    private static void row(String kind, String selected, Class<?> c) {
        System.out.println(kind + "\t" + selected + "\t" + c.getName() + "\t" + module(c) + "\t" + loader(c) + "\t" + loaderClass(c) + "\t" + parents(c));
    }
    public static void main(String[] args) throws Exception {
        if (args.length != 2 && args.length != 3) throw new AssertionError("metadata input arity");
        SortedSet<String> expected = new TreeSet<>();
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (!line.startsWith("#") && !line.isBlank()) expected.add(line.split("\t", -1)[0]);
        }
        SortedMap<String, Charset> actual = Charset.availableCharsets();
        if (!actual.keySet().equals(expected)) throw new AssertionError("actual canonical charset census differs from pinned registry: " + actual.keySet());
        for (String canonical : expected) {
            Charset value = Charset.forName(canonical);
            if (!value.name().equals(canonical)) throw new AssertionError("noncanonical profile " + canonical);
            row("CHARSET", canonical, value.getClass());
        }
        row("DATE", "java.util.Date", java.util.Date.class);
        for (String name : Files.readAllLines(Path.of(args[1]))) {
            Class<?> type = Class.forName(name, false, ClassLoader.getPlatformClassLoader());
            if (name.equals("java.lang.Object")) row("CONTROL", name, type);
            else {
                if (!Throwable.class.isAssignableFrom(type)) throw new AssertionError("native Throwable table contains non-Throwable " + name);
                row("THROWABLE", name, type);
            }
        }
        // Only the Python preparation manifest selects these finite names.
        // Loading without initialization observes bytes/ancestry, never a
        // translated constructor, invocation or class-loading capability.
        if (args.length == 3) for (String name : Files.readAllLines(Path.of(args[2]))) {
            if (name.isBlank()) throw new AssertionError("empty extra class identity");
            Class<?> type = Class.forName(name, false, ClassLoader.getPlatformClassLoader());
            parents(type);
        }
        for (Class<?> type : classes.values()) {
            String resource = "/" + type.getName().replace('.', '/') + ".class";
            byte[] bytes;
            try (InputStream input = type.getResourceAsStream(resource)) {
                if (input == null) throw new AssertionError("class bytes unavailable: " + type.getName());
                bytes = input.readAllBytes();
            }
            String[] interfaces = Arrays.stream(type.getInterfaces()).map(Class::getName).sorted().toArray(String[]::new);
            System.out.println("CLASS\t" + type.getName() + "\t" + type.isInterface() + "\t" + module(type) + "\t" + loader(type) + "\t" + loaderClass(type)
                + "\t" + (type.getSuperclass() == null ? "<none>" : type.getSuperclass().getName()) + "\t" + String.join(",", interfaces)
                + "\t" + HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes)) + "\t" + bytes.length);
        }
    }
}
