import java.util.List;
public class LiveIterationProbe {
    public Iterable<String> strings;
    public Iterable<Object> objects;
    public Iterable<LiveNode> nodes;
    public List<Object> live;
    public Object replacement;
    public int mutation, iterableCalls, bodyCalls, innerCalls, nulls, sum;
    private Iterable<String> source() { iterableCalls = iterableCalls + 1; return strings; }
    private static <T> T keep(T value) { return value; }
    public int scanStrings() {
        for (String item : source()) {
            bodyCalls = bodyCalls + 1;
            if (item == null) { nulls = nulls + 1; continue; }
            sum += item.length();
            if (mutation == 1 && bodyCalls == 1) { live.set(1, replacement); }
            if (mutation == 2 && bodyCalls == 1) { live.add(replacement); }
        }
        return sum;
    }
    public int genericStrings() {
        for (String item : keep(strings)) { bodyCalls = bodyCalls + 1; sum += item.length(); }
        return sum;
    }
    public int scanObjects() {
        for (Object item : objects) {
            bodyCalls = bodyCalls + 1;
            if (item == null) { nulls = nulls + 1; }
            if (item == replacement) { sum = sum + 1; }
        }
        return sum;
    }
    public int scanNodes() {
        for (LiveNode item : nodes) {
            bodyCalls = bodyCalls + 1;
            if (item == null) { nulls = nulls + 1; continue; }
            item.value += 3;
            sum += item.value;
        }
        return sum;
    }
    public int breakAfterOne() {
        for (String item : source()) { bodyCalls = bodyCalls + 1; return item.length(); }
        return 0;
    }
    public int scanArray(String[] input) {
        int value = 0;
        for (String item : input) { value += item.length(); }
        return value;
    }
    public int labels() {
        int total = 0;
        outer: for (String ReadPos : strings) {
            String read_pos = ReadPos;
            bodyCalls = bodyCalls + 1;
            for (Object item : objects) {
                innerCalls = innerCalls + 1;
                if (item == null) { continue outer; }
                if (ReadPos.length() == 1) { break; }
                total += read_pos.length();
                if (total >= 4) { break outer; }
            }
        }
        return total;
    }
}
