import java.util.function.IntSupplier;
public class ReferenceAdapterRuntimeProbe {
    interface IntGet { int get(); }
    static int calls;
    static java.lang.Integer nullValue() { ++calls; return null; }
    static Integer value() { ++calls; return 41; }
    static int invoke(IntSupplier supplier) { return supplier.getAsInt(); }
    static int invokeSource(IntGet supplier) { return supplier.get(); }
    static int unused(IntSupplier supplier) { return 17; }
    static IntSupplier escaped() { return ReferenceAdapterRuntimeProbe::nullValue; }
    public static int run() {
        if (unused(ReferenceAdapterRuntimeProbe::nullValue) != 17 || calls != 0) return 1;
        try { invoke(ReferenceAdapterRuntimeProbe::nullValue); return 2; }
        catch (NullPointerException expected) { }
        if (calls != 1) return 3;
        try { invokeSource((IntGet) ReferenceAdapterRuntimeProbe::nullValue); return 4; }
        catch (NullPointerException expected) { }
        if (calls != 2) return 5;
        if (invoke(ReferenceAdapterRuntimeProbe::value) != 41 || calls != 3) return 6;
        if (invokeSource(ReferenceAdapterRuntimeProbe::value) != 41 || calls != 4) return 7;
        if (invoke((IntSupplier) ReferenceAdapterRuntimeProbe::value) != 41 || calls != 5) return 8;
        IntSupplier retained = escaped();
        if (calls != 5) return 9;
        try { invoke(retained); return 10; }
        catch (NullPointerException expected) { }
        if (calls != 6) return 11;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
