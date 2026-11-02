public class SourceReboundReceiverProbe {
    static class Cell {
        int n;
        Cell(int value) { n = value; }
        int add(int x) { return n + x; }
        int pair(int x, int y) { return n + x + y; }
    }
    static int one() {
        Cell p = new Cell(1);
        int out = p.add((p = new Cell(9)).n);
        if (out != 10 || p.n != 9) return 1;
        return 0;
    }
    static int two() {
        Cell p = new Cell(1);
        int out = p.pair(p.n, (p = new Cell(9)).n);
        if (out != 11 || p.n != 9) return 2;
        return 0;
    }
    static int directReturn() {
        Cell p = new Cell(1);
        return p.add((p = new Cell(9)).n);
    }
    public static void main(String[] args) {
        if (one() != 0 || two() != 0 || directReturn() != 10) throw new AssertionError();
        System.out.println(0);
    }
}
