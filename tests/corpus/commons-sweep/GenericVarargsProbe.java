import java.util.Map;
import java.util.HashMap;

public class GenericVarargsProbe {
    private final Map<String, Boolean> features;
    private final String[] names;
    GenericVarargsProbe(final Map<String, Boolean> features, final String... names) {
        this.features = features;
        this.names = names;
    }
    public static int run() {
        Map<String, Boolean> features = new HashMap<>();
        features.put("first", Boolean.TRUE);
        String[] names = new String[] {"alpha", "beta"};
        GenericVarargsProbe owner = new GenericVarargsProbe(features, names);
        if (owner.features != features || owner.names != names) return 1;
        owner.features.put("second", Boolean.FALSE);
        if (features.size() != 2) return 2;
        names[0] = "changed";
        if (!owner.names[0].equals("changed")) return 3;
        GenericVarargsProbe packed = new GenericVarargsProbe(features, "x", "y", "z");
        if (packed.names.length != 3 || !packed.names[2].equals("z")) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
