public class SourceArrayInterfaceHeaderProbe {
    interface Read { String label(); }
    static final class Cell implements Read {
        String name;
        Cell(String value) { name = value; }
        public String label() { return name; }
        public String toString() { return label(); }
    }
    public static int run() {
        Cell cell = new Cell("one");
        Object[] concrete = {cell};
        Read view = cell;
        Object[] erased = {view, null};
        if (erased[0] != cell || erased[0] != concrete[0] || erased[1] != null) return 1;
        Read recovered = (Read) erased[0];
        cell.name = "changed";
        if (!recovered.label().equals("changed")) return 2;
        if (!String.format("%s", erased[0]).equals("changed")) return 3;
        if (!erased[0].getClass().getName().equals("SourceArrayInterfaceHeaderProbe$Cell")) return 4;
        try {
            Object wrong = "wrong";
            Read invalid = (Read) wrong;
            return 5;
        } catch (ClassCastException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
