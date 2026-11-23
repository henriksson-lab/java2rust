import java.io.Closeable;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

public class NativeFileInputStreamOriginalProbe {
    interface Converter<T, E extends Throwable> {
        T apply(String value) throws E;
    }

    private static final Map<Class<?>, Converter<?, ? extends Throwable>> DEFAULTS = createDefaults();
    static int inputs;

    private static Map<Class<?>, Converter<?, ? extends Throwable>> createDefaults() {
        Map<Class<?>, Converter<?, ? extends Throwable>> map = new HashMap<>();
        map.put(FileInputStream.class, FileInputStream::new);
        map.put(InputStream.class, FileInputStream::new);
        return map;
    }

    @SuppressWarnings("unchecked")
    private static <T> Converter<T, ?> getConverter(Class<T> key) {
        return (Converter<T, ?>) DEFAULTS.get(key);
    }

    static FileInputStream converted(String value) throws Throwable {
        return getConverter(FileInputStream.class).apply(value);
    }

    static String input(String value) {
        inputs++;
        return value;
    }

    static String failingInput() {
        inputs++;
        throw new IllegalArgumentException("constructor argument");
    }

    public static int run() {
        try {
            if (!FileInputStream.class.getName().equals("java.io.FileInputStream")) return 1;
            if (!InputStream.class.isAssignableFrom(FileInputStream.class)
                    || !Closeable.class.isAssignableFrom(FileInputStream.class)
                    || !AutoCloseable.class.isAssignableFrom(FileInputStream.class)) return 2;
            Converter<FileInputStream, ?> converter = getConverter(FileInputStream.class);
            if (converter == null || converter != getConverter(FileInputStream.class)) return 3;
            inputs = 0;
            FileInputStream first = converter.apply(input("/dev/null"));
            if (inputs != 1 || first == null) return 4;
            if (first.getClass() != FileInputStream.class) return 5;
            InputStream base = first;
            Object erased = first;
            if (base != first || erased != first) return 6;
            if ((FileInputStream) erased != first || (InputStream) erased != base
                    || (FileInputStream) base != first) return 7;
            // This is a real base-typed producer boundary, not an Object view
            // copied from the original concrete variable.
            Object baseObject = base;
            if (baseObject != first || (FileInputStream) baseObject != first
                    || baseObject.getClass() != FileInputStream.class) return 8;
            if (!FileInputStream.class.isInstance(baseObject)
                    || !InputStream.class.isInstance(baseObject)
                    || !Closeable.class.isInstance(baseObject)
                    || !AutoCloseable.class.isInstance(baseObject)) return 9;
            if (!first.equals(base) || !base.equals(first)
                    || !erased.equals(baseObject) || first.equals(null)) return 10;
            if (first.hashCode() != base.hashCode() || erased.hashCode() != baseObject.hashCode()) return 11;
            if (first.read() != -1 || base.read() != -1 || ((FileInputStream) baseObject).read() != -1) return 12;
            FileInputStream second = new FileInputStream(new File("/dev/null"));
            if (second == first || second.equals(first) || first.equals(second)) return 13;
            if (second.getClass() != FileInputStream.class || second.read() != -1) return 14;
            second.close();
            Converter<InputStream, ?> baseConverter = getConverter(InputStream.class);
            InputStream genericBase = baseConverter.apply("/dev/null");
            Object genericObject = genericBase;
            if (genericBase.getClass() != FileInputStream.class
                    || !FileInputStream.class.isInstance(genericObject)
                    || (InputStream) (FileInputStream) genericObject != genericBase) return 15;
            genericBase.close();
            inputs = 0;
            if (getConverter(InputStream.class).apply(input("/dev/null")).read() != -1 || inputs != 1) return 16;
            base.close();
            boolean closed = false;
            try { first.read(); } catch (IOException expected) { closed = true; }
            if (!closed) return 17;
            boolean nullString = false;
            inputs = 0;
            try { converter.apply(input(null)); } catch (NullPointerException expected) { nullString = expected.getMessage() == null; }
            if (!nullString || inputs != 1) return 18;
            boolean nullFile = false;
            try { new FileInputStream((File) null); } catch (NullPointerException expected) { nullFile = expected.getMessage() == null; }
            if (!nullFile) return 19;
            boolean missing = false;
            inputs = 0;
            try { converted(input("/dev/null/java2rust-fis-impossible-child")); }
            catch (FileNotFoundException expected) { missing = true; }
            if (!missing || inputs != 1) return 20;
            boolean directory = false;
            inputs = 0;
            try { converted(input(".")); } catch (FileNotFoundException expected) { directory = true; }
            if (!directory || inputs != 1) return 21;
            boolean argumentFailed = false;
            inputs = 0;
            try { converter.apply(failingInput()); } catch (IllegalArgumentException expected) { argumentFailed = true; }
            if (!argumentFailed || inputs != 1) return 22;
            DEFAULTS.put(FileInputStream.class, value -> { inputs++; return "wrong"; });
            boolean wrongResult = false;
            inputs = 0;
            try { getConverter(FileInputStream.class).apply("/dev/null").read(); }
            catch (ClassCastException expected) { wrongResult = true; }
            if (!wrongResult || inputs != 1) return 23;
            DEFAULTS.put(FileInputStream.class, value -> { inputs++; return null; });
            boolean nullResult = false;
            inputs = 0;
            try { getConverter(FileInputStream.class).apply("/dev/null").read(); }
            catch (NullPointerException expected) { nullResult = true; }
            if (!nullResult || inputs != 1) return 24;
            DEFAULTS.put(FileInputStream.class, value -> { inputs++; throw new IllegalStateException("callback"); });
            boolean callbackFailed = false;
            inputs = 0;
            try { getConverter(FileInputStream.class).apply("/dev/null").read(); }
            catch (IllegalStateException expected) { callbackFailed = true; }
            if (!callbackFailed || inputs != 1) return 25;
            if (FileInputStream.class.isInstance(null)) return 26;
            if (!String.class.isInstance("value") || !Object.class.isInstance("value")) return 27;
            if (!Object.class.isInstance(7) || !Integer.class.isInstance(7)
                    || int.class.isInstance(7)) return 28;
            if (!(inputs == 1 ? String.class : Object.class).isInstance("value")) return 29;
            FileInputStream normalized = new FileInputStream("/dev//null/");
            if (normalized.read() != -1) return 30;
            normalized.close();
            try {
                new FileInputStream("/dev//null//java2rust-fis-impossible-child/");
                return 31;
            } catch (FileNotFoundException expected) {
                if (!expected.getMessage().equals("/dev/null/java2rust-fis-impossible-child (Not a directory)")) return 31;
            }
            return 0;
        } catch (Throwable unexpected) {
            return 90;
        }
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError("FileInputStream probe check " + result);
        System.out.println(result);
    }
}
