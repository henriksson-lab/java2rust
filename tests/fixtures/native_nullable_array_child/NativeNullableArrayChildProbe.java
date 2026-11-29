public class NativeNullableArrayChildProbe {
    static String[] data;
    static int sources;
    static int indexes;
    static String[] source() { sources++; return data; }
    static int index() { indexes++; return 0; }

    // Production-shaped path: short String declaration, SOURCE getter,
    // nullable stored-array local and null-sibling indexed return.
    static String owned() {
        final String[] values = source();
        return values == null ? null : values[index()];
    }
    static String borrowed(String[] values) {
        return values == null ? null : values[index()];
    }
    static int required() {
        final String[] values = source();
        return values[index()].length();
    }
    static int primitive(int[] values) {
        return values == null ? 0 : values[index()];
    }
    static String present(boolean chosen) {
        return chosen ? new String("created") : null;
    }
    static void check(boolean valid) { if (!valid) throw new AssertionError(); }
    public static int run() {
        sources = 0; indexes = 0;
        data = null;
        check(owned() == null);
        check(sources == 1 && indexes == 0);
        check(borrowed(null) == null);
        check(sources == 1 && indexes == 0);

        data = new String[] { null };
        check(owned() == null);
        check(sources == 2 && indexes == 1);
        check(borrowed(data) == null);
        check(sources == 2 && indexes == 2);

        String first = new String("first");
        String second = new String("second");
        data[0] = first;
        String[] alias = data;
        check(owned() == first);
        check(sources == 3 && indexes == 3);
        alias[0] = second;
        check(owned() == second);
        check(sources == 4 && indexes == 4);
        data = new String[] { first };
        check(borrowed(alias) == second && owned() == first);
        check(alias != data && sources == 5 && indexes == 6);
        alias[0] = null;
        check(borrowed(alias) == null && data[0] == first);
        check(sources == 5 && indexes == 7);

        data = new String[0];
        boolean bounds = false;
        try { owned(); } catch (ArrayIndexOutOfBoundsException error) { bounds = true; }
        check(bounds && sources == 6 && indexes == 8);

        data = new String[] { null };
        boolean nullRequired = false;
        try { required(); } catch (NullPointerException error) { nullRequired = true; }
        check(nullRequired && sources == 7 && indexes == 9);
        data[0] = first;
        check(required() == 5 && sources == 8 && indexes == 10);

        check(primitive(null) == 0 && indexes == 10);
        check(primitive(new int[] { 7 }) == 7 && indexes == 11);
        check(present(false) == null && present(true).length() == 7);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
