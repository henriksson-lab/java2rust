public class NativeThrowableCheckedCastProbe {
    static int calls;
    static Throwable original;
    static Throwable once(Throwable value) { calls++; return value; }
    static Throwable fails() throws Exception { calls++; throw (Exception) original; }
    static int run() throws Exception {
        java.text.ParseException parsed = new java.text.ParseException("bad", 4);
        original = parsed;
        calls = 0;
        java.text.ParseException cast = (java.text.ParseException) once(parsed);
        if (calls != 1 || cast != parsed || cast.getErrorOffset() != 4) return 1;
        cast.addSuppressed(new Exception("later"));
        if (parsed.getSuppressed().length != 1) return 2;
        Exception wrapper = new Exception(parsed);
        if ((java.text.ParseException) wrapper.getCause() != parsed) return 3;
        calls = 0;
        try { ((java.text.ParseException) once(new IllegalStateException("wrong"))).getErrorOffset(); return 4; }
        catch (ClassCastException expected) { if (calls != 1) return 5; }
        calls = 0;
        if ((java.text.ParseException) once(null) != null || calls != 1) return 6;
        calls = 0;
        try { ((java.text.ParseException) once(null)).getErrorOffset(); return 7; }
        catch (NullPointerException expected) { if (calls != 1) return 8; }
        calls = 0;
        try { ((java.text.ParseException) fails()).getErrorOffset(); return 9; }
        catch (Exception expected) { if (calls != 1 || expected != original) return 10; }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
