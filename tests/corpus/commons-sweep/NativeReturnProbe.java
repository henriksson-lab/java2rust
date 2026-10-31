import java.util.Map;
import java.util.HashMap;
import java.util.Set;
import java.util.List;
class Choice {
    static class Language {
        final int value;
        Language(int value) { this.value = value; }
        static Language from(int value) { return new Language(value); }
    }
}
class NestedValueShadow {
    static Inner Inner = new Inner();
    static class Inner { Choice.Language from(int value) { return new Choice.Language(value + 1); } }
}
public class NativeReturnProbe {
    static int chars(char[] data) { return data.length; }
    static int chars(byte[] data) { return -1; }
    static int keys(Set<String> data) { return data.size(); }
    static int keys(List<String> data) { return -1; }
    static int selected(Choice.Language value) { return value.value; }
    static int selected(String value) { return -1; }
    public static int run() {
        String source = "x\uD800";
        if (chars(source.toCharArray()) != 2) return 1;
        char[] first = source.toCharArray();
        char[] second = source.toCharArray();
        first[0] = 'y';
        if (first == second || second[0] != 'x' || source.charAt(0) != 'x') return 2;
        Map<String, Integer> values = new HashMap<String, Integer>();
        values.put("x", 1);
        if (keys(values.keySet()) != 1) return 3;
        Set<String> view = values.keySet();
        values.put("y", 2);
        if (view.size() != 2 || !view.contains("y")) return 4;
        if (selected(Choice.Language.from(7)) != 7) return 5;
        if (selected(NestedValueShadow.Inner.from(7)) != 8) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
