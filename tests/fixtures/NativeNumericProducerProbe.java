interface NativeNumericProducer<T, E extends Throwable> {
    T apply(java.lang.String text) throws E;
}

public class NativeNumericProducerProbe {
    static int inputs;
    static int calls;
    static java.lang.Long originalLong = new java.lang.Long(1000L);
    static java.lang.Double originalDouble = new java.lang.Double(2.5);

    static java.lang.String input(java.lang.String text) {
        inputs++;
        return text;
    }

    public static int run() {
        inputs = 0;
        calls = 0;
        NativeNumericProducer<java.lang.Integer, RuntimeException> integers = java.lang.Integer::parseInt;
        java.lang.Integer parsed = integers.apply(input("321"));
        if (inputs != 1 || parsed.intValue() != 321) return 1;

        NativeNumericProducer<java.lang.Long, RuntimeException> longs = text -> {
            calls++;
            return originalLong;
        };
        Object first = longs.apply(input("first"));
        Object alias = longs.apply(input("alias"));
        if (calls != 2 || inputs != 3 || first != originalLong || alias != first) return 2;
        java.lang.Long recovered = (java.lang.Long) first;
        if (recovered != originalLong || recovered.longValue() != 1000L) return 3;
        if (first == new java.lang.Long(1000L)) return 4;
        try {
            java.lang.Double wrong = (java.lang.Double) first;
            return 5;
        } catch (ClassCastException expected) { }

        NativeNumericProducer<java.lang.Double, RuntimeException> doubles = text -> {
            calls++;
            return originalDouble;
        };
        Object decimalOriginal = doubles.apply(input("original-double"));
        if (calls != 3 || inputs != 4 || decimalOriginal != originalDouble) return 6;
        java.lang.Double recoveredDouble = (java.lang.Double) decimalOriginal;
        if (recoveredDouble != originalDouble || recoveredDouble.doubleValue() != 2.5) return 7;

        // An if/return preserves the Long branch's dynamic class. A numeric
        // conditional expression can unbox/promote Long and Double instead.
        NativeNumericProducer<java.lang.Number, RuntimeException> numbers = text -> {
            calls++;
            if (text.indexOf('.') < 0) return java.lang.Long.valueOf(text);
            return java.lang.Double.valueOf(text);
        };
        Object whole = numbers.apply(input("1001"));
        Object decimal = numbers.apply(input("2.5"));
        if (calls != 5 || inputs != 6) return 8;
        if (((java.lang.Long) whole).longValue() != 1001L) return 9;
        if (((java.lang.Double) decimal).doubleValue() != 2.5) return 10;
        try {
            java.lang.Double wrong = (java.lang.Double) whole;
            return 11;
        } catch (ClassCastException expected) { }
        java.lang.Number numberView = originalLong;
        Object objectView = numberView;
        if (objectView != originalLong || (java.lang.Long) objectView != originalLong) return 12;

        NativeNumericProducer<java.lang.Long, RuntimeException> absent = text -> {
            calls++;
            return null;
        };
        Object empty = absent.apply(input("null"));
        java.lang.Long checkedNull = (java.lang.Long) empty;
        if (empty != null || checkedNull != null || calls != 6 || inputs != 7) return 13;
        try {
            integers.apply(input("not-a-number"));
            return 14;
        } catch (NumberFormatException expected) { }
        if (inputs != 8 || calls != 6) return 15;
        return 0;
    }

    public static void main(java.lang.String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
