public class NativeStringArrayLocalProbe {
    static class String {}
    int calls;
    java.lang.String text;
    java.lang.String next(boolean fail) {
        calls++;
        if (fail) throw new IllegalStateException("marker");
        return text;
    }
    static int run() {
        NativeStringArrayLocalProbe p = new NativeStringArrayLocalProbe();
        java.lang.String original = new java.lang.String("same");
        p.text = original;
        Object[] values = {p.next(false), null, "\uD800", ""};
        if (p.calls != 1 || values.length != 4 || values[1] != null) return 1;
        if ((java.lang.String)values[0] != original) return 2;
        if (!values[0].equals("same") || values[0].hashCode() != original.hashCode()) return 3;
        if (values[0].getClass() != java.lang.String.class) return 4;
        CharSequence sequence = (CharSequence)values[0];
        if (sequence != original || sequence.length() != 4) return 5;
        java.lang.String lone = (java.lang.String)values[2];
        if (lone.length() != 1 || lone.charAt(0) != '\uD800') return 6;
        if (!java.lang.String.format("%s:%s:%s", values[0], values[1], values[3]).equals("same:null:")) return 7;
        p.text = null;
        Object[] nullable = {p.next(false)};
        if (nullable[0] != null || p.calls != 2) return 8;
        try { Object[] failed = {p.next(true), p.next(false)}; return 9; }
        catch (IllegalStateException expected) { if (p.calls != 3) return 10; }
        Object[] wrong = {1};
        try { CharSequence invalid = (CharSequence)wrong[0]; return 11; }
        catch (ClassCastException expected) {}
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
