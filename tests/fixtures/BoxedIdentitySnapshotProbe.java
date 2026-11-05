public class BoxedIdentitySnapshotProbe {
    static java.lang.Integer state;
    static int leftCalls, rightCalls;
    static java.lang.String trace = "";
    static java.lang.Integer left() { leftCalls++; trace += "L"; return state; }
    static java.lang.Integer replace(java.lang.Integer value) {
        rightCalls++; trace += "R"; state = value; return value;
    }
    static java.lang.Integer throwing() {
        rightCalls++; trace += "T"; state = java.lang.Integer.valueOf(9);
        throw new IllegalStateException("right");
    }
    static void reset(java.lang.Integer value) { state=value; leftCalls=0; rightCalls=0; trace=""; }
    static boolean calls(java.lang.String expected) { return leftCalls==1 && rightCalls==1 && trace.equals(expected); }
    static void row(java.lang.String name, boolean pass) {
        System.out.println(name+":"+pass); if (!pass) throw new AssertionError(name);
    }
    public static void main(java.lang.String[] args) {
        java.lang.Integer n=java.lang.Integer.valueOf(1);
        java.lang.Integer alias=n;
        row("local-reuse", n==alias && n==java.lang.Integer.valueOf(1) && alias==n && n.intValue()==1 && alias.intValue()==1);
        n=null; alias=null;
        row("nullable-reuse", n==alias && n==null && alias==null);
        reset(java.lang.Integer.valueOf(3));
        java.lang.Integer old=state;
        boolean same=left()==replace(java.lang.Integer.valueOf(4));
        row("rhs-rebind-old-left", !same && calls("LR") && state.intValue()==4 && old.intValue()==3);
        reset(java.lang.Integer.valueOf(5)); old=state;
        same=left()==replace(old);
        row("rhs-alias", same && calls("LR") && state==old && old.intValue()==5);
        reset(java.lang.Integer.valueOf(6)); old=state;
        same=left()==replace(null);
        row("rhs-null", !same && calls("LR") && state==null && old.intValue()==6);
        reset(java.lang.Integer.valueOf(7)); old=state;
        boolean caught=false; same=false;
        try { same=left()==throwing(); } catch (IllegalStateException expected) { caught=true; }
        row("throw-preserves-captured-left", caught && !same && calls("LT") && old.intValue()==7 && state.intValue()==9);
    }
}
