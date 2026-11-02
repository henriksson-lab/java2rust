public class SourceCallOrderProbe {
    static int effects;
    static class Cell {
        int state;
        Cell(int state) { this.state = state; }
        void two(String a, String b) { state = a.length() + b.length(); }
        int add(int x) { return state + x; }
        int read() { return state; }
        int bump(int x) { state += x; return state; }
        int pair(int x, int y) { state += x + y; return state; }
        private int pure(int x) { return x; }
        static int staticOnly(int x) { return x; }
    }
    static String text(String value, int digit) { effects = effects * 10 + digit; return value; }
    static int mark(int digit, int value) { effects = effects * 10 + digit; return value; }
    static int fail(int digit) { effects = effects * 10 + digit; throw new IllegalArgumentException("argument"); }
    static Cell missing(boolean fail) {
        effects = effects * 10 + 1;
        if (fail) throw new IllegalStateException("receiver");
        return null;
    }
    static void require(boolean value) { if (!value) throw new AssertionError(); }
    static int valueRoute(Cell receiver) { return receiver.add(mark(2, 7)); }
    public static void main(String[] args) {
        Cell absent = null;
        effects = 0;
        try { absent.two(text("a", 1), text("b", 2)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 12); }
        effects = 0;
        try { int value = absent.add(mark(3, 1)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 3); }
        effects = 0;
        try { absent.add(fail(4)); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { require(effects == 4); }
        effects = 0;
        try { missing(true).add(mark(2, 1)); throw new AssertionError(); }
        catch (IllegalStateException expected) { require(effects == 1); }
        effects = 0;
        try { missing(false).two(text("a", 2), text("b", 3)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 123); }
        effects = 0;
        try { valueRoute(absent); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 2); }
        effects = 0;
        try { absent.pure(mark(5, 9)); throw new AssertionError(); }
        catch (NullPointerException expected) { require(effects == 5); }
        effects = 0;
        require(absent.staticOnly(mark(6, 9)) == 9 && effects == 6);

        Cell present = new Cell(5);
        effects = 0;
        present.two(text("ab", 1), text("c", 2));
        require(effects == 12 && present.state == 3);
        effects = 0;
        require(valueRoute(present) == 10 && effects == 2);
        effects = 0;
        require(present.pure(mark(7, 4)) == 4 && effects == 7);
        require(present.bump(present.state) == 6);
        require(present.bump(present.read()) == 12);
        require(present.pair(present.bump(1), present.read()) == 39);
        require(present.state == 39);
        present = null;
        require(present == null);
        System.out.println(0);
    }
}
