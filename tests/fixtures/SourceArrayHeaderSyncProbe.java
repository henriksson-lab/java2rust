public class SourceArrayHeaderSyncProbe {
    static Cell published;
    static Object[] values;
    static int calls;
    static final class Cell {
        String name;
        Cell peer;
        Cell(String value) { name = value; published = this; }
        String label() { return name; }
        public String toString() {
            calls++;
            return peer == null ? name : peer.label();
        }
    }
    static final class Failing {
        Failing() { calls++; throw new IllegalStateException("ctor"); }
    }
    static Object read() { return values[0]; }
    public static int run() {
        values = new Object[]{new Cell("one"), null};
        if (published != values[0]) return 1;
        Cell cell = (Cell) read();
        cell.peer = cell;
        Object[] copy = values.clone();
        if (copy == values || copy[0] != cell || copy[1] != null) return 2;
        if (!String.format("%s/%<s", values).equals("one/one")) return 3;
        if (calls != 2) return 4;
        cell.name = "changed";
        if (!String.format("%s", read()).equals("changed")) return 5;
        if (calls != 3 || !published.name.equals("changed")) return 6;
        if (!read().getClass().getName().equals("SourceArrayHeaderSyncProbe$Cell")) return 7;
        if (!values.getClass().getName().equals("[Ljava.lang.Object;")) return 8;
        try {
            Object[] abandoned = {new Cell("published"), new Failing(), new Cell("late")};
            return 9;
        } catch (IllegalStateException expected) {
            if (!expected.getMessage().equals("ctor")) return 10;
        }
        if (calls != 4 || !published.name.equals("published")) return 11;
        if (values[0] != cell) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
