public class HeaderFlowAliasProbe {
    String[] value;
    HeaderFlowAliasProbe(String[] value) { this.value = value; }
    String[] source() { return value; }
    String[] copy() {
        String[] source = source();
        String[] target = null;
        if (source != null) { target = source; }
        return target;
    }
    public static int run() {
        HeaderFlowAliasProbe absent = new HeaderFlowAliasProbe(null);
        if (absent.copy() != null) return 1;
        String[] original = {"one", null};
        HeaderFlowAliasProbe present = new HeaderFlowAliasProbe(original);
        String[] copy = present.copy();
        if (copy != original || copy != present.source()) return 2;
        copy[0] = "two";
        if (!original[0].equals("two") || present.source()[0] != original[0]) return 3;
        original[1] = "tail";
        if (copy[1] != original[1]) return 4;
        present.value = null;
        if (present.copy() != null || copy != original || !copy[1].equals("tail")) return 5;
        String[] empty = {};
        present.value = empty;
        String[] emptyCopy = present.copy();
        if (emptyCopy != empty || emptyCopy.length != 0 || copy == emptyCopy) return 6;
        present.value = original;
        if (present.copy() != copy) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
