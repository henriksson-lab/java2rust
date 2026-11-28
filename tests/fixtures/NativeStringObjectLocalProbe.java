public class NativeStringObjectLocalProbe {
    public static int run() {
        String text = "value";
        Object original = text;
        Object alias = original;
        if (alias != original || alias != text) return 1;
        try { Integer wrong = (Integer) alias; wrong.intValue(); return 2; }
        catch (ClassCastException expected) { }
        if (!text.equals(alias) || !"value".equals(original)) return 3;
        Object absent = null;
        Object absentAlias = absent;
        if ("value".equals(absentAlias) || absent != absentAlias) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
