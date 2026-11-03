public class AnonymousStaticLexicalScopeProbe {
    interface Read { int get(int calls); }
    public static void main(String[] args) {
        Read left = LeftContainer.Counter.make();
        Object firstValue = left, secondValue = RightContainer.Counter.make();
        if (left.get(7) != 8) throw new AssertionError("parameter shadow");
        if (!firstValue.equals(null) || !secondValue.equals(null)) throw new AssertionError("dispatch");
        if (LeftContainer.Counter.count() != 1 || RightContainer.Counter.count() != 1L) throw new AssertionError("lexical fields");
        if (!firstValue.getClass().getName().equals("LeftContainer$Counter$1")) throw new AssertionError("left class");
        if (!secondValue.getClass().getName().equals("RightContainer$Counter$1")) throw new AssertionError("right class");
        System.out.println("0");
    }
}
class LeftContainer { static class Counter {
    static int calls;
    static int count() { return calls; }
    static AnonymousStaticLexicalScopeProbe.Read make() {
        return new AnonymousStaticLexicalScopeProbe.Read() {
            public int get(int calls) { calls++; return calls; }
            public boolean equals(Object other) {
                { int calls = 40; calls++; if (calls != 41) return false; }
                calls++;
                return other == null;
            }
        };
    }
}}
class RightContainer { static class Counter {
    static long calls;
    static long count() { return calls; }
    static Object make() {
        return new Object() { public boolean equals(Object other) { calls++; return other == null; } };
    }
}}
