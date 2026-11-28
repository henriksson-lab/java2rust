import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.util.Date;

public class NativeReflectionEntryProbe {
    public interface Converter<T, E extends Throwable> { T apply(String name) throws E; }
    private static final Converter<Class<?>, ClassNotFoundException> CLASS = Class::forName;
    private static final Converter<Object, ReflectiveOperationException> OBJECT = name -> CLASS.apply(name).getConstructor().newInstance();
    private static int events;
    public static class Born {
        public int value;
        static { events = events * 10 + 1; }
        public Born() { events = events * 10 + 2; value = 3; }
        public void set(int value) { this.value = value; }
    }
    public static class Missing { public Missing() {} }
    public static class PrivateConstructor { private PrivateConstructor() {} }
    public abstract static class Abstract { public Abstract() {} }
    public static class Throwing {
        public Throwing() { throw new IllegalArgumentException("body"); }
    }
    public static Object create(String name) throws ReflectiveOperationException { return OBJECT.apply(name); }
    public static Class<?> load(String name) throws ClassNotFoundException { return CLASS.apply(name); }
    public static int run() throws Exception {
        Class<?> literal = Born.class;
        if (events != 0) return 1;
        Class<?> loaded = load("NativeReflectionEntryProbe$Born");
        if (loaded != literal || events != 1) return 2;
        Constructor<?> constructor = loaded.getConstructor();
        Constructor<?> again = loaded.getConstructor();
        if (constructor == again || events != 1) return 3;
        Object widened = constructor;
        Object constructorAlias = widened;
        if (widened != constructorAlias || widened.getClass() != Constructor.class) return 22;
        Constructor<?> recovered = (Constructor<?>) constructorAlias;
        if (recovered != constructor) return 23;
        Born first = (Born) create("NativeReflectionEntryProbe$Born");
        Born second = (Born) create("NativeReflectionEntryProbe$Born");
        if (first == second || events != 122) return 4;
        if (first.getClass() != literal || second.value != 3) return 5;
        first.set(17);
        if (first.value != 17 || second.value != 3) return 6;
        Object alias = first;
        ((Born) alias).set(23);
        if (first.value != 23) return 7;
        if (load("NativeReflectionEntryProbe$Missing") != Missing.class) return 8;
        try { load(null); return 9; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 10; }
        try { PrivateConstructor.class.getConstructor(); return 11; }
        catch (NoSuchMethodException expected) { if (!expected.getMessage().equals("NativeReflectionEntryProbe$PrivateConstructor.<init>()")) return 12; }
        try { Abstract.class.getConstructor().newInstance(); return 13; }
        catch (InstantiationException expected) { if (expected.getCause() != null) return 14; }
        try { create("NativeReflectionEntryProbe$Throwing"); return 15; }
        catch (InvocationTargetException expected) {
            if (expected.getMessage() != null || !(expected.getCause() instanceof IllegalArgumentException)) return 16;
            if (expected.getCause() != expected.getCause()) return 17;
        }
        long before = System.currentTimeMillis();
        Object date = create("java.util.Date");
        long after = System.currentTimeMillis();
        if (date.getClass() != Date.class) return 18;
        try { Constructor<?> wrong = (Constructor<?>) date; return 24; }
        catch (ClassCastException expected) { }
        long millis = ((Date) date).getTime();
        if (millis < before || millis > after) return 19;
        @SuppressWarnings("unchecked")
        Class<Born> forged = (Class<Born>) (Class<?>) Date.class;
        Object actual = forged.getConstructor().newInstance();
        if (actual.getClass() != Date.class) return 20;
        try { Born bad = forged.getConstructor().newInstance(); return 21; }
        catch (ClassCastException expected) { }
        return 0;
    }
}
