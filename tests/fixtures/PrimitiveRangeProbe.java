import java.util.ArrayList;
import java.util.List;
import java.util.stream.IntStream;

public class PrimitiveRangeProbe {
    private static int observed;

    private static void record(int index) {
        observed = observed * 10 + index + 1;
    }

    public static int run() {
        List<Integer> items = new ArrayList<>();
        items.add(4);
        items.add(5);
        items.add(6);
        int[] values = IntStream.range(0, items.size()).toArray();
        if (values.length != 3 || values[0] != 0 || values[2] != 2) return 1;
        if (IntStream.range(3, items.size()).toArray().length != 0) return 2;
        observed = 0;
        IntStream.range(0, items.size()).forEach(index -> record(index));
        if (observed != 123) return 3;
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
