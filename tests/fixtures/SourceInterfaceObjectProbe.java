class SourceInterfaceObjectProbe {
    interface Left { }
    interface Right { }
    interface Both extends Left, Right { }
    interface Generic<T> { }
    static class Item implements Both {
        int comparisons;
        public boolean equals(Object value) { comparisons++; return value == this; }
        public int hashCode() { return 41; }
        public String toString() { return "item"; }
    }
    static class GenericItem implements Generic<String> { }
    static class Failing implements Both {
        public int hashCode() { throw new IllegalArgumentException("hash"); }
    }
    static Both source(Item item, int[] calls) { calls[0]++; return item; }
    static <T> String genericClass(Generic<T> value) { return value.getClass().getName(); }
    public static boolean same(Object erased, Both value) { return erased.equals(value); }
    static int run() {
        Item item = new Item();
        Both view = item;
        int[] calls = {0};
        if (source(item, calls).hashCode() != 41 || calls[0] != 1) return 1;
        if (!source(item, calls).getClass().equals(item.getClass()) || calls[0] != 2) return 2;
        Both alias = view;
        if (alias.hashCode() != item.hashCode()) return 3;
        Generic<String> generic = new GenericItem();
        if (!genericClass(generic).equals("SourceInterfaceObjectProbe$GenericItem")) return 4;
        Both failing = new Failing();
        try { failing.hashCode(); return 5; } catch (IllegalArgumentException expected) { }
        Both absent = null;
        try { absent.hashCode(); return 6; } catch (NullPointerException expected) { }
        try { absent.getClass(); return 7; } catch (NullPointerException expected) { }
        Object erased = view;
        if (!erased.equals(alias) || item.comparisons != 1) return 8;
        if (erased.equals(new Item()) || item.comparisons != 2) return 9;
        if (erased.equals(null) || item.comparisons != 3) return 10;
        Object absentObject = null;
        try { absentObject.equals(source(item, calls)); return 11; }
        catch (NullPointerException expected) { }
        if (calls[0] != 3 || item.comparisons != 3) return 12;
        if (!same(erased, alias) || item.comparisons != 4) return 13;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
