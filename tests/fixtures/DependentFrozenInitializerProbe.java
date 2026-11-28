
class DependentFrozenInitializerProbe {
    int[] values = make(); final int aliasLength = values.length;
    DependentFrozenInitializerProbe() {}
    static int[] make() { return new int[] { 4 }; }
    static int run() {
        DependentFrozenInitializerProbe probe = new DependentFrozenInitializerProbe();
        int[] alias = probe.values;
        alias[0] = 9;
        if (probe.aliasLength != 1) return 1; return probe.values[0] - 9;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
