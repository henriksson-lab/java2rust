public class ErasedSequenceClassCastProbe {
    static Object published;
    public static StringBuilder castBuilder(Object value) { return (StringBuilder) value; }
    public static int run() {
        StringBuilder original = new StringBuilder("abc");
        Object erased = original;
        if (!(erased instanceof StringBuilder)) return 1;
        StringBuilder restored = (StringBuilder) erased;
        if (restored != original) return 2;
        restored.setCharAt(0, 'x');
        if (original.charAt(0) != 'x') return 3;
        String text = "abc";
        Object boxedText = text;
        if (!(boxedText instanceof String)) return 4;
        if ((String) boxedText != text) return 5;
        published = original;
        if (!(published instanceof StringBuilder) || castBuilder(published) != original) return 6;
        try { castBuilder(text); return 7; } catch (ClassCastException expected) { }
        if (castBuilder(null) != null) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
