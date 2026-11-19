import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
public final class ThrowableWildcardStoredGraphProbe {
    static final class Group { final Map<String,String> options = new LinkedHashMap<>(); }
    static final class Options {
        final List<Object> backing = new ArrayList<>();
        List<?> view() { return Collections.unmodifiableList(backing); }
    }
    static final class Failure extends Exception {
        final List<?> missing;
        final int count;
        Failure(List<?> items) {
            super("missing");
            missing = new ArrayList<>(items);
            count = createMessage(missing);
        }
        List<?> getMissing() { return missing; }
    }
    static int createMessage(List<?> values) {
        Object first = values.iterator().next();
        return first == null ? 0 : values.size();
    }
    public static int run() throws Exception {
        Options options = new Options();
        Group group = new Group();
        options.backing.add(group);
        options.backing.add("text");
        options.backing.add(null);
        Failure failure = new Failure(options.view());
        if (failure.count != 3) return 1;
        if (failure.getMissing().get(0) != group) return 2;
        if (failure.getMissing().get(2) != null) return 3;
        options.backing.add("after");
        if (failure.getMissing().size() != 3) return 4;
        group.options.put("changed", "yes");
        Group recovered = (Group)failure.getMissing().get(0);
        if (!recovered.options.get("changed").equals("yes")) return 5;
        recovered.options.put("alias", "shared");
        if (!group.options.get("alias").equals("shared")) return 6;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
