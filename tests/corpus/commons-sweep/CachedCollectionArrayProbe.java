package sweep.arrays;

import static sweep.arrays.CachedArrayConstants.EMPTY_STRINGS;
import java.util.ArrayList;
import java.util.List;

class CachedArrayConstants {
    static final String[] EMPTY_STRINGS = {};
}

class CachedArrayCell {
    int value;
    CachedArrayCell(int value) { this.value = value; }
}

class CachedArrayChild extends CachedArrayCell {
    CachedArrayChild(int value) { super(value); }
}

public class CachedCollectionArrayProbe {
    static final CachedArrayCell[] EMPTY_CELLS = {};
    static final int[][] EMPTY_GRID = {};
    final List<CachedArrayCell> cells = new ArrayList<>();
    final List<String> words = new ArrayList<>();
    final List<int[]> vectors = new ArrayList<>();

    CachedArrayCell[] snapshot() { return cells.toArray(EMPTY_CELLS); }
    String[] text() { return words.toArray(EMPTY_STRINGS); }
    int[][] grid() { return vectors.toArray(EMPTY_GRID); }

    public static int run() {
        CachedCollectionArrayProbe owner = new CachedCollectionArrayProbe();
        if (owner.snapshot() != EMPTY_CELLS || owner.text() != EMPTY_STRINGS) return 1;
        CachedArrayCell cell = new CachedArrayCell(4);
        owner.cells.add(cell);
        owner.cells.add(null);
        CachedArrayChild child = new CachedArrayChild(12);
        owner.cells.add(child);
        CachedArrayCell[] first = owner.snapshot();
        CachedArrayCell[] second = owner.snapshot();
        if (first == EMPTY_CELLS || first == second || first.length != 3 || first[0] != cell || first[1] != null || first[2] != child) return 2;
        if (first.getClass() != CachedArrayCell[].class || EMPTY_CELLS.getClass() != CachedArrayCell[].class) return 9;
        first[0].value = 9;
        if (cell.value != 9 || second[0].value != 9) return 3;
        second[2].value = 17;
        if (child.value != 17) return 10;
        first[0] = null;
        if (owner.cells.get(0) != cell || second[0] != cell) return 4;
        String word = new String("word");
        owner.words.add(word);
        String[] text = owner.text();
        if (text == EMPTY_STRINGS || text.length != 1 || text[0] != word) return 5;
        text[0] = "changed";
        if (owner.words.get(0) != word) return 6;
        owner.cells.clear();
        owner.words.clear();
        if (owner.snapshot() != EMPTY_CELLS || owner.text() != EMPTY_STRINGS) return 7;
        if (second[0] != cell || second.length != 3) return 8;
        if (owner.grid() != EMPTY_GRID) return 11;
        int[] vector = new int[] {3};
        owner.vectors.add(vector);
        int[][] grid = owner.grid();
        if (grid == EMPTY_GRID || grid.length != 1 || grid[0] != vector) return 12;
        grid[0][0] = 8;
        if (vector[0] != 8) return 13;
        if (grid.getClass() != int[][].class || EMPTY_GRID.getClass() != int[][].class) return 14;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
