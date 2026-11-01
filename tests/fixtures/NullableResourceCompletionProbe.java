public class NullableResourceCompletionProbe {
    static Resource published;
    static int closed;
    static final class Resource implements AutoCloseable {
        final boolean fail;
        Resource(boolean fail) { this.fail = fail; published = this; }
        public void close() { closed++; if (fail) throw new IllegalStateException("close"); }
    }
    static Resource choose(boolean present, boolean fail) { return present ? new Resource(fail) : null; }
    static int returned(boolean present, boolean fail) {
        try (Resource value = choose(present, fail)) { return 13; }
    }
    static void thrown(boolean present, boolean fail) {
        try (Resource value = choose(present, fail)) { throw new IllegalArgumentException("body"); }
    }
    static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) {
        closed = 0; check(returned(true, false) == 13 && closed == 1);
        System.out.println("some-preserves-return=ok");
        closed = 0; check(returned(false, false) == 13 && closed == 0);
        System.out.println("none-preserves-return=ok");
        closed = 0; boolean caught = false;
        try { returned(true, true); } catch (IllegalStateException ex) { caught = ex.getMessage().equals("close"); }
        check(caught && closed == 1); System.out.println("some-close-overrides-return=ok");
        closed = 0; caught = false;
        try { thrown(true, false); } catch (IllegalArgumentException ex) { caught = ex.getMessage().equals("body") && ex.getSuppressed().length == 0; }
        check(caught && closed == 1); System.out.println("some-preserves-body-primary=ok");
        closed = 0; caught = false;
        try { thrown(true, true); } catch (IllegalArgumentException ex) { caught = ex.getMessage().equals("body") && ex.getSuppressed().length == 1 && ex.getSuppressed()[0].getMessage().equals("close"); }
        check(caught && closed == 1); System.out.println("some-suppresses-close=ok");
        closed = 0; caught = false;
        try { thrown(false, true); } catch (IllegalArgumentException ex) { caught = ex.getMessage().equals("body") && ex.getSuppressed().length == 0; }
        check(caught && closed == 0); System.out.println("none-preserves-body-primary=ok");
    }
}
