package refprobe;
import java.util.function.*;
import java.util.Comparator;
import java.nio.file.*;
public class RefProbe {
    private int total;
    public RefProbe(int start) { total = start; }
    public RefProbe add(String value) { total += Integer.parseInt(value); return this; }
    public int get() { return total; }
    public Consumer<String> bound() { return this::add; }
    public static Function<String,Integer> parser() { return Integer::parseInt; }
    public static Supplier<String> empty() { return String::new; }
    public static Function<String,String> concat(String prefix) { return prefix::concat; }
    public static Comparator<Integer> compare() { return Integer::compareTo; }
    public static Loader loader() { return Class::forName; }
    public static Function<String,Path> path() { return Paths::get; }
}
