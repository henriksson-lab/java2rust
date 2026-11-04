import java.util.ArrayList;
import java.util.List;

public class TypedBulkReferenceAliasingProbe {
    static final class Cell {
        int value;
        Cell(int value) { this.value = value; }
    }

    static int run() {
        List<String> inner = new ArrayList<>();
        inner.add("first");
        List<List<String>> source = new ArrayList<>();
        source.add(inner);
        source.add(null);
        List<List<String>> target = new ArrayList<>();
        target.addAll(source);
        if (target == source || target.get(0) != inner || target.get(1) != null) return 1;
        target.get(0).add("target");
        source.get(0).set(0, "source");
        if (inner.size() != 2 || !"source".equals(target.get(0).get(0))) return 2;
        target.add(new ArrayList<String>());
        if (source.size() != 2) return 3;

        int[] row = new int[] { 4, 5 };
        List<int[]> arrays = new ArrayList<>();
        arrays.add(row);
        arrays.add(null);
        List<int[]> arrayCopy = new ArrayList<>();
        arrayCopy.addAll(arrays);
        if (arrayCopy == arrays || arrayCopy.get(0) != row || arrayCopy.get(1) != null) return 4;
        arrayCopy.get(0)[0] = 9;
        if (arrays.get(0)[0] != 9 || row[0] != 9) return 5;

        Cell cell = new Cell(7);
        List<Cell> cells = new ArrayList<>();
        cells.add(cell);
        cells.add(null);
        cells.add(new Cell(11));
        List<Cell> cellCopy = new ArrayList<>();
        cellCopy.addAll(cells);
        if (cellCopy == cells || cellCopy.get(0) != cell || cellCopy.get(1) != null
                || cellCopy.get(2) != cells.get(2)) return 6;
        cellCopy.get(0).value = 17;
        cells.get(2).value = 21;
        if (cell.value != 17 || cellCopy.get(2).value != 21) return 7;
        cellCopy.remove(0);
        if (cells.size() != 3 || cells.get(0) != cell) return 8;

        try {
            target.addAll((List<List<String>>) null);
            return 9;
        } catch (NullPointerException expected) {
            if (target.size() != 3) return 10;
        }
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println("typed-bulk-reference-aliasing:ok");
    }
}
