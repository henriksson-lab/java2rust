import java.util.ArrayList;
import java.util.Map;

public final class LinkedWindowOracle {
    public static void main(String[] args) {
        LinkedWindow<String, Integer> window = new LinkedWindow<>(1);
        Map<String, Integer> map = window;
        map.put("first", null);
        map.put("second", 2);
        map.put("second", 22);
        System.out.println("window=" + window.callbacks + "|" + window.realEntry + "|"
                + new ArrayList<>(map.keySet()) + "|" + window.get("second"));

        LinkedWindow<String, Integer> empty = new LinkedWindow<>(-1);
        empty.put("removed", 3);
        System.out.println("negative=" + empty.callbacks + "|" + empty.realEntry + "|" + empty.isEmpty());

        try {
            new LinkedWindow<String, Integer>(Integer.MAX_VALUE);
            throw new AssertionError("constructor should fail");
        } catch (IllegalArgumentException ex) {
            System.out.println("overflow=" + ex.getMessage() + "|" + LinkedWindow.constructions());
        }
    }
}
