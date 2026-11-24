import java.io.Serializable;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.HashMap;
import java.util.Map;

public class NativeFixedDateConverterProbe {
    interface Converter<T, E extends Throwable> { T apply(String input) throws E; }
    private static final Converter<Date, java.text.ParseException> DATE = s -> {
        return new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy").parse(s);
    };
    private static final Map<Class<?>, Converter<?, ? extends Throwable>> DEFAULTS = defaults();
    static int inputs;

    static class CliParseException extends Exception {
        CliParseException(Throwable cause) { super(cause); }
    }

    private static Map<Class<?>, Converter<?, ? extends Throwable>> defaults() {
        Map<Class<?>, Converter<?, ? extends Throwable>> map = new HashMap<>();
        map.put(Date.class, DATE);
        return map;
    }
    @SuppressWarnings("unchecked")
    private static <T> Converter<T, ?> converter(Class<T> key) {
        return (Converter<T, ?>) DEFAULTS.get(key);
    }
    static String input(String value) { inputs++; return value; }
    static Date cloneInput(Date value) { inputs++; return value; }
    static int cloneOverload(Object value) { return 1; }
    static int cloneOverload(Date value) { return 2; }
    static Date converted(String value) throws Throwable { return converter(Date.class).apply(value); }
    static Date directlyParsed(String text) throws java.text.ParseException {
        return new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy").parse(text);
    }
    static Date wrapped(String value) throws Throwable {
        try { return converted(value); }
        catch (java.text.ParseException cause) { throw new CliParseException(cause); }
    }

    public static int run() throws Throwable {
        Converter<Date, ?> converter = converter(Date.class);
        inputs = 0;
        Date direct = directlyParsed(input("Thu Jan 01 00:00:00 UTC 1970"));
        if (inputs != 1 || direct.getTime() != 0L) return 28;
        try { directlyParsed("Thu Xxx 01 00:00:00 UTC 1970"); return 29; }
        catch (java.text.ParseException expected) { if (expected.getErrorOffset() != 4) return 30; }
        try { directlyParsed(null); return 31; }
        catch (NullPointerException expected) { }
        inputs = 0;
        Date first = converter.apply(input("Thu Jan 01 00:00:00 UTC 1970"));
        if (inputs != 1 || first.getTime() != 0L) return 1;
        if (!first.getClass().getName().equals("java.util.Date") || first.getClass().isInterface()) return 2;
        if (!first.getClass().getSuperclass().getName().equals("java.lang.Object")) return 3;
        Object object = first;
        if (!Date.class.isInstance(object) || !Serializable.class.isInstance(object)
                || !Cloneable.class.isInstance(object) || !Comparable.class.isInstance(object)
                || String.class.isInstance(object)) return 4;
        if ((Date) object != first || !object.equals(first)) return 5;
        Date equal = converted("Mon Jan 01 00:00:00 UTC 1970 trailing\0");
        if (equal == first || !equal.equals(first) || equal.hashCode() != first.hashCode()) return 6;
        Date alias = (Date) object;
        alias.setTime(1234L);
        if (first.getTime() != 1234L || equal.getTime() != 0L || ((Date) object).getTime() != 1234L) return 7;
        if (first.equals(equal) || first.hashCode() != 1234) return 8;
        inputs = 0;
        Date cloned = (Date) cloneInput(first).clone();
        if (inputs != 1 || cloned == first || cloned.getTime() != first.getTime()) return 22;
        cloned.setTime(9999L);
        if (first.getTime() != 1234L || cloned.getTime() != 9999L) return 23;
        Object clonedObject = first.clone();
        Date recoveredClone = (Date) clonedObject;
        if (recoveredClone == first || !recoveredClone.equals(first)) return 24;
        recoveredClone.setTime(8888L);
        if (first.getTime() != 1234L || ((Date) clonedObject).getTime() != 8888L) return 25;
        if (cloneOverload(first.clone()) != 1) return 26;
        Date nullCloneReceiver = null;
        try { nullCloneReceiver.clone(); return 27; }
        catch (NullPointerException expected) { }
        String text = object.toString();
        if (text == object.toString() || !text.equals(first.toString())) return 9;
        if (converted("Thu Jan 01 00:00:00 GMT+2:00 1970").getTime() != -7200000L) return 10;
        if (converted("Thu Jan 32 25:61:61 UTC 1970").getTime() != 2772121000L) return 11;
        String malformed = "Thu Xxx\ud800 01 00:00:00 UTC 1970";
        inputs = 0;
        try { converted(input(malformed)); return 12; }
        catch (java.text.ParseException expected) {
            if (inputs != 1 || expected.getErrorOffset() != 4
                    || !expected.getMessage().equals("Unparseable date: \"" + malformed + "\"")) return 13;
        }
        try { wrapped(malformed); return 14; }
        catch (CliParseException wrapper) {
            Throwable cause = wrapper.getCause();
            if (!(cause instanceof java.text.ParseException)
                    || ((java.text.ParseException) cause).getErrorOffset() != 4
                    || !cause.getClass().getName().equals("java.text.ParseException")) return 15;
        }
        inputs = 0;
        try { converter.apply(input(null)); return 16; }
        catch (NullPointerException expected) {
            if (inputs != 1 || !expected.getMessage().equals(
                    "Cannot invoke \"String.length()\" because \"text\" is null")) return 17;
        }
        try { Date wrong = (Date) (Object) "wrong"; return 18; }
        catch (ClassCastException expected) { }
        Converter<Object, RuntimeException> absent = value -> null;
        DEFAULTS.put(Date.class, absent);
        if (converted("ignored") != null) return 19;
        Converter<Object, RuntimeException> wrong = value -> "wrong";
        DEFAULTS.put(Date.class, wrong);
        try { Date wrongResult = converted("ignored"); return 20; }
        catch (ClassCastException expected) { }
        DEFAULTS.put(Date.class, DATE);
        if (converted("Thu Jan 01 00:00:00 UTC 1970").getTime() != 0L) return 21;
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
