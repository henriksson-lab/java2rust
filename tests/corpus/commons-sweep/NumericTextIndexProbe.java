import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.LinkedHashSet;

public class NumericTextIndexProbe {
    static class TextNumber extends Number {
        String label;
        boolean fail;
        int calls;
        TextNumber(String label) { this.label = label; }
        public int intValue() { return 1; }
        public long longValue() { return 1L; }
        public float floatValue() { return 1.0f; }
        public double doubleValue() { return 1.0; }
        public String toString() {
            calls++;
            if (fail) throw new IllegalArgumentException("text failed");
            return label;
        }
    }
    static String objectText(Object value) { return String.valueOf(value); }
    static String numberText(Number value) { return value.toString(); }
    static int indexed(Integer index) { return new int[] {7, 11, 13}[index]; }
    public static int run() {
        if (!objectText(null).equals("null")) return 22;
        if (objectText(null) != "null") return 24;
        if (!objectText(Byte.valueOf((byte)-7)).equals("-7")) return 1;
        if (!objectText(Short.valueOf((short)255)).equals("255")) return 2;
        if (!objectText(Integer.valueOf(65537)).equals("65537")) return 3;
        if (!objectText(Long.valueOf(Long.MAX_VALUE)).equals("9223372036854775807")) return 4;
        if (!objectText(Float.valueOf(-0.0f)).equals("-0.0")) return 5;
        if (!objectText(Double.valueOf(Double.NaN)).equals("NaN")) return 6;
        if (!numberText(Long.valueOf(Long.MIN_VALUE)).equals("-9223372036854775808")) return 7;
        StringBuilder text = new StringBuilder();
        text.append(Integer.valueOf(17));
        text.append(Long.valueOf(Long.MAX_VALUE));
        text.append(Double.valueOf(-0.0));
        if (!text.toString().equals("179223372036854775807-0.0")) return 8;
        if (!String.format("%s:%s", Integer.valueOf(17), Long.valueOf(Long.MAX_VALUE))
            .equals("17:9223372036854775807")) return 25;
        Integer[] values = {Integer.valueOf(7), null, Integer.valueOf(-9)};
        if (!Arrays.toString(values).equals("[7, null, -9]")) return 9;
        Set<Double> keys = new LinkedHashSet<Double>();
        keys.add(Double.valueOf(-0.0));
        keys.add(Double.valueOf(0.0));
        keys.add(Double.valueOf(Double.NaN));
        keys.add(Double.valueOf(Double.NaN));
        if (keys.size() != 3) return 26;
        Long[] hashes = {Long.valueOf(17), null};
        if (Arrays.hashCode(hashes) != 1488) return 27;
        if (indexed(Integer.valueOf(1)) != 11) return 10;
        if (new int[] {7}[Byte.valueOf((byte)0)] != 7
            || new int[] {7}[Short.valueOf((short)0)] != 7) return 23;
        boolean caught = false;
        try { indexed(null); } catch (NullPointerException expected) { caught = true; }
        if (!caught) return 11;
        Map<String, Integer> offsets = new HashMap<String, Integer>();
        offsets.put("a", Integer.valueOf(2));
        if (new int[] {3, 5, 7}[offsets.get("a")] != 7) return 12;
        offsets.put("nil", null);
        caught = false;
        try { int ignored = new int[] {3, 5, 7}[offsets.get("nil")]; }
        catch (NullPointerException expected) { caught = true; }
        if (!caught) return 13;
        caught = false;
        try { int ignored = new int[] {3, 5, 7}[offsets.get("absent")]; }
        catch (NullPointerException expected) { caught = true; }
        if (!caught) return 14;
        TextNumber owner = new TextNumber("first");
        Number view = owner;
        if (!objectText(view).equals("first") || owner.calls != 1) return 15;
        owner.label = "second";
        if (!numberText(view).equals("second") || owner.calls != 2) return 16;
        owner.label = null;
        if (objectText(view) != null || owner.calls != 3) return 17;
        if (numberText(view) != null || owner.calls != 4) return 18;
        StringBuilder renderedNull = new StringBuilder();
        renderedNull.append(view);
        if (!renderedNull.toString().equals("null") || owner.calls != 5) return 20;
        owner.fail = true;
        caught = false;
        try { numberText(view); } catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || owner.calls != 6) return 19;
        caught = false;
        try { objectText(view); } catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || owner.calls != 7) return 21;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
