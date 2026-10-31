import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

public class MapViewCallbackProbe {
    static class Item {
        int value;
        Item(int value) { this.value = value; }
    }
    static final Map<String, List<Item>> ROWS = new HashMap<>();
    static Map<String, List<Item>> source() { return ROWS; }
    static List<Item> collect() {
        List<Item> result = new ArrayList<>();
        source().values().forEach(row -> result.addAll(row));
        return result;
    }
    static Consumer<List<Item>> action(List<Item> target, Item added, int[] calls) {
        return row -> {
            calls[0]++;
            if (ROWS.size() != 1) throw new IllegalStateException("parent map access");
            row.add(added);
            target.addAll(row);
        };
    }
    public static int run() {
        ROWS.clear();
        Item first = new Item(7);
        Item second = new Item(9);
        List<Item> row = new ArrayList<>();
        row.add(first);
        ROWS.put("one", row);
        List<Item> copied = collect();
        if (copied == row || copied.size() != 1 || copied.get(0) != first) return 1;
        copied.get(0).value = 11;
        if (first.value != 11) return 2;
        List<Item> target = new ArrayList<>();
        int[] calls = {0};
        Consumer<List<Item>> escaped = action(target, second, calls);
        source().values().forEach(escaped);
        if (calls[0] != 1 || row.size() != 2 || target.size() != 2 || copied.size() != 1) return 3;
        if (row.get(1) != second || target.get(0) != first || target.get(1) != second) return 4;
        try {
            source().values().forEach(value -> { calls[0]++; throw new IllegalStateException("stop"); });
            return 5;
        } catch (IllegalStateException expected) {
            if (!expected.getMessage().equals("stop") || calls[0] != 2) return 6;
        }
        ROWS.clear();
        ROWS.put("null", null);
        source().values().forEach(value -> {
            if (value != null) throw new IllegalStateException("null view element");
            calls[0]++;
        });
        if (calls[0] != 3) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
