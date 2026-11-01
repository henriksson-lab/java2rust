public class TwrThrowCompletionProbe {
    static int closes;
    static int finalizers;
    static final class Resource implements AutoCloseable {
        final boolean fail;
        Resource(boolean fail) { this.fail=fail; }
        public void close() { closes++; if(fail) throw new IllegalStateException("close"); }
    }
    static int caught(boolean fail) {
        try(Resource resource=new Resource(fail)) { throw new IllegalArgumentException("body"); }
        catch(IllegalArgumentException failure) {
            if(failure.getSuppressed().length != (fail ? 1 : 0)) throw new AssertionError();
            if(fail && !failure.getSuppressed()[0].getMessage().equals("close")) throw new AssertionError();
            return 3;
        }
    }
    static int finalized(boolean fail) {
        try(Resource resource=new Resource(fail)) { throw new IllegalArgumentException("body"); }
        finally { finalizers++; }
    }
    public static void main(String[] args) {
        if(caught(false)!=3 || closes!=1) throw new AssertionError();
        if(caught(true)!=3 || closes!=2) throw new AssertionError();
        for(int i=0;i<2;i++) {
            boolean caught=false;
            try { finalized(i==1); } catch(IllegalArgumentException failure) {
                caught=failure.getMessage().equals("body") && failure.getSuppressed().length==i;
            }
            if(!caught || closes!=3+i || finalizers!=1+i) throw new AssertionError();
        }
        System.out.println("throw-completion=ok");
    }
}
