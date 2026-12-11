import htsjdk.samtools.util.ListMap;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public final class PinnedListMapAliasControl {
    public static String probe() {
        ListMap<String, Integer> source = new ListMap<>();
        Map<String, List<Integer>> map = source;
        HashMap<String, List<Integer>> hash = source;
        Map<String, List<Integer>> repeated = source;
        ListMap<String, Integer> separate = new ListMap<>();
        boolean sameOwner = map == hash && hash == source && repeated == map;
        boolean distinctOwner = map != separate;

        List<Integer> fallback = new ArrayList<>();
        fallback.add(9);
        boolean absent = map.getOrDefault("slot", fallback) == fallback;
        hash.put("slot", null);
        boolean mappedNull = map.containsKey("slot") && map.getOrDefault("slot", fallback) == null;

        source.add("slot", 4);
        List<Integer> repaired = hash.get("slot");
        boolean storedNewList = repaired == map.get("slot") && repaired.size() == 1
                && repaired.get(0) == 4 && repaired != fallback;

        List<Integer> shared = new ArrayList<>();
        shared.add(2);
        map.put("shared", shared);
        source.add("shared", 3);
        source.add("shared", null);
        boolean retained = hash.get("shared") == shared && shared.size() == 3
                && shared.get(0) == 2 && shared.get(1) == 3 && shared.get(2) == null;

        boolean removed = hash.remove("shared") == shared && !map.containsKey("shared");
        source.add("shared", 7);
        List<Integer> replacement = map.get("shared");
        boolean replaced = replacement != shared && replacement == hash.get("shared")
                && replacement.size() == 1 && replacement.get(0) == 7 && shared.size() == 3;

        return "identity=" + sameOwner + "|" + distinctOwner + "\n"
                + "presence=" + absent + "|" + mappedNull + "\n"
                + "newList=" + storedNewList + "\n"
                + "retained=" + retained + "\n"
                + "mutation=" + removed + "|" + replaced;
    }
}
