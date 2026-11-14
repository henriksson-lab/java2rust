
public final class SelectedStringVarargsProbe {
    static String[] pack(String... values) { return values; }
    public static int run() {
        String[] values = pack("first", null, "last");
        if (values.length != 3 || values[1] != null) return 1;
        if (!"first".equals(values[0]) || !"last".equals(values[2])) return 2;
        String[] existing = {"kept", null};
        String[] same = pack(existing);
        if (same != existing || same[1] != null) return 3;
        same[0] = null;
        if (existing[0] != null) return 4;
        String[] empty = pack();
        if (empty.length != 0) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
