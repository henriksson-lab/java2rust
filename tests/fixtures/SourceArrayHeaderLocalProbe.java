public class SourceArrayHeaderLocalProbe {
    static final class Cell {
        String name;
        int calls;
        Cell peer;
        Cell(String value) { name = value; }
        String label() { return name; }
        public String toString() {
            calls++;
            return peer == null ? name : peer.label();
        }
    }
    static Object read(Object[] values) { return values[0]; }
    public static int run() {
        Cell cell = new Cell("one");
        cell.peer = cell;
        Object[] values = {cell, new Cell("two"), null};
        Object[] copy = values.clone();
        if (read(values) != cell || copy[0] != cell || copy == values) return 1;
        if (values[2] != null || copy[2] != null) return 2;
        if (!String.format("%s/%<s/%s", values).equals("one/one/two")) return 3;
        if (cell.calls != 2) return 4;
        Cell recovered = (Cell) copy[0];
        recovered.name = "changed";
        if (recovered != cell || !cell.label().equals("changed")) return 5;
        if (!String.format("%s", read(values)).equals("changed")) return 6;
        if (cell.calls != 3) return 7;
        if (!read(values).getClass().getName().equals("SourceArrayHeaderLocalProbe$Cell")) return 8;
        if (!values.getClass().getName().equals("[Ljava.lang.Object;")) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
