import java.util.function.Supplier;

public final class ThrowableCapturedHeaderProbe {
    static Supplier<Object> escaped(IllegalStateException original, IllegalArgumentException suppressed) {
        return () -> { original.addSuppressed(suppressed); throw original; };
    }
    public static int run() {
        IllegalStateException original = new IllegalStateException("original");
        IllegalArgumentException first = new IllegalArgumentException("first");
        IllegalArgumentException second = new IllegalArgumentException("second");
        IllegalArgumentException third = new IllegalArgumentException("third");
        Supplier<Object> throwing = escaped(original, first);
        Supplier<Object> other = escaped(original, third);
        try { throwing.get(); return 1; }
        catch (IllegalStateException caught) {
            if (caught != original) return 2;
            caught.addSuppressed(second);
        }
        if (original.getSuppressed().length != 2) return 3;
        try { throwing.get(); return 4; }
        catch (IllegalStateException caught) { if (caught != original) return 5; }
        if (original.getSuppressed().length != 3) return 6;
        try { other.get(); return 7; }
        catch (IllegalStateException caught) { if (caught != original) return 8; }
        Throwable[] all = original.getSuppressed();
        if (all.length != 4 || all[0] != first || all[1] != second || all[2] != first || all[3] != third) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
