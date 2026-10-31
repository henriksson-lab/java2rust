public class SynchronizedArrayObjectProbe {
    static Object held;
    static void hold(Object value) { held = value; }
    static Object read() { return held; }
    static int run() {
        String[] text = new String[] { "before", null };
        hold(text);
        if (held != text || held == null || !(held instanceof Object[]) || !(held instanceof String[])) return 1;
        Object[] view = (Object[]) read();
        view[0] = "after";
        if (text[0] != "after" || view[1] != null) return 2;
        try { view[1] = Integer.valueOf(7); return 3; }
        catch (ArrayStoreException expected) { }
        if (text[1] != null) return 4;
        Object[] values = new Object[] { Integer.valueOf(192), null };
        hold(values);
        Object[] alias = (Object[]) held;
        if (alias != values || !held.getClass().getName().equals("[Ljava.lang.Object;")) return 5;
        alias[1] = "live";
        if (values[1] != "live" || !values[0].equals(Integer.valueOf(192))) return 6;
        int[] primitive = new int[] { 3, 5 };
        hold(primitive);
        if (held instanceof Object[] || !(held instanceof int[])) return 7;
        int[] integers = (int[]) read();
        integers[0] = 8;
        if (integers != primitive || primitive[0] != 8) return 8;
        hold(null);
        if (held != null || values[1] != "live") return 9;
        Object[] absentObjects = (Object[]) read();
        int[] absentIntegers = (int[]) read();
        if (absentObjects != null || absentIntegers != null) return 10;
        hold(new int[] { 1 });
        try { String[] wrong = (String[]) read(); return 11; }
        catch (ClassCastException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
