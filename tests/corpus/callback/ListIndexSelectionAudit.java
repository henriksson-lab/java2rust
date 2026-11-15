package listindexselection;

import java.util.ArrayList;
import java.util.List;
import java.util.LinkedList;
import java.util.Queue;

public class ListIndexSelectionAudit {
    static class Item {
        int value;
        Item(int value) { this.value = value; }
    }
    static int calls;
    static int next() { calls++; return 0; }
    static boolean removeThroughQueue(LinkedList<Integer> values) {
        Queue<Integer> alias = values;
        return alias.remove(0);
    }

    public static int run() {
        calls = 0;
        Item first = new Item(3);
        Item second = new Item(5);
        List<Item> values = new ArrayList<Item>();
        values.add(first);
        values.add(second);
        Item removed = values.remove(next());
        if (calls != 1 || removed != first || values.size() != 1 || values.get(0) != second) return 1;
        removed.value = 9;
        if (first.value != 9) return 2;
        try {
            values.remove(-1);
            return 3;
        } catch (IndexOutOfBoundsException expected) {
            if (values.size() != 1 || values.get(0) != second) return 4;
        }
        values.add(null);
        Item wasNull = values.remove(1);
        if (wasNull != null || values.size() != 1) return 5;
        List<Item> alias = values;
        Item last = alias.remove((byte) 0);
        if (last != second || !values.isEmpty()) return 6;
        List<Item> absent = null;
        try {
            absent.remove(next());
            return 7;
        } catch (NullPointerException expected) {
            if (calls != 2 || !values.isEmpty()) return 8;
        }
        LinkedList<Integer> empty = new LinkedList<Integer>();
        if (removeThroughQueue(empty)) return 9;
        try {
            empty.remove(0);
            return 10;
        } catch (IndexOutOfBoundsException expected) {
            if (!empty.isEmpty()) return 11;
        }
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
