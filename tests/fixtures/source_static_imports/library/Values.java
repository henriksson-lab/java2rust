package library;
import static library.Util.EMPTY;
import java.util.ArrayList;
import java.util.List;

public final class Values {
    public static int initializations;
    private final List<String> values = new ArrayList<>();
    public static void noteInit() { initializations++; }
    public void add(String value) { values.add(value); }
    public void set(int index, String value) { values.set(index, value); }
    public String[] getValues() { return values.isEmpty() ? null : values.toArray(EMPTY); }
}
