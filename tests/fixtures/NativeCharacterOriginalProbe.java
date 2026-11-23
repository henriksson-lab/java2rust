import java.io.Serializable;
import java.lang.constant.Constable;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;
import java.util.List;

public class NativeCharacterOriginalProbe {
    interface Converter<T, E extends Throwable> {
        T apply(String value) throws E;
    }

    // Match CLI's wildcard converter registration behind a shared map. The
    // callback's physical result remains its declaration's erased Object ABI.
    private static final Map<Class<?>, Converter<?, ? extends Throwable>> WILDCARD_DEFAULTS = createWildcardDefaults();

    private static Map<Class<?>, Converter<?, ? extends Throwable>> createWildcardDefaults() {
        return putWildcardDefaults(new HashMap<>());
    }

    private static Map<Class<?>, Converter<?, ? extends Throwable>> putWildcardDefaults(
            final Map<Class<?>, Converter<?, ? extends Throwable>> map) {
        map.put(Character.class, s -> s.startsWith("\\u")
                ? Character.toChars(Integer.parseInt(s.substring(2), 16))[0]
                : s.charAt(0));
        return map;
    }

    @SuppressWarnings("unchecked")
    private static <T> Converter<T, ?> getWildcardConverter(final Class<T> clazz) {
        return (Converter<T, ?>) WILDCARD_DEFAULTS.get(clazz);
    }

    static int inputs;

    static String input(String value) {
        inputs++;
        return value;
    }

    static char inputChar(boolean fail) {
        inputs++;
        if (fail) throw new IllegalArgumentException("char source");
        return 'A';
    }

    static Converter<Object, RuntimeException> converter() {
        // The two primitive char results box at the SOURCE SAM Object return.
        return s -> s.startsWith("\\u")
            ? Character.toChars(Integer.parseInt(s.substring(2), 16))[0]
            : s.charAt(0);
    }

    static int choose(char value) {
        return 1;
    }

    static int choose(Character value) {
        return 2;
    }

    public static int run() {
        // Class ancestry must be known before any Character allocation.
        if (!Character.class.getName().equals("java.lang.Character")) return 1;
        if (Character.class.isInterface() || Character.class.isEnum()) return 2;
        if (!Object.class.isAssignableFrom(Character.class)) return 3;
        if (!Serializable.class.isAssignableFrom(Character.class)) return 4;
        if (!Comparable.class.isAssignableFrom(Character.class)) return 5;
        if (!Constable.class.isAssignableFrom(Character.class)) return 6;
        if (Number.class.isAssignableFrom(Character.class)) return 7;

        Character cached = Character.valueOf('A');
        Object erased = cached;
        if (!(erased instanceof Character) || erased instanceof Number) return 8;
        if (cached != Character.valueOf((char) 65)) return 9;
        if (Character.valueOf((char) 128) == Character.valueOf((char) 128)) return 10;
        Character fresh = new Character('A');
        Character another = new Character('A');
        if (fresh == cached || fresh == another || !fresh.equals(cached)) return 11;
        Object freshObject = fresh;
        if (freshObject != fresh || (Character) freshObject != fresh) return 12;
        if (fresh.charValue() != 'A' || fresh.hashCode() != 65 || erased.hashCode() != 65) return 13;
        if (!erased.equals(fresh) || erased.equals(Integer.valueOf(65)) || erased.equals(null)) return 14;

        Character absent = null;
        Object absentObject = absent;
        if (absentObject != null || absent != null) return 15;
        if ((Character) (Object) null != null) return 16;
        boolean nullUnbox = false;
        try {
            char ignored = absent;
        } catch (NullPointerException expected) {
            nullUnbox = true;
        }
        if (!nullUnbox) return 17;
        boolean nullMethod = false;
        try {
            absent.charValue();
        } catch (NullPointerException expected) {
            nullMethod = true;
        }
        if (!nullMethod) return 18;

        Character surrogate = Character.valueOf((char) 0xD800);
        String surrogateText = surrogate.toString();
        if (surrogateText.length() != 1 || surrogateText.charAt(0) != (char) 0xD800 || surrogate.hashCode() != 0xD800) return 19;
        String nulText = Character.valueOf((char) 0).toString();
        if (nulText.length() != 1 || nulText.charAt(0) != 0) return 20;
        if (surrogateText == surrogate.toString()) return 21;
        Object surrogateObject = surrogate;
        if (surrogateObject.toString().charAt(0) != (char) 0xD800 || surrogateObject.getClass() != Character.class) return 22;

        inputs = 0;
        Converter<Object, RuntimeException> parse = converter();
        if (inputs != 0) return 23;
        Object plain = parse.apply(input("A"));
        if (inputs != 1 || plain != cached) return 24;
        Object escaped = parse.apply(input("\\u0041"));
        if (inputs != 2 || escaped != cached) return 25;
        Object supplementary = parse.apply(input("\\u1F600"));
        if (inputs != 3 || ((Character) supplementary).charValue() != (char) 0xD83D) return 26;
        boolean nullInput = false;
        try {
            parse.apply(input(null));
        } catch (NullPointerException expected) {
            nullInput = true;
        }
        if (!nullInput || inputs != 4) return 27;
        boolean empty = false;
        try {
            parse.apply(input(""));
        } catch (StringIndexOutOfBoundsException expected) {
            empty = true;
        }
        if (!empty || inputs != 5) return 28;
        boolean invalidHex = false;
        try {
            parse.apply(input("\\uGG"));
        } catch (NumberFormatException expected) {
            invalidHex = true;
        }
        if (!invalidHex || inputs != 6) return 29;
        boolean invalidPoint = false;
        try {
            parse.apply(input("\\u110000"));
        } catch (IllegalArgumentException expected) {
            invalidPoint = true;
        }
        if (!invalidPoint || inputs != 7) return 30;

        Character fromInput = new Character(inputChar(false));
        if (inputs != 8 || fromInput == cached || fromInput.charValue() != 'A') return 31;
        boolean failedInput = false;
        try {
            new Character(inputChar(true));
        } catch (IllegalArgumentException expected) {
            failedInput = true;
        }
        if (!failedInput || inputs != 9) return 32;
        if (choose(fresh) != 2 || choose(fresh.charValue()) != 1 || choose('A') != 1) return 33;
        if (choose(absent) != 2) return 34;

        Character[] array = new Character[] {fresh, null, cached};
        Object[] objects = array;
        if (array[0] != fresh || array[1] != null || objects[2] != cached) return 35;
        objects[0] = another;
        char[] primitive = new char[] {'A'};
        primitive[0] = 'B';
        if (array[0] != another || primitive[0] != 'B' || fresh.charValue() != 'A') return 36;
        List<Character> values = new ArrayList<>();
        values.add(fresh);
        values.add(null);
        values.add(cached);
        if (values.get(0) != fresh || values.get(1) != null || values.get(2) != cached) return 37;
        List<Character> alias = values;
        Character previous = alias.set(0, another);
        if (previous != fresh || values.get(0) != another || values.size() != 3) return 38;

        boolean wrong = false;
        try {
            Character ignored = (Character) (Object) "A";
        } catch (ClassCastException expected) {
            wrong = true;
        }
        if (!wrong) return 39;
        boolean notNumber = false;
        try {
            Number ignored = (Number) erased;
        } catch (ClassCastException expected) {
            notNumber = true;
        }
        if (!notNumber) return 40;

        if (cached.compareTo(Character.valueOf('D')) != -3
                || Character.valueOf((char) 0xFFFF).compareTo(Character.valueOf((char) 0)) != 65535) return 41;
        boolean nullCompareArgument = false;
        try {
            cached.compareTo((Character) null);
        } catch (NullPointerException expected) {
            nullCompareArgument = true;
        }
        if (!nullCompareArgument) return 42;
        inputs = 0;
        boolean nullCompareReceiver = false;
        try {
            absent.compareTo(Character.valueOf(inputChar(false)));
        } catch (NullPointerException expected) {
            nullCompareReceiver = true;
        }
        if (!nullCompareReceiver || inputs != 1) return 43;
        inputs = 0;
        boolean compareArgumentFailed = false;
        try {
            absent.compareTo(Character.valueOf(inputChar(true)));
        } catch (IllegalArgumentException expected) {
            compareArgumentFailed = true;
        }
        if (!compareArgumentFailed || inputs != 1) return 44;

        inputs = 0;
        if (!cached.equals(inputChar(false)) || inputs != 1) return 45;
        inputs = 0;
        boolean nullEqualsReceiver = false;
        try {
            absent.equals(inputChar(false));
        } catch (NullPointerException expected) {
            nullEqualsReceiver = true;
        }
        if (!nullEqualsReceiver || inputs != 1) return 46;
        inputs = 0;
        boolean equalsArgumentFailed = false;
        try {
            absent.equals(inputChar(true));
        } catch (IllegalArgumentException expected) {
            equalsArgumentFailed = true;
        }
        if (!equalsArgumentFailed || inputs != 1) return 47;
        boolean wrongArrayStore = false;
        try {
            objects[0] = "wrong";
        } catch (ArrayStoreException expected) {
            wrongArrayStore = true;
        }
        if (!wrongArrayStore || array[0] != another) return 48;
        objects[0] = null;
        if (array[0] != null || objects[0] != null || array[2] != cached) return 49;
        try {
            Converter<Character, ?> wildcard = getWildcardConverter(Character.class);
            if (wildcard == null) return 50;
            if (wildcard.apply("A") != cached) return 51;
            if (wildcard.apply("\\u0041") != cached) return 52;
            if (wildcard.apply("\\u1F600").charValue() != (char) 0xD83D
                    || getWildcardConverter(Character.class) != wildcard) return 53;
        } catch (Throwable unexpected) {
            return 54;
        }
        try {
            Converter<Character, ?> typed = getWildcardConverter(Character.class);
            char implicit = typed.apply("A");
            if (implicit != 'A') return 55;
            int widened = typed.apply("\\uD800");
            if (widened != 0xD800) return 56;
        } catch (Throwable unexpected) {
            return 57;
        }
        WILDCARD_DEFAULTS.put(Character.class, s -> { inputs++; return "wrong"; });
        inputs = 0;
        boolean wrongGenericResult = false;
        try {
            getWildcardConverter(Character.class).apply("A").charValue();
        } catch (ClassCastException expected) {
            wrongGenericResult = true;
        } catch (Throwable unexpected) {
            return 58;
        }
        if (!wrongGenericResult || inputs != 1) return 59;
        WILDCARD_DEFAULTS.put(Character.class, s -> { inputs++; return null; });
        inputs = 0;
        boolean nullGenericResult = false;
        try {
            char ignored = getWildcardConverter(Character.class).apply("A");
        } catch (NullPointerException expected) {
            nullGenericResult = true;
        } catch (Throwable unexpected) {
            return 60;
        }
        if (!nullGenericResult || inputs != 1) return 61;
        WILDCARD_DEFAULTS.put(Character.class, s -> { inputs++; throw new IllegalArgumentException("apply"); });
        inputs = 0;
        boolean failedGenericResult = false;
        try {
            getWildcardConverter(Character.class).apply("A").charValue();
        } catch (IllegalArgumentException expected) {
            failedGenericResult = true;
        } catch (Throwable unexpected) {
            return 62;
        }
        if (!failedGenericResult || inputs != 1) return 63;
        return 0;
    }
    public static void main(String[] args) {
        System.out.println(run());
    }
}
