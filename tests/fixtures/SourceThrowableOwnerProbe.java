public final class SourceThrowableOwnerProbe {
    static int finallyHits;
    static int calls;
    static Fault checked(Fault value, boolean fail) throws Exception {
        calls++;
        if (fail) throw new Exception("checked");
        return value;
    }
    static class Fault extends Exception {
        int mark;
        Fault(String text) { super(text); }
        void change() { mark++; }
        int edits() { return mark; }
        void fail() throws Fault { throw this; }
        Exception wrap() { return new Exception(this); }
    }
    static final class Child extends Fault { Child() { super("child"); } }
    static int loop(Fault original) throws Exception {
        for (int i=0;i<2;i++) {
            try { if (i==0) throw original; }
            catch (Fault caught) { if (caught != original) return 1; continue; }
            finally { finallyHits++; }
        }
        return 0;
    }
    public static int run() throws Exception {
        Fault original = new Fault("fault"); original.change();
        try { original.fail(); return 1; }
        catch (Fault caught) { if (caught != original || caught.edits()!=1) return 2; }
        Exception wrapper = original.wrap();
        if (wrapper.getCause()!=original) return 3;
        Child child = new Child(); child.change();
        try { child.fail(); return 4; }
        catch (Fault caught) { if (caught!=child || caught.edits()!=1) return 5; }
        Exception childWrapper = child.wrap();
        if (childWrapper.getCause()!=child) return 6;
        if (!childWrapper.getCause().getClass().getName().equals("SourceThrowableOwnerProbe$Child")) return 7;
        if (!original.getMessage().equals("fault") || original.getCause()!=null) return 13;
        Fault childBase = child;
        if (!childBase.getMessage().equals("child") || childBase.getCause()!=null) return 14;
        if (!((Fault)wrapper.getCause()).getMessage().equals("fault")) return 15;
        if (!((Fault)childWrapper.getCause()).getMessage().equals("child")) return 16;
        Exception firstSuppressed = new Exception("first");
        childBase.addSuppressed(firstSuppressed);
        if (child.getSuppressed().length!=1 || child.getSuppressed()[0]!=firstSuppressed) return 17;
        if (childWrapper.getCause().getSuppressed()[0]!=firstSuppressed) return 18;
        Exception secondSuppressed = new Exception("second");
        childWrapper.getCause().addSuppressed(secondSuppressed);
        if (childBase.getSuppressed().length!=2 || childBase.getSuppressed()[1]!=secondSuppressed) return 19;
        if (loop(original)!=0 || finallyHits!=2) return 8;
        if ((Child)(Object)checked(child, false)!=child || calls!=1) return 9;
        if ((Child)(Object)checked(null, false)!=null || calls!=2) return 10;
        try { Child unused = (Child)(Object)checked(child, true); return 11; }
        catch (Exception expected) { if (calls!=3) return 12; }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
