public final class SharedPrimitiveArrayObjectProbe {
    static Object through(Object value) { return value; }
    public static int run() {
        // Object storage selects the original owning header at this birth.
        Object erased = new int[] {7, 8};
        Object copied = through(erased);
        int[] recovered = (int[]) copied;
        if (copied != erased || erased != recovered || recovered != erased) return 1;
        recovered[0] = 9;
        if (((int[]) erased)[0] != 9) return 2;
        Object[] store = {erased};
        if (store[0] != recovered || recovered != store[0]) return 3;
        if (erased == new int[] {9, 8}) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
