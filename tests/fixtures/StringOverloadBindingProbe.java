public class StringOverloadBindingProbe {
    static class String {
        int state;
        String() { state = 7; }
    }
    static int select(String value) { return value.state; }
    static int select(java.lang.String value) { return value.length(); }
    static <String> int generic(String value) { return 11; }
    static int run() {
        String source = new String();
        java.lang.String nativeValue = new java.lang.String("abc");
        if (select(source) != 7) return 1;
        if (select(nativeValue) != 3) return 2;
        if (select("native") != 6) return 3;
        if (generic(source) != 11 || generic(nativeValue) != 11) return 4;
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
