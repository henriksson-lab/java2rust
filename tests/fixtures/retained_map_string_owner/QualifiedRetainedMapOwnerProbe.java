import java.util.Map;
import java.util.LinkedHashMap;
public class QualifiedRetainedMapOwnerProbe {
    private Map<java.lang.String, Integer> values = new LinkedHashMap<>();
    private Map<java.lang.String, Integer> replacement = new LinkedHashMap<>();
    static int order;
    void selfCopy() { values.putAll(values); }
    Map<java.lang.String, Integer> target(boolean missing) {
        order = order * 10 + 1; return missing ? null : values;
    }
    Map<java.lang.String, Integer> origin(boolean missing) {
        order = order * 10 + 2; return missing ? null : values;
    }
    void checkedTransfer(boolean targetMissing, boolean sourceMissing) {
        target(targetMissing).putAll(origin(sourceMissing));
    }
    Map<java.lang.String, Integer> rebind() { values = replacement; return replacement; }
    void rebindCopy() { values.putAll(rebind()); }
    public static int run() {
        QualifiedRetainedMapOwnerProbe owner = new QualifiedRetainedMapOwnerProbe();
        owner.values.put("a", 1);
        owner.values.put(null, 2);
        Map<java.lang.String, Integer> alias = owner.values;
        owner.selfCopy();
        if (owner.values != alias || alias.size() != 2 || alias.get("a") != 1 || alias.get(null) != 2) return 1;
        alias.put("a", 3);
        if (owner.values.get("a") != 3) return 2;
        order = 0;
        try { owner.checkedTransfer(true, true); return 3; }
        catch (NullPointerException expected) { if (order != 12) return 4; }
        order = 0;
        try { owner.checkedTransfer(false, true); return 5; }
        catch (NullPointerException expected) { if (order != 12) return 6; }
        owner.replacement.put("captured", 77);
        owner.rebindCopy();
        if (owner.values == alias || owner.values != owner.replacement) return 7;
        if (alias.get("captured") != 77 || alias.get("a") != 3) return 8;
        if (owner.replacement.size() != 1 || owner.replacement.get("captured") != 77) return 9;
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
