import java.io.File;

public class NativeClassLiteralProbe {
    private static int starts;
    public static class Inner {
        static { starts++; }
        public Inner() {}
    }
    private static final Class<?> SOURCE_FIELD = Inner.class;
    private static final Class<?> ERROR_FIELD = ExceptionInInitializerError.class;
    private static Class<?> blockSource;
    private static Class<?> blockError;
    static {
        blockSource = Inner.class;
        blockError = NoClassDefFoundError.class;
    }
    private static Class<?> methodLiteral() {
        int Inner = 7;
        if (Inner != 7) return null;
        return Inner.class;
    }
    private static boolean identical(Class<?> first, Class<?> second) {
        Object left = first;
        Object right = second;
        return left == right;
    }
    public static int run() {
        if (starts != 0) return 1;
        Class<?> method = methodLiteral();
        if (!identical(SOURCE_FIELD, blockSource) || !identical(blockSource, method)) return 2;
        if (!"NativeClassLiteralProbe$Inner".equals(method.getName())) return 3;
        if (!identical(ERROR_FIELD, ExceptionInInitializerError.class)) return 4;
        if (!"java.lang.ExceptionInInitializerError".equals(ERROR_FIELD.getName())) return 5;
        if (!identical(blockError, NoClassDefFoundError.class)) return 6;
        if (!"java.lang.NoClassDefFoundError".equals(blockError.getName())) return 7;
        Class<?> primitive = int.class;
        Class<?> nothing = void.class;
        Class<?> files = File[].class;
        if (!"int".equals(primitive.getName()) || !identical(primitive, int.class)) return 8;
        if (!"void".equals(nothing.getName()) || !identical(nothing, void.class)) return 9;
        if (!"[Ljava.io.File;".equals(files.getName()) || !identical(files, File[].class)) return 10;
        if (starts != 0) return 11;
        Inner value = new Inner();
        if (starts != 1 || !identical(value.getClass(), SOURCE_FIELD)) return 12;
        return 0;
    }
}
