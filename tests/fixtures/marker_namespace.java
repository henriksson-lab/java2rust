class Sync { static int tag() { return 1; } }
class Send { static int tag() { return 2; } }
class MarkerNamespaceProbe {
    static int[] values = new int[] {4};
    static java.util.function.IntSupplier source = () -> values[0];
    static int run() {
        if (Sync.tag() != 1 || Send.tag() != 2) return 1;
        if (source.getAsInt() != 4 || values[0] != 4) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
