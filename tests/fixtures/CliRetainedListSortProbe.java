import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;

public class CliRetainedListSortProbe {
    static class Item {
        int key;
        Item(int key) { this.key = key; }
    }
    static List<Item> active;
    static int calls;
    static int comparatorEffects;
    static void check(boolean value) { if (!value) throw new IllegalStateException("sort contract"); }
    static int compare(Item a, Item b) {
        calls++;
        check(active.size() == 3);
        return Integer.compare(a.key, b.key);
    }
    static int compareKey(Item a, Item b) { return Integer.compare(a.key, b.key); }
    static Comparator<Item> comparator() { comparatorEffects++; return CliRetainedListSortProbe::compareKey; }
    static int failCompare(Item a, Item b) { throw new IllegalArgumentException("sort sentinel"); }
    public static int run() {
        Item first = new Item(2);
        Item equal = new Item(2);
        Item small = new Item(1);
        active = new ArrayList<Item>();
        active.add(first); active.add(small); active.add(equal);
        List<Item> alias = active;
        Iterator<Item> old = alias.iterator();
        Collections.sort(active, CliRetainedListSortProbe::compare);
        check(calls > 0 && alias == active);
        check(alias.get(0) == small && alias.get(1) == first && alias.get(2) == equal);
        boolean invalid = false;
        try { old.next(); } catch (ConcurrentModificationException expected) { invalid = true; }
        check(invalid);
        List<Item> linked = new LinkedList<Item>(); linked.add(first); linked.add(small);
        Iterator<Item> live = linked.iterator();
        linked.sort(CliRetainedListSortProbe::compareKey);
        check(live.next() == small && linked.get(1) == first);
        Item[] array = new Item[] { first, small };
        List<Item> backed = Arrays.asList(array);
        Iterator<Item> arrayCursor = backed.iterator();
        Collections.sort(backed, CliRetainedListSortProbe::compareKey);
        check(array[0] == small && array[1] == first && arrayCursor.next() == small);
        List<Item> empty = Collections.emptyList();
        Collections.sort(empty, CliRetainedListSortProbe::failCompare);
        Collections.sort(Collections.singletonList(first), CliRetainedListSortProbe::failCompare);
        List<Item> readonly = Collections.unmodifiableList(new ArrayList<Item>());
        boolean rejected = false;
        try { readonly.sort(CliRetainedListSortProbe::failCompare); } catch (UnsupportedOperationException expected) { rejected = true; }
        check(rejected);
        List<Item> natural = new ArrayList<Item>(); natural.add(first);
        Collections.sort(natural, null);
        natural.add(small);
        boolean cast = false;
        try { natural.sort(null); } catch (ClassCastException expected) { cast = true; }
        check(cast);
        List<Item> missing = null;
        boolean npe = false;
        try { missing.sort(comparator()); } catch (NullPointerException expected) { npe = true; }
        check(npe && comparatorEffects == 1);
        boolean sentinel = false;
        try { backed.sort(CliRetainedListSortProbe::failCompare); } catch (IllegalArgumentException expected) { sentinel = true; }
        check(sentinel);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
