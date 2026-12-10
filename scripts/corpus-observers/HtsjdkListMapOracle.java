import htsjdk.samtools.util.ListMap;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

public final class HtsjdkListMapOracle {
    public static void main(String[] args) {
        ListMap<String, Integer> listMap = new ListMap<>();
        Map<String, List<Integer>> view = listMap;
        ArrayList<Integer> existing = new ArrayList<>();
        existing.add(2);
        view.put("existing", existing);
        listMap.add("existing", 3);
        listMap.add("existing", null);
        System.out.println("existing=" + (view.get("existing") == existing) + "|" + existing);
        view.put("empty", null);
        listMap.add("empty", 4);
        listMap.add(null, 5);
        listMap.add("new", 1);
        listMap.add("new", 1);
        System.out.println("values=" + view.get("empty") + "|" + view.get(null) + "|" + view.get("new"));
        System.out.println("remove=" + (view.remove("existing") == existing) + "|" + view.containsKey("existing"));
        view.remove(null);
        System.out.println("keys=" + new TreeSet<>(view.keySet()));
        listMap.add("existing", 9);
        System.out.println("replacement=" + (view.get("existing") == existing)
                + "|" + view.get("existing") + "|" + existing);
    }
}
