import java.util.Iterator;
import java.util.NoSuchElementException;

public class ConditionalIteratorProbe {
    private static class Single implements Iterator<int[]> {
        private boolean available = true;
        public boolean hasNext() { return available; }
        public int[] next() {
            if (!available) throw new NoSuchElementException();
            available = false;
            return new int[] {7};
        }
        public void remove() { throw new UnsupportedOperationException(); }
    }
    private static class Counting implements Iterator<int[]> {
        private int position;
        private final int limit;
        Counting(int limit) {
            if (limit < 0) throw new IllegalArgumentException();
            this.limit = limit;
        }
        public boolean hasNext() { return position < limit; }
        public int[] next() {
            if (!hasNext()) throw new NoSuchElementException();
            return new int[] {position++};
        }
        public void remove() { throw new UnsupportedOperationException(); }
    }
    public static Iterator<int[]> choose(boolean single, int limit) {
        return single ? new Single() : new Counting(limit);
    }
    public static Iterator<int[]> direct(int limit) { return new Counting(limit); }
    public static int run() {
        Iterator<int[]> first = choose(true, -1);
        if (!first.hasNext() || first.next()[0] != 7 || first.hasNext()) return 1;
        Iterator<int[]> sequence = choose(false, 3);
        Iterator<int[]> alias = sequence;
        if (sequence.next()[0] != 0 || alias.next()[0] != 1 || sequence.next()[0] != 2) return 2;
        if (alias.hasNext()) return 3;
        try { alias.next(); return 4; } catch (NoSuchElementException expected) { }
        try { alias.remove(); return 5; } catch (UnsupportedOperationException expected) { }
        try { choose(false, -1); return 6; } catch (IllegalArgumentException expected) { }
        try { direct(-1); return 7; } catch (IllegalArgumentException expected) { }
        if (direct(1).next()[0] != 0) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
