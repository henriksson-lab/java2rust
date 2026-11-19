import java.util.ArrayList;
import java.util.List;
import java.util.LinkedHashMap;
import java.util.Map;
public final class ThrowableStoredGraphProbe {
    static final class Group { final Map<String,String> options = new LinkedHashMap<>(); }
    static final class Failure extends Exception {
        final List missing;
        Failure(List items) { super("missing"); missing = items; }
        List getMissing() { return missing; }
    }
    static void add(List items, Object value) { items.add(value); }
    public static int run() throws Exception {
        List missing = new ArrayList();
        Group group = new Group();
        group.options.put("first", "one");
        missing.add(group);
        add(missing, "later");
        Failure failure = new Failure(missing);
        if (failure.getMissing() != missing) return 1;
        if (failure.getMissing().get(0) != group) return 2;
        group.options.put("second", "two");
        Group recovered = (Group)failure.getMissing().get(0);
        if (!recovered.options.get("second").equals("two")) return 3;
        recovered.options.put("third", "three");
        if (!group.options.get("third").equals("three")) return 4;
        failure.getMissing().remove(1);
        if (missing.size() != 1) return 5;
        add(failure.getMissing(), "after");
        if (missing.size() != 2) return 6;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
