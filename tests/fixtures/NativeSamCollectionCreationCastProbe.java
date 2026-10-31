import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.Map;
import java.util.function.ToIntBiFunction;
public class NativeSamCollectionCreationCastProbe {
    interface Base { int read(int offset); }
    interface Child extends Base { }
    static class Counter implements Child {
        int count;
        public int read(int offset) { return ++count + offset; }
    }
    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        List<ToIntBiFunction<Child, Integer>> values = new ArrayList<>();
        values.add((ToIntBiFunction<Child, Integer>) Base::read);
        if (counter.count != 0) return 1;
        if (values.get(0).applyAsInt(child, 10) != 11 || counter.count != 1) return 2;
        try { values.get(0).applyAsInt(child, null); return 3; }
        catch (NullPointerException expected) { }
        if (counter.count != 1) return 4;
        ListIterator<ToIntBiFunction<Child, Integer>> cursor = values.listIterator();
        cursor.next();
        cursor.set((ToIntBiFunction<Child, Integer>) Base::read);
        if (values.get(0).applyAsInt(child, 20) != 22 || counter.count != 2) return 5;
        Map<String, ToIntBiFunction<Child, Integer>> map = new HashMap<>();
        map.put("key", (ToIntBiFunction<Child, Integer>) Base::read);
        for (Map.Entry<String, ToIntBiFunction<Child, Integer>> entry : map.entrySet()) {
            entry.setValue((ToIntBiFunction<Child, Integer>) Base::read);
            if (entry.getValue().applyAsInt(child, 30) != 33 || counter.count != 3) return 6;
            try { entry.getValue().applyAsInt(child, null); return 7; }
            catch (NullPointerException expected) { }
        }
        if (counter.count != 3) return 8;
        Iterator<ToIntBiFunction<Child, Integer>> iterator = map.values().iterator();
        ToIntBiFunction<Child, Integer> escaped = iterator.next();
        map.clear();
        if (escaped.applyAsInt(child, 40) != 44 || counter.count != 4 || !map.isEmpty()) return 9;
        try { escaped.applyAsInt(child, null); return 10; }
        catch (NullPointerException expected) { }
        if (counter.count != 4) return 11;
        values.add((source, offset) -> offset == null ? -100 : source.read(offset));
        if (values.get(1).applyAsInt(child, null) != -100 || counter.count != 4) return 12;
        if (values.get(1).applyAsInt(child, 50) != 55 || counter.count != 5) return 13;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
