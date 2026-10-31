import java.util.Arrays;
import java.util.List;

@SuppressWarnings("removal")
public class NumericFactoryProbe {
    static String absent() { return null; }
    static Long construct(String text) { return new Long(text); }
    static Long factory(String text) { return Long.valueOf(text); }
    public static int run() {
        Byte b = Byte.valueOf("17");
        Short s = Short.valueOf("17");
        Integer i = Integer.valueOf("17");
        Long l = Long.valueOf("17");
        if (b != Byte.valueOf((byte)17) || s != Short.valueOf((short)17)
            || i != Integer.valueOf(17) || l != Long.valueOf(17)) return 1;
        Long owner = Long.valueOf("1000");
        Number view = owner;
        if (owner == Long.valueOf("1000") || view != owner || view.longValue() != 1000) return 2;
        if (Byte.valueOf("7f", 16).byteValue() != 127 || Short.valueOf("377", 8).shortValue() != 255
            || Integer.valueOf("-80000000", 16).intValue() != Integer.MIN_VALUE
            || Long.valueOf("-8000000000000000", 16).longValue() != Long.MIN_VALUE) return 3;
        Number decimal = Double.valueOf("-0.0");
        if (decimal.getClass() != Double.class || Double.doubleToRawLongBits(decimal.doubleValue()) != Long.MIN_VALUE) return 4;
        Float floating = Float.valueOf("1.25");
        if (floating == Float.valueOf("1.25") || floating.floatValue() != 1.25f) return 5;
        if (new Byte((byte)17) == b || new Short((short)17) == s || new Integer(17) == i || new Long(17) == l) return 6;
        if (!new Byte("17").equals(b) || !new Short("17").equals(s) || !new Integer("17").equals(i) || !new Long("17").equals(l)) return 7;
        Long fresh = new Long("17");
        Number retained = fresh;
        if (retained != fresh || fresh == l || retained.getClass() != Long.class) return 8;
        Float narrowed = new Float(1.25);
        Double widened = new Double(1.25f);
        if (narrowed.floatValue() != 1.25f || widened.doubleValue() != 1.25
            || !new Float("NaN").equals(Float.valueOf(Float.NaN))
            || !new Double("-0.0").equals(Double.valueOf(-0.0))) return 9;
        if (Byte.decode("0x7f").byteValue() != 127 || Short.decode("#ff").shortValue() != 255
            || Integer.decode("010").intValue() != 8 || Long.decode("-0x8000000000000000").longValue() != Long.MIN_VALUE) return 10;
        if (Integer.valueOf("\u0661\u0667").intValue() != 17 || Double.valueOf(" 0x1.0p0D ").doubleValue() != 1.0) return 11;
        int caught = 0;
        try { Byte.valueOf(absent()); } catch (NumberFormatException expected) { caught++; }
        try { Short.valueOf(absent()); } catch (NumberFormatException expected) { caught++; }
        try { Integer.valueOf(absent()); } catch (NumberFormatException expected) { caught++; }
        try { Long.valueOf(absent()); } catch (NumberFormatException expected) { caught++; }
        try { Float.valueOf(absent()); } catch (NullPointerException expected) { caught++; }
        try { Double.valueOf(absent()); } catch (NullPointerException expected) { caught++; }
        try { Byte.valueOf("128"); } catch (NumberFormatException expected) { caught++; }
        try { Short.valueOf("32768"); } catch (NumberFormatException expected) { caught++; }
        try { Integer.valueOf("2147483648"); } catch (NumberFormatException expected) { caught++; }
        try { Long.valueOf("9223372036854775808"); } catch (NumberFormatException expected) { caught++; }
        try { Integer.valueOf("1", 1); } catch (NumberFormatException expected) { caught++; }
        try { Long.valueOf("1", 37); } catch (NumberFormatException expected) { caught++; }
        try { Integer.decode("0x-1"); } catch (NumberFormatException expected) { caught++; }
        try { Byte.decode("0x80"); } catch (NumberFormatException expected) { caught++; }
        try { new Long(absent()); } catch (NumberFormatException expected) { caught++; }
        try { new Double(absent()); } catch (NullPointerException expected) { caught++; }
        try { construct(absent()); } catch (NumberFormatException expected) { caught++; }
        try { factory(absent()); } catch (NumberFormatException expected) { caught++; }
        if (caught != 18) return 12;
        List<Integer> literals = Arrays.asList(1, 2);
        if (literals.get(1) != 2) return 13;
        return 0;
    }
    public static void main(String[] args) {
        int result = run(); System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
