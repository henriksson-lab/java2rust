public class BoxedBooleanQualifiedEffectsProbe {
    java.lang.Boolean current;
    int calls;
    int rightCalls;
    BoxedBooleanQualifiedEffectsProbe(java.lang.Boolean current) { this.current = current; }
    java.lang.Boolean read() { calls++; return current; }
    java.lang.Boolean fail() { calls++; throw new IllegalStateException(); }
    boolean right() { rightCalls++; return true; }
    boolean value() { return read(); }
    java.lang.Boolean readFallible() { if (calls < 0) throw new IllegalStateException(); return read(); }
    boolean fallibleValue() { return readFallible(); }
    boolean chain() { return true && read() && right(); }
    boolean left() { return read() && right(); }
    boolean orChain() { return false || read() || right(); }
    boolean lazyAnd() { return false && fail(); }
    boolean lazyOr() { return true || fail(); }
    boolean throwing() { return true && fail(); }
    boolean negated() { return !read(); }
    boolean condition() { if (read()) return true; return false; }
    boolean local() { boolean flag = read(); return flag; }
    boolean assigned() { boolean flag = true; flag = read(); return flag; }
    boolean conditional() { return read() ? true : false; }
    boolean caught() { try { return read(); } catch (NullPointerException ex) { return false; } }
    interface Test { boolean get(); }
    static class TestValue implements Test {
        java.lang.Boolean stored;
        TestValue(java.lang.Boolean stored) { this.stored = stored; }
        public boolean get() { return stored; }
    }
    static class Shadow {
        static class Boolean { boolean get() { return true; } }
        static boolean source() { return new Boolean().get(); }
        static boolean nativeValue(java.lang.Boolean value) { return value; }
    }
    static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    void runNull() {
        check(!lazyAnd()); check(lazyOr()); check(calls == 0);
        boolean caught = false;
        try { left(); } catch (NullPointerException ex) { caught = true; }
        check(caught && calls == 1 && rightCalls == 0);
        check(!caught()); check(calls == 2);
        caught = false; try { value(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { fallibleValue(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { condition(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { local(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { assigned(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { negated(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { conditional(); } catch (NullPointerException ex) { caught = true; } check(caught);
    }
    void runFalse() { check(!chain()); check(rightCalls == 0); check(orChain()); check(rightCalls == 1); }
    void runTrue() {
        check(chain()); check(rightCalls == 1); check(!negated()); check(condition()); check(local()); check(assigned());
        boolean caught = false; int old = calls;
        try { throwing(); } catch (IllegalStateException ex) { caught = true; }
        check(caught && calls == old + 1);
    }
    public static void main(String[] args) {
        new BoxedBooleanQualifiedEffectsProbe(null).runNull();
        new BoxedBooleanQualifiedEffectsProbe(false).runFalse();
        new BoxedBooleanQualifiedEffectsProbe(true).runTrue();
        boolean caught = false;
        try { new TestValue(null).get(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { Shadow.nativeValue(null); } catch (NullPointerException ex) { caught = true; } check(caught);
        check(Shadow.source());
        System.out.println(0);
    }
}
