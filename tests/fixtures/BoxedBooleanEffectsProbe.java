public class BoxedBooleanEffectsProbe {
    static int calls;
    static int rightCalls;
    static Boolean current;
    static Boolean read() { calls++; return current; }
    static Boolean fail() { calls++; throw new IllegalStateException(); }
    static boolean right() { rightCalls++; return true; }
    static boolean value() { return read(); }
    static boolean chain() { return true && read() && right(); }
    static boolean left() { return read() && right(); }
    static boolean orChain() { return false || read() || right(); }
    static boolean lazyAnd() { return false && fail(); }
    static boolean lazyOr() { return true || fail(); }
    static boolean throwing() { return true && fail(); }
    static boolean negated() { return !read(); }
    static boolean condition() { if (read()) return true; return false; }
    static boolean local() { boolean flag = read(); return flag; }
    static boolean assigned() { boolean flag = true; flag = read(); return flag; }
    static boolean conditional() { return read() ? true : false; }
    static boolean caught() { try { return read(); } catch (NullPointerException ex) { return false; } }
    interface Test { boolean get(); }
    static class TestValue implements Test {
        Boolean stored;
        TestValue(Boolean stored) { this.stored = stored; }
        public boolean get() { return stored; }
    }
    static class Shadow {
        static class Boolean { boolean get() { return true; } }
        static boolean source() { return new Boolean().get(); }
        static boolean nativeValue(java.lang.Boolean value) { return value; }
    }
    static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) {
        current = null; calls = 0; rightCalls = 0;
        check(!lazyAnd()); check(lazyOr()); check(calls == 0);
        boolean caught = false;
        try { left(); } catch (NullPointerException ex) { caught = true; }
        check(caught && calls == 1 && rightCalls == 0);
        check(!caught()); check(calls == 2);
        caught = false; try { value(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { condition(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { local(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { assigned(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { negated(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { conditional(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { new TestValue(null).get(); } catch (NullPointerException ex) { caught = true; } check(caught);
        caught = false; try { Shadow.nativeValue(null); } catch (NullPointerException ex) { caught = true; } check(caught);
        check(Shadow.source());
        current = false; rightCalls = 0;
        check(!chain()); check(rightCalls == 0); check(orChain()); check(rightCalls == 1);
        current = true; check(chain()); check(rightCalls == 2); check(!negated()); check(condition()); check(local()); check(assigned());
        caught = false; int old = calls;
        try { throwing(); } catch (IllegalStateException ex) { caught = true; }
        check(caught && calls == old + 1);
        System.out.println(0);
    }
}
