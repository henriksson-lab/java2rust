package arrayfactory;
import java.util.stream.Stream;
public class ArrayFactoryHygieneAudit {
    public static int run() {
        int __java_generated_source = 4;
        int __java_generator = 5;
        String[] values = Stream.of("x").toArray(n -> {
            if (__java_generated_source != 4 || __java_generator != 5) throw new AssertionError();
            return new String[n];
        });
        return values.length == 1 && values[0].equals("x") ? 0 : 1;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
