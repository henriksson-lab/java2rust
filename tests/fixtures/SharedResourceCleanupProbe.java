public class SharedResourceCleanupProbe {
    static final StringBuilder order = new StringBuilder();
    static Resource published;
    interface Hook { void run(Resource value); }
    static final class Resource implements AutoCloseable {
        final String name;
        final boolean fail;
        int value;
        int closed;
        Hook hook;
        Resource(String name, boolean fail) { this.name = name; this.fail = fail; publish(this); }
        public void close() { closed++; order.append(name); if (hook != null) hook.run(this); value += 3; if (fail) throw new IllegalStateException(name); }
        int observe() { return value; }
        void replace(int value) { this.value = value; }
    }
    static void publish(Resource value) { published = value; }
    static Resource failInit() { order.append("I"); throw new IllegalArgumentException("init"); }
    static Resource neverInit() { order.append("N"); return new Resource("N", false); }
    static int returned() { try (Resource value = new Resource("R", true)) { return 9; } }
    static void check(boolean ok) { if (!ok) throw new AssertionError(order.toString()); }
    static void reset() { order.setLength(0); }
    public static void main(String[] args) {
        reset(); Resource first = new Resource("A", false);
        try (Resource value = first) { check(value == published); }
        check(first.closed == 1 && first.value == 3 && order.toString().equals("A"));
        System.out.println("canonical-close=ok");
        reset(); Resource reentrant = new Resource("B", false);
        reentrant.hook = value -> { check(value == reentrant && value.observe() == 0); value.replace(7); };
        try (Resource value = reentrant) { }
        check(reentrant.value == 10 && reentrant.closed == 1); System.out.println("reentrant-close=ok");
        reset(); try (Resource value = null) { order.append("body"); }
        check(order.toString().equals("body")); System.out.println("null-resource=ok");
        reset(); try (Resource a = new Resource("A", false); Resource b = new Resource("B", false)) { }
        check(order.toString().equals("BA")); System.out.println("reverse-close=ok");
        reset(); boolean caught = false;
        try (Resource a = new Resource("A", true); Resource b = new Resource("B", true)) { throw new UnsupportedOperationException("body"); }
        catch (UnsupportedOperationException ex) { caught = ex.getMessage().equals("body") && ex.getSuppressed().length == 2 && ex.getSuppressed()[0].getMessage().equals("B") && ex.getSuppressed()[1].getMessage().equals("A"); }
        check(caught && order.toString().equals("BA")); System.out.println("body-primary-suppression=ok");
        reset(); caught = false;
        try (Resource a = new Resource("A", true); Resource b = new Resource("B", true)) { }
        catch (IllegalStateException ex) { caught = ex.getMessage().equals("B") && ex.getSuppressed().length == 1 && ex.getSuppressed()[0].getMessage().equals("A"); }
        check(caught && order.toString().equals("BA")); System.out.println("close-primary-suppression=ok");
        reset(); caught = false;
        try (Resource a = new Resource("A", true); Resource b = failInit(); Resource c = neverInit()) { }
        catch (IllegalArgumentException ex) { caught = ex.getMessage().equals("init") && ex.getSuppressed().length == 1 && ex.getSuppressed()[0].getMessage().equals("A"); }
        check(caught && order.toString().equals("IA")); System.out.println("initializer-failure-cleanup=ok");
        reset(); caught = false; try { returned(); } catch (IllegalStateException ex) { caught = ex.getMessage().equals("R"); }
        check(caught && order.toString().equals("R")); System.out.println("close-overrides-return=ok");
    }
}
