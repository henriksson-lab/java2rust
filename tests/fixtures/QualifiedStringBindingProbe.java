public class QualifiedStringBindingProbe {
    static class String {
        int state;
        String() { state = 7; }
        String change() { state++; return this; }
        int read() { return state; }
    }
    static class Frame<String> {
        java.lang.String value;
        Frame(java.lang.String value) { this.value = value; }
        java.lang.String get() { return value; }
    }
    String source;
    java.lang.String nativeValue;
    String sourceGet() { return source; }
    java.lang.String nativeGet() { return nativeValue; }
    static String sourcePass(String value) { return value; }
    static java.lang.String nativePass(java.lang.String value) { return value; }
    static <String> java.lang.String nativeGeneric(java.lang.String value) { return value; }
    static int run() {
        QualifiedStringBindingProbe holder = new QualifiedStringBindingProbe();
        String source = new String();
        holder.source = source;
        java.lang.String nativeValue = new java.lang.String("same");
        holder.nativeValue = nativeValue;
        if (holder.sourceGet() != source || sourcePass(source) != source) return 1;
        if (sourcePass(holder.sourceGet()).change() != source || source.read() != 8) return 2;
        if (holder.nativeGet() != nativeValue || nativePass(nativeValue) != nativeValue) return 3;
        if (nativeGeneric(nativeValue) != nativeValue || !nativeValue.equals("same")) return 4;
        if (nativeValue == "same") return 5;
        Object[] values = {source, nativeValue, "literal", null};
        if (values[0] != source || values[1] != nativeValue || values[3] != null) return 6;
        String sourceAgain = (String) values[0];
        java.lang.String nativeAgain = (java.lang.String) values[1];
        if (sourceAgain != source || sourceAgain.read() != 8 || nativeAgain != nativeValue) return 7;
        if (source.getClass().equals(nativeValue.getClass())) return 8;
        if (nativeValue.getClass() != java.lang.String.class || nativeValue.hashCode() != "same".hashCode()) return 9;
        Frame<Integer> frame = new Frame<Integer>(nativeValue);
        if (frame.get() != nativeValue) return 10;
        holder.nativeValue = null;
        if (holder.nativeGet() != null) return 11;
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
