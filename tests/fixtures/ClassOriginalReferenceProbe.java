import java.util.function.Supplier;

public final class ClassOriginalReferenceProbe {
    interface Marker {}
    interface TokenSource<T> { T read(); }
    static final class Leaf implements Marker {}
    enum Tone { FIRST, SECOND }

    static Object stored;
    static int calls;
    static int conditionalCalls;

    static Class<?> withType(Class<?> value) { return value; }
    static Class<?> toType(Class<?> value) { return value != null ? value : String.class; }
    static Class<?> switchChoice(int tag, Class<?> value) {
        return switch (tag) { case 0 -> value; default -> String.class; };
    }
    static Class<?> guardedCast(Object value) { return value != null ? (Class<?>) value : null; }
    static Class<?> nestedCast(Object value, boolean select) { return (Class<?>) (select ? value : String.class); }
    static Object objectChoice(Class<?> value, boolean select) { return select ? value : String.class; }
    static Class<?> conditionalKind(Class<?> value, boolean select) { return (select ? value : String.class).getClass(); }
    static String conditionalText(Class<?> value, boolean select) { return (select ? value : String.class).toString(); }
    static Class<?> checkedClass(boolean fail) throws Exception {
        conditionalCalls++;
        if (fail) throw new Exception("expected");
        return Leaf.class;
    }
    static Class<?> checkedNested(boolean select, boolean fail) throws Exception { return (Class<?>) (select ? checkedClass(fail) : String.class); }
    static Class<?> checkedKind(boolean select, boolean fail) throws Exception { return (select ? checkedClass(fail) : String.class).getClass(); }
    static Class<?> withType(Object value) { return withType((Class<?>) value); }
    static <T> T pass(T value) { return value; }
    @SuppressWarnings("unchecked")
    static Class<?> concreteCast(Object value) { return (Class<String>) value; }
    static <T> Class<?> classLoan(Class<T> value) { return value; }
    static Class<?> objectLoan(Object value) {
        Class<?> recovered = (Class<?>) value;
        if (value != recovered) throw new AssertionError("cast changed original reference");
        return recovered;
    }
    static Object select(Object value, boolean fail) {
        calls++;
        if (fail) throw new IllegalArgumentException("expected");
        stored = value;
        return value;
    }
    static <T> Supplier<Class<?>> typedSupplier(Class<T> token) { return () -> token; }
    static <T> Supplier<Object> objectSupplier(Class<T> token) { return () -> token; }
    static <T> TokenSource<Object> sourceSupplier(Class<T> token) { return () -> token; }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static int core() {
        Class<String> text = String.class;
        Object boxed = text;
        if (toType(text) != text || toType(null) != String.class) return 18;
        if (guardedCast(boxed) != text || guardedCast(null) != null || boxed != text) return 19;
        if (nestedCast(boxed, true) != text || nestedCast(null, false) != text || nestedCast(null, true) != null) return 40;
        if ((Class<?>) objectChoice(Leaf.class, true) != Leaf.class || (Class<?>) objectChoice(null, false) != text || objectChoice(null, true) != null) return 41;
        if (conditionalKind(Leaf.class, true) != Class.class || conditionalKind(null, false) != Class.class) return 42;
        if (!conditionalText(Leaf.class, true).equals(Leaf.class.toString()) || !conditionalText(null, false).equals(text.toString())) return 43;
        try {
            if (checkedNested(true, false) != Leaf.class || conditionalCalls != 1) return 44;
            if (checkedNested(false, true) != text || conditionalCalls != 1) return 45;
            if (checkedKind(true, false) != Class.class || conditionalCalls != 2) return 46;
            if (checkedKind(false, true) != Class.class || conditionalCalls != 2) return 47;
        } catch (Exception unexpected) { return 48; }
        boolean conditionalCaught = false;
        try { checkedNested(true, true); }
        catch (Exception expected) { conditionalCaught = true; }
        if (!conditionalCaught || conditionalCalls != 3) return 49;
        if (switchChoice(0, null) != null || switchChoice(1, null) != String.class || switchChoice(0, Leaf.class) != Leaf.class) return 50;
        Class<?> recovered = (Class<?>) boxed;
        if (recovered != text || boxed != text || withType(boxed) != text) return 1;
        if (withType(text) != text || classLoan(text) != text || objectLoan(boxed) != text) return 2;
        if (!boxed.equals(text) || !text.equals(boxed) || boxed.hashCode() != text.hashCode()) return 3;
        if (!boxed.toString().equals(text.toString()) || boxed.getClass() != Class.class) return 4;
        if (text.getClass() != Class.class || Class.class.getClass() != Class.class) return 16;
        if ("not a class".equals(text) || text.equals("not a class")) return 17;
        if (boxed == Integer.class || text.equals(Integer.class)) return 5;
        Class raw = text;
        Object rawBox = raw;
        if ((Class<?>) rawBox != text || rawBox != raw) return 6;
        Class<? extends Number> phantom = (Class<? extends Number>) (Class<?>) String.class;
        if ((Class<?>) phantom != String.class) return 7;
        Class<?> absent = null;
        Object absentBox = absent;
        if (classLoan(absent) != null || objectLoan(absentBox) != null || withType(absentBox) != null) return 8;
        Object wrong = new Leaf();
        boolean caught = false;
        try { Class<?> unused = (Class<?>) wrong; }
        catch (ClassCastException expected) { caught = true; }
        if (!caught || wrong == null || boxed != text) return 9;
        Object generic = pass(boxed);
        if ((Class<?>) generic != text || (Class<?>) pass(boxed) != text || generic != boxed) return 10;
        Class<String> genericTyped = (Class<String>) pass(boxed);
        if (genericTyped != text || boxed != text) return 11;
        if (concreteCast(boxed) != text || concreteCast(null) != null || boxed != text) return 15;
        stored = String.class;
        Class<?> before = (Class<?>) stored;
        Class<?> after = (Class<?>) select(int[].class, false);
        if (calls != 1 || before != String.class || after != int[].class || stored != int[].class) return 12;
        stored = String.class;
        try { boolean unused = (Class<?>) stored == (Class<?>) select(Object[].class, true); return 13; }
        catch (IllegalArgumentException expected) { if (calls != 2 || stored != String.class) return 14; }
        return 0;
    }

    @SuppressWarnings("unchecked")
    static int markers() {
        Class<Leaf> leaf = Leaf.class;
        Object source = leaf;
        if ((Class<Leaf>) source != leaf || source != Leaf.class) return 21;
        Class<Integer> primitive = int.class;
        Object primitiveBox = primitive;
        if ((Class<?>) primitiveBox != int.class || primitiveBox != primitive) return 22;
        Class<int[]> ints = int[].class;
        Object intArrayBox = ints;
        if ((Class<int[]>) intArrayBox != ints || intArrayBox != int[].class) return 23;
        Class<Object[]> objects = Object[].class;
        Object objectArrayBox = objects;
        if ((Class<Object[]>) objectArrayBox != objects || objectArrayBox != Object[].class) return 24;
        Class<Marker> marker = Marker.class;
        Object interfaceBox = marker;
        if ((Class<Marker>) interfaceBox != marker || interfaceBox != Marker.class) return 25;
        Class<Tone> tone = Tone.class;
        Object enumBox = tone;
        Class<Tone> enumRecovered = (Class<Tone>) enumBox;
        Tone[] constants = enumRecovered.getEnumConstants();
        if (enumRecovered != tone || constants == null || constants.length != 2) return 26;
        if (constants[0] != Tone.FIRST || constants[1] != Tone.SECOND || enumBox != tone) return 27;
        return 0;
    }

    static int callbacks() {
        Class<Leaf> token = Leaf.class;
        Supplier<Class<?>> inlineTyped = () -> token;
        Supplier<Object> inlineObject = () -> token;
        TokenSource<Object> inlineSource = () -> token;
        if (token != Leaf.class || inlineTyped.get() != token || inlineTyped.get() != token) return 35;
        Object inlineErased = inlineObject.get();
        Object inlineCanonical = inlineSource.read();
        if ((Class<?>) inlineErased != token || (Class<?>) inlineCanonical != token) return 36;
        if (inlineErased != inlineObject.get() || inlineCanonical != inlineSource.read() || token != Leaf.class) return 37;
        Supplier<Class<?>> typed = typedSupplier(token);
        Supplier<Object> erased = objectSupplier(token);
        TokenSource<Object> source = sourceSupplier(token);
        if (typed.get() != token || typed.get() != Leaf.class) return 31;
        Object first = erased.get();
        Object second = erased.get();
        if ((Class<?>) first != token || first != second || second != token) return 32;
        Object canonical = source.read();
        if ((Class<?>) canonical != token || canonical != source.read() || token != Leaf.class) return 33;
        Class<?> absent = null;
        if (typedSupplier(absent).get() != null || objectSupplier(absent).get() != null || sourceSupplier(absent).read() != null) return 34;
        return 0;
    }

    public static int run() {
        int result = core();
        if (result != 0) return result;
        result = markers();
        if (result != 0) return result;
        return callbacks();
    }
    public static void main(String[] args) { System.out.println(run()); }
}
