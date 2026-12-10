import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import org.broadinstitute.hellbender.utils.CompressedDataList;

public final class GatkCompressedDataListOracle {
    private static List<Integer> read(Iterator<Integer> cursor) {
        List<Integer> values = new ArrayList<>();
        while (cursor.hasNext()) {
            values.add(cursor.next());
        }
        return values;
    }

    public static void main(String[] args) {
        CompressedDataList<Integer> values = new CompressedDataList<>();
        Map<Integer, Integer> counts = values.getValueCounts();
        Iterator<Integer> empty = values.iterator();
        System.out.println("empty=" + values.isEmpty() + "|" + empty.hasNext() + "|" + empty.next());
        values.add(8, 2);
        values.add(-2);
        values.add(8);
        values.add(0, 2);
        CompressedDataList<Integer> more = new CompressedDataList<>();
        more.add(8, 2);
        more.add(3);
        values.add(more);
        System.out.println("counts=" + counts.get(-2) + "|" + counts.get(0) + "|" + counts.get(8));
        System.out.println("text=" + values);
        Iterator<Integer> cursor = values.iterator();
        System.out.println("iteration=" + read(cursor));
        System.out.println("exhausted=" + cursor.hasNext() + "|" + cursor.next() + "|" + cursor.next());
        try {
            cursor.remove();
            throw new AssertionError("iterator.remove() succeeded");
        } catch (UnsupportedOperationException ex) {
            System.out.println("remove=UnsupportedOperationException");
        }
        counts.put(0, 1);
        System.out.println("repeat=" + read(values.iterator()));
        System.out.println("liveCounts=" + (counts == values.getValueCounts()));
    }
}
