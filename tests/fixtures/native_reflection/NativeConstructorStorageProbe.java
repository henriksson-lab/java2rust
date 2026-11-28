import java.lang.reflect.Constructor;

public class NativeConstructorStorageProbe {
    public static class First { public First() {} }
    public static class Second { public Second() {} }
    private static Object invoke(Constructor<?> constructor) throws Exception {
        return constructor.newInstance();
    }
    public static int run() throws Exception {
        Constructor<?> selected = First.class.getConstructor();
        Object first = invoke(selected);
        Object second = invoke(selected);
        if (first == second || first.getClass() != First.class || second.getClass() != First.class) return 1;
        selected = Second.class.getConstructor();
        Object third = invoke(selected);
        if (third.getClass() != Second.class) return 2;
        selected = null;
        try { invoke(selected); return 3; }
        catch (NullPointerException expected) { }
        return 0;
    }
}
