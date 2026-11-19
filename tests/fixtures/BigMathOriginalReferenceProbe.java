import java.math.BigInteger;
import java.math.BigDecimal;
import java.util.function.Function;
import java.util.function.Supplier;
public final class BigMathOriginalReferenceProbe {
    static Object borrowInteger(BigInteger value) { return value; }
    static Object borrowDecimal(BigDecimal value) { return value; }
    static Supplier<Object> escaped(BigInteger value) { return () -> value; }
    static Function<String,Object> integerFactory() { return BigInteger::new; }
    static Function<String,Object> decimalFactory() { return BigDecimal::new; }
    public static int core() {
        BigInteger integer = new BigInteger("4294967297");
        Object integerObject = borrowInteger(integer);
        Object integerAlias = integerObject;
        Object equalInteger = new BigInteger("4294967297");
        if (integerObject != integerAlias || (BigInteger)integerObject != integer) return 1;
        if (integerObject == equalInteger || !integerObject.equals(equalInteger)) return 2;
        if (integerObject.hashCode() != equalInteger.hashCode()) return 3;
        if (!integerObject.toString().equals("4294967297")) return 4;
        if (integerObject.equals(null) || integerObject.equals("4294967297")) return 5;
        if (integerObject.getClass() != BigInteger.class) return 6;
        if (!Number.class.isAssignableFrom(integerObject.getClass())) return 7;
        Number integerNumber = (Number)integerObject;
        if (integerNumber.intValue() != 1 || integerNumber.longValue() != 4294967297L) return 8;
        if (integerNumber.floatValue() != 4294967296.0f || integerNumber.doubleValue() != 4294967297.0) return 9;
        if ((BigInteger)integerNumber != integer) return 27;
        if (escaped(integer).get() != integerObject) return 10;
        BigInteger absent = null;
        Object missing = borrowInteger(absent);
        if (missing != null || (BigInteger)missing != null || (Number)missing != null) return 11;

        BigDecimal decimal = new BigDecimal("123.75");
        Object decimalObject = borrowDecimal(decimal);
        if ((BigDecimal)decimalObject != decimal) return 12;
        if (!decimalObject.toString().equals("123.75")) return 13;
        if (decimalObject.getClass() != BigDecimal.class) return 14;
        if (!Number.class.isAssignableFrom(decimalObject.getClass())) return 15;
        Number decimalNumber = (Number)decimalObject;
        if (decimalNumber.intValue() != 123 || decimalNumber.longValue() != 123L) return 16;
        if (decimalNumber.floatValue() != 123.75f || decimalNumber.doubleValue() != 123.75) return 17;
        if ((BigDecimal)decimalNumber != decimal) return 28;
        Object scaleOne = new BigDecimal("1.0");
        Object scaleTwo = new BigDecimal("1.00");
        if (scaleOne.equals(scaleTwo) || scaleOne.hashCode() != 311 || scaleTwo.hashCode() != 3102) return 18;
        if (decimalObject.equals(integerObject)) return 19;
        try { BigDecimal wrong = (BigDecimal)integerObject; return 20; }
        catch (ClassCastException expected) { }
        return 0;
    }
    public static int references() {
        Function<String,Object> integers = integerFactory();
        Function<String,Object> decimals = decimalFactory();
        Object first = integers.apply("17");
        Object second = integers.apply("17");
        if (first == second || !first.equals(second)) return 21;
        if (first.getClass() != BigInteger.class || ((Number)first).intValue() != 17) return 22;
        Object decimal = decimals.apply("-12.75");
        if (((Number)decimal).intValue() != -12 || ((Number)decimal).longValue() != -12L) return 23;
        if (!decimal.toString().equals("-12.75") || decimal.getClass() != BigDecimal.class) return 24;
        try { integers.apply("bad"); return 25; }
        catch (NumberFormatException expected) { }
        try { decimals.apply(null); return 26; }
        catch (NullPointerException expected) { }
        return 0;
    }
    public static int run() { int result = core(); return result == 0 ? references() : result; }
    public static void main(String[] args) { System.out.println(run()); }
}
