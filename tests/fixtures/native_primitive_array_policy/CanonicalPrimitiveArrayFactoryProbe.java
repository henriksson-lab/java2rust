import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public final class CanonicalPrimitiveArrayFactoryProbe {
    static byte[] source;
    static int events;

    static Object relay(Object value) { return value; }
    static byte[] packed(byte... values) { return values; }
    static byte[] next() { events = events * 10 + 1; return source; }
    static int from() { events = events * 10 + 2; source[0] = 9; return 0; }
    static int to() { events = events * 10 + 3; return 2; }
    static int badFrom() { events = events * 10 + 2; return 2; }
    static int badTo() { events = events * 10 + 3; return 1; }
    static int badLength() { events = events * 10 + 2; return -1; }

    static int copies() {
        byte[] original = new byte[] {1, 2, 3};
        byte[] copy = Arrays.copyOf(original, 5);
        if (copy == original || copy.length != 5 || copy[0] != 1 || copy[2] != 3
                || copy[3] != 0 || copy[4] != 0) { return 11; }
        byte[] copyAlias = (byte[]) relay(copy);
        if (copyAlias != copy) { return 12; }
        copyAlias[0] = 7;
        if (copy[0] != 7 || original[0] != 1) { return 13; }
        byte[] range = Arrays.copyOfRange(original, 1, 5);
        if (range == original || range.length != 4 || range[0] != 2 || range[1] != 3
                || range[2] != 0 || range[3] != 0) { return 14; }
        byte[] rangeAlias = (byte[]) relay(range);
        if (rangeAlias != range) { return 15; }
        rangeAlias[0] = 8;
        if (range[0] != 8 || original[1] != 2) { return 16; }
        byte[] clone = original.clone();
        byte[] cloneAlias = (byte[]) relay(clone);
        if (clone == original || cloneAlias != clone || clone[0] != 1 || clone[2] != 3) { return 17; }
        cloneAlias[0] = 6;
        if (clone[0] != 6 || original[0] != 1) { return 18; }
        byte[] emptyOne = Arrays.copyOf(original, 0);
        byte[] emptyTwo = Arrays.copyOf(original, 0);
        if (emptyOne == emptyTwo || emptyOne.length != 0 || emptyTwo.length != 0) { return 19; }
        Object copiedObject = Arrays.copyOf(original, 2);
        byte[] copiedBack = (byte[]) copiedObject;
        if (copiedBack == original || copiedBack.length != 2 || copiedBack[0] != 1) { return 20; }
        copiedBack[0] = 8;
        if (((byte[]) copiedObject)[0] != 8 || original[0] != 1) { return 21; }
        Object clonedObject = original.clone();
        byte[] clonedBack = (byte[]) clonedObject;
        if (clonedBack == original || clonedBack.length != 3 || clonedBack[2] != 3) { return 22; }
        clonedBack[0] = 9;
        if (((byte[]) clonedObject)[0] != 9 || original[0] != 1) { return 23; }
        return 0;
    }

    static int orderedCopy() {
        source = new byte[] {1, 2, 3};
        events = 0;
        byte[] copied = Arrays.copyOfRange(next(), from(), to());
        if (events != 123 || copied[0] != 9 || copied[1] != 2 || source[0] != 9) { return 31; }
        if (copied == source) { return 32; }
        events = 0;
        try { Arrays.copyOfRange(next(), badFrom(), badTo()); return 33; }
        catch (IllegalArgumentException expected) { if (events != 123) { return 34; } }
        events = 0;
        try { Arrays.copyOf(next(), badLength()); return 35; }
        catch (NegativeArraySizeException expected) { if (events != 12) { return 36; } }
        return 0;
    }

    static int stringFactories() {
        String text = "A\ud83d\ude42\ud800";
        char[] chars = text.toCharArray();
        char[] charsAlias = (char[]) relay(chars);
        if (charsAlias != chars || chars.length != 4 || chars[0] != 'A'
                || chars[1] != '\ud83d' || chars[2] != '\ude42' || chars[3] != '\ud800') { return 51; }
        charsAlias[0] = 'Z';
        if (chars[0] != 'Z' || text.charAt(0) != 'A') { return 52; }
        char[] freshChars = text.toCharArray();
        if (freshChars == chars || freshChars[0] != 'A') { return 53; }
        String constructed = new String(chars);
        chars[0] = 'X';
        if (constructed.charAt(0) != 'Z' || constructed.charAt(3) != '\ud800') { return 54; }
        char[] nestedChars = text.toCharArray().clone();
        if (nestedChars.length != 4 || nestedChars[0] != 'A' || nestedChars[3] != '\ud800') { return 59; }
        if ((char[]) relay(nestedChars) != nestedChars) { return 60; }

        String ascii = "Az0";
        byte[] utf8 = ascii.getBytes(StandardCharsets.UTF_8);
        byte[] utf8Alias = (byte[]) relay(utf8);
        if (utf8Alias != utf8 || utf8.length != 3 || utf8[0] != 65 || utf8[1] != 122 || utf8[2] != 48) { return 55; }
        utf8Alias[0] = 66;
        byte[] freshUtf8 = ascii.getBytes(StandardCharsets.UTF_8);
        if (freshUtf8 == utf8 || freshUtf8[0] != 65 || utf8[0] != 66) { return 56; }
        byte[] defaults = ascii.getBytes();
        byte[] defaultsAlias = (byte[]) relay(defaults);
        if (defaultsAlias != defaults || defaults.length != 3 || defaults[0] != 65 || defaults[2] != 48) { return 57; }
        defaultsAlias[0] = 67;
        if (defaults[0] != 67 || ascii.charAt(0) != 'A') { return 58; }
        byte[] nestedBytes = ascii.getBytes(StandardCharsets.UTF_8).clone();
        if (nestedBytes.length != 3 || nestedBytes[0] != 65 || nestedBytes[2] != 48) { return 61; }
        if ((byte[]) relay(nestedBytes) != nestedBytes) { return 62; }
        Object utf8Object = utf8;
        byte[] clonedCast = ((byte[]) utf8Object).clone();
        if (clonedCast == utf8 || clonedCast[0] != 66) { return 63; }
        clonedCast[0] = 77;
        if (utf8[0] != 66 || (byte[]) relay(clonedCast) != clonedCast) { return 64; }
        return 0;
    }

    static int storedChildrenAndVarargs() {
        byte[] values = packed((byte) 1, (byte) 2);
        byte[] valuesAlias = (byte[]) relay(values);
        if (valuesAlias != values || values.length != 2 || values[0] != 1 || values[1] != 2) { return 71; }
        if (packed(values) != values) { return 72; }
        valuesAlias[0] = 5;
        if (values[0] != 5) { return 73; }
        byte[] emptyOne = packed();
        byte[] emptyTwo = packed();
        if (emptyOne == emptyTwo || emptyOne.length != 0 || emptyTwo.length != 0) { return 74; }
        if (packed((byte[]) null) != null) { return 75; }

        List<byte[]> children = new ArrayList<byte[]>();
        children.add(values);
        children.add(null);
        byte[] stored = children.get(0);
        if (stored != values || children.get(1) != null) { return 76; }
        Object erased = children.get(0);
        byte[] recovered = (byte[]) relay(erased);
        if (recovered != values || recovered != stored) { return 77; }
        recovered[1] = 9;
        if (values[1] != 9 || stored[1] != 9 || children.get(0)[1] != 9) { return 78; }
        return 0;
    }

    public static int run() {
        int status = copies();
        if (status != 0) { return status; }
        status = orderedCopy();
        if (status != 0) { return status; }
        status = stringFactories();
        if (status != 0) { return status; }
        return storedChildrenAndVarargs();
    }
}
