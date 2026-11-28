import static java.lang.System.currentTimeMillis;
import java.util.function.LongSupplier;

public class NativeProcessClockProbe {
    public static long imported() { return currentTimeMillis(); }
    public static long direct() { return System.currentTimeMillis(); }
    public static long qualified() { return java.lang.System.currentTimeMillis(); }
    public static long callback() {
        LongSupplier clock = System::currentTimeMillis;
        return clock.getAsLong();
    }
    public static int run() {
        long first = imported();
        long second = direct();
        long third = qualified();
        long fourth = callback();
        if (first > second || second > third || third > fourth) return 1;
        return 0;
    }
}
