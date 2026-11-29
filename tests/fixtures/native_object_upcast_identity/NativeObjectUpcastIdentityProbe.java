public class NativeObjectUpcastIdentityProbe {
    interface Producer<T, E extends Throwable> { T apply(String text) throws E; }
    static final class Owner implements Producer<Object, RuntimeException> {
        final String value = new String("retained");
        int calls;
        public Object apply(String text) { calls++; return value; }
    }
    static Owner current;
    static int getterCalls;
    static final IllegalStateException failure = new IllegalStateException("identity-sentinel");
    static Owner read(boolean fail) {
        getterCalls++;
        if (fail) throw failure;
        return current;
    }
    static void check(boolean valid) { if (!valid) throw new AssertionError(); }
    public static int run() throws Exception {
        Owner owner = new Owner();
        Producer<Object, RuntimeException> producer = owner;
        check(producer == (Object) owner);
        check((Object) owner == producer);
        check(producer == (Object) (Object) owner);
        check(!(producer != (Object) owner));
        check(owner.calls == 0);
        Object returned = producer.apply("call");
        check(returned == owner.value && owner.calls == 1);
        check(producer == (Object) owner);
        Owner other = new Owner();
        check(producer != (Object) other && owner != other);
        current = owner;
        getterCalls = 0;
        check(producer == (Object) read(false));
        check(getterCalls == 1 && owner.calls == 1);
        getterCalls = 0;
        boolean sameFailure = false;
        try { boolean ignored = producer == (Object) read(true); }
        catch (IllegalStateException error) { sameFailure = error == failure; }
        check(sameFailure && getterCalls == 1);
        Owner absent = null;
        check(producer != (Object) absent && (Object) absent != producer);
        Producer<Object, RuntimeException> absentProducer = null;
        check(absentProducer == (Object) absent);
        current = null;
        getterCalls = 0;
        check(absentProducer == (Object) read(false));
        check(getterCalls == 1);
        current = owner;
        check(owner.value != null && owner.calls == 1 && producer == (Object) owner);
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
