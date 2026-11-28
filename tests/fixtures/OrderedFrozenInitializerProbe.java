
class OrderedFrozenInitializerProbe {
    int[] values = make();
    OrderedFrozenInitializerProbe() { if (values.length < 0) throw new IllegalArgumentException("body"); }
    static int[] make() { return new int[] { 4 }; }
    static int run() {
        OrderedFrozenInitializerProbe probe = new OrderedFrozenInitializerProbe();
        int[] alias = probe.values;
        alias[0] = 9;
        return probe.values[0] - 9;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
