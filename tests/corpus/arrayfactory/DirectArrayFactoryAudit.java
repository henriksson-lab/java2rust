package arrayfactory;
import java.util.function.IntFunction;
import java.util.function.IntConsumer;
public class DirectArrayFactoryAudit {
    static int births;
    static class Item { Item() { births++; } }
    interface Make { Item[] apply(int size); }
    public static int run() {
        IntFunction<String[]> factory = String[]::new;
        String[] first = factory.apply(2);
        if (first == null || first.length != 2 || first[0] != null || first[1] != null) return 1;
        if (first == factory.apply(2)) return 2;
        try { factory.apply(-1); return 3; } catch (NegativeArraySizeException expected) { }
        Make items = Item[]::new;
        Item[] made = items.apply(2);
        if (births != 0 || made.length != 2 || made[0] != null) return 4;
        IntFunction<int[]> ints = int[]::new;
        if (ints.apply(2)[1] != 0) return 5;
        IntFunction<String[][]> rows = String[][]::new;
        if (rows.apply(2)[0] != null) return 6;
        IntConsumer discard = String[]::new;
        discard.accept(2);
        try { discard.accept(-1); return 7; } catch (NegativeArraySizeException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
