import java.util.ArrayList;
import java.util.List;

public class TypedBulkSourceReturnProbe {
    static final class Source {
        final List<String> values = new ArrayList<>();
        List<String> getValues() { return values; }
    }

    static String[] collect(List<Source> sources, Source wanted) {
        List<String> values = new ArrayList<>();
        for (Source source : sources) {
            if (source == wanted) values.addAll(source.getValues());
        }
        return values.toArray(new String[0]);
    }

    static int run() {
        Source first = new Source();
        Source other = new Source();
        String header = new String("first");
        first.getValues().add(header);
        first.getValues().add(null);
        other.getValues().add("excluded");
        List<Source> sources = new ArrayList<>();
        sources.add(first);
        sources.add(other);
        sources.add(first);
        String[] snapshot = collect(sources, first);
        if (snapshot.length != 4 || snapshot[0] != header || snapshot[1] != null
                || snapshot[2] != header || snapshot[3] != null) return 1;
        first.getValues().set(0, "changed");
        first.getValues().add("tail");
        if (snapshot.length != 4 || snapshot[0] != header || snapshot[2] != header) return 2;
        String[] next = collect(sources, first);
        if (next == snapshot || next.length != 6 || !"changed".equals(next[0])
                || next[1] != null || !"tail".equals(next[2])
                || !"changed".equals(next[3]) || next[4] != null
                || !"tail".equals(next[5])) return 3;
        snapshot[0] = "result-only";
        if (!"changed".equals(first.getValues().get(0))) return 4;
        if (collect(sources, null).length != 0) return 5;
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println("typed-bulk-source-return:ok");
    }
}
