import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class MapViewCopyProbe {
    static class Item {
        int value;
        Item(int value) { this.value = value; }
    }
    final Map<String, Item> items = new HashMap<>();
    int calls;
    Map<String, Item> source() { calls++; return items; }
    List<Item> copy() { return new ArrayList<>(source().values()); }
    List<Item> copyField() { return new ArrayList<>(items.values()); }
    public static int run() {
        MapViewCopyProbe owner = new MapViewCopyProbe();
        Item item = new Item(7);
        owner.items.put("first", item);
        List<Item> copied = owner.copy();
        List<Item> alias = copied;
        Collection<Item> live = owner.items.values();
        if (owner.calls != 1 || copied.size() != 1 || copied.get(0) != item) return 1;
        owner.items.put("second", new Item(9));
        if (copied.size() != 1 || live.size() != 2) return 2;
        copied.get(0).value = 12;
        if (item.value != 12 || owner.items.get("first").value != 12) return 3;
        alias.clear();
        if (!copied.isEmpty() || owner.items.size() != 2 || live.size() != 2) return 4;
        List<Item> fieldCopy = owner.copyField();
        List<String> keyCopy = new ArrayList<>(owner.items.keySet());
        owner.items.clear();
        if (fieldCopy.size() != 2 || keyCopy.size() != 2 || !live.isEmpty()) return 5;
        MapViewCopyProbe nullable = new MapViewCopyProbe();
        nullable.items.put("null", null);
        List<Item> nullCopy = nullable.copyField();
        nullable.items.clear();
        if (nullCopy.size() != 1 || nullCopy.get(0) != null) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
