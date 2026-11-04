import java.util.ArrayList;
import java.util.List;

public class RequiredToNullableBulkCopyProbe {
    static final class Cell { int value; Cell(int value) { this.value = value; } }
    static List<String> strings(List<String> values) { return values; }
    static List<List<String>> nested(List<List<String>> values) { return values; }
    static List<int[]> arrays(List<int[]> values) { return values; }
    static List<Cell> cells(List<Cell> values) { return values; }

    public static void main(String[] args) {
        List<String> sourceStrings = new ArrayList<String>();
        sourceStrings.add("s");
        List<String> stringCopy = new ArrayList<String>();
        stringCopy.add(null);
        stringCopy.addAll(strings(sourceStrings));
        if (stringCopy == sourceStrings || stringCopy.size() != 2 || stringCopy.get(0) != null
                || stringCopy.get(1) != sourceStrings.get(0)) throw new AssertionError(1);
        sourceStrings.set(0, "changed");
        if (!"s".equals(stringCopy.get(1))) throw new AssertionError(2);
        System.out.println("strings:own-root:shared-header:null");

        List<String> inner = new ArrayList<String>();
        inner.add("first");
        List<List<String>> sourceNested = new ArrayList<List<String>>();
        sourceNested.add(inner);
        List<List<String>> nestedCopy = new ArrayList<List<String>>();
        nestedCopy.add(null);
        nestedCopy.addAll(nested(sourceNested));
        if (nestedCopy == sourceNested || nestedCopy.get(0) != null || nestedCopy.get(1) != inner) throw new AssertionError(3);
        nestedCopy.get(1).add("second");
        sourceNested.get(0).set(0, "mutated");
        if (inner.size() != 2 || !"mutated".equals(nestedCopy.get(1).get(0))) throw new AssertionError(4);
        nestedCopy.add(new ArrayList<String>());
        if (sourceNested.size() != 1) throw new AssertionError(5);
        System.out.println("nested:own-root:shared-child:null");

        int[] row = new int[] { 4, 5 };
        List<int[]> sourceArrays = new ArrayList<int[]>();
        sourceArrays.add(row);
        List<int[]> arrayCopy = new ArrayList<int[]>();
        arrayCopy.add(null);
        arrayCopy.addAll(arrays(sourceArrays));
        if (arrayCopy == sourceArrays || arrayCopy.get(0) != null || arrayCopy.get(1) != row) throw new AssertionError(6);
        arrayCopy.get(1)[0] = 9;
        if (sourceArrays.get(0)[0] != 9 || row[0] != 9) throw new AssertionError(7);
        System.out.println("arrays:own-root:shared-child:null");

        List<Cell> sourceCells = new ArrayList<Cell>();
        sourceCells.add(new Cell(7));
        sourceCells.add(new Cell(11));
        List<Cell> cellCopy = new ArrayList<Cell>();
        cellCopy.add(null);
        cellCopy.addAll(cells(sourceCells));
        if (cellCopy == sourceCells || cellCopy.get(0) != null
                || cellCopy.get(1) != sourceCells.get(0) || cellCopy.get(2) != sourceCells.get(1)) throw new AssertionError(8);
        cellCopy.get(1).value = 17;
        sourceCells.get(1).value = 21;
        if (sourceCells.get(0).value != 17 || cellCopy.get(2).value != 21) throw new AssertionError(9);
        cellCopy.remove(1);
        if (sourceCells.size() != 2 || sourceCells.get(0).value != 17) throw new AssertionError(10);
        System.out.println("cells:own-root:shared-child:null");
        System.out.println("required-to-nullable:ok");
    }
}
