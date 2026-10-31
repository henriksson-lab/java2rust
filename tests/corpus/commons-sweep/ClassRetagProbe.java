public class ClassRetagProbe {
    static Class<?> current;
    static int calls;
    static <T> Class<T> pass(Class<T> type, boolean fail) throws Exception {
        calls++;
        if (fail) throw new Exception("expected");
        return type;
    }
    public static int run() throws Exception {
        Class<String> text = pass(String.class, false);
        Class<Object[]> array = pass(Object[].class, false);
        if (text != String.class || array != Object[].class) return 1;
        current = array;
        current = pass(String.class, false);
        if (current != text) return 2;
        Class<String> absent = pass(null, false);
        if (absent != null) return 3;
        boolean caught = false;
        try { current = pass(Object[].class, true); }
        catch (Exception expected) { caught = true; }
        if (!caught || current != text || calls != 5) return 4;
        return 0;
    }
    public static void main(String[] args) throws Exception {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
