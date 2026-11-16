import java.util.*;

public class CliSourceProducedStreamProbe {
    static final class Entry {
        final String since;
        int calls;
        Entry(String since) { this.since = since; }
        String getSince() { calls++; return since; }
    }
    static final class Entries {
        final Collection<Entry> values;
        int calls;
        Entries(Collection<Entry> values) { this.values = values; }
        Collection<Entry> getOptions() { calls++; return values; }
    }
    static int width(Entries options, int minimum) {
        return options.getOptions().stream()
            .map(o -> o.getSince() == null ? minimum : o.getSince().length())
            .max(Integer::compareTo).orElse(minimum);
    }
    public static int run() {
        Entry absent = new Entry(null);
        Entry longer = new Entry("2.3.456");
        Entry empty = new Entry("");
        Entries values = new Entries(Arrays.asList(absent, longer, empty));
        if (width(values, 3) != 7) return 1;
        if (values.calls != 1 || absent.calls != 1 || longer.calls != 2 || empty.calls != 2) return 2;
        if (width(values, 10) != 10 || values.calls != 2) return 3;
        if (absent.calls != 2 || longer.calls != 4 || empty.calls != 4) return 4;
        Entries noValues = new Entries(new ArrayList<Entry>());
        if (width(noValues, 4) != 4 || noValues.calls != 1) return 5;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
