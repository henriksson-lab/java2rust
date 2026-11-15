package arrayfactory;
import java.util.Comparator;
import java.util.function.IntFunction;
import java.io.File;
public class CastArrayFactoryAudit {
    public static int run() {
        IntFunction<Comparator<File>[]> factory = (IntFunction<Comparator<File>[]>) Comparator[]::new;
        Comparator<File>[] array = factory.apply(2);
        if (array.length != 2 || array[0] != null || array[1] != null) return 1;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
