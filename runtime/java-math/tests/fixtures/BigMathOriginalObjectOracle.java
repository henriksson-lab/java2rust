import java.math.BigInteger;
import java.math.BigDecimal;
import java.io.Serializable;
public final class BigMathOriginalObjectOracle {
    static final String[] INTEGERS = {
        "0", "1", "-1", "127", "-128", "4294967295", "4294967296",
        "18446744073709551615", "-18446744073709551615", "18446745173221179393",
        "123456789012345678901234567890123456789012345678901234567890"
    };
    static final String[] DECIMALS = {
        "0", "0.00", "1.0", "1.00", "-12345.67890", "1E+12", "-1E-12",
        "18446744073709551615.123456789", "-123456789012345678901234567890.00001",
        "-123.99", "4294967296.75", "-9223372036854775809.9", "1E+100", "1E-100", "0E+100"
    };
    static void row(String kind, String input, Object value, Object equal) {
        Object alias = value;
        Class<?> type = value.getClass();
        Number numeric = (Number)value;
        System.out.println(kind + "\t" + input + "\t" + value.toString() + "\t" + value.hashCode()
            + "\t" + value.equals(equal) + "\t" + value.equals(null)
            + "\t" + (value == alias) + "\t" + (value == equal)
            + "\t" + type.getName() + "\t" + Number.class.isAssignableFrom(type)
            + "\t" + Object.class.isAssignableFrom(type)
            + "\t" + Serializable.class.isAssignableFrom(type)
            + "\t" + Comparable.class.isAssignableFrom(type)
            + "\t" + numeric.intValue() + "\t" + numeric.longValue()
            + "\t" + Integer.toUnsignedString(Float.floatToIntBits(numeric.floatValue()))
            + "\t" + Long.toUnsignedString(Double.doubleToLongBits(numeric.doubleValue())));
    }
    public static void main(String[] args) {
        for (String text : INTEGERS) row("I", text, new BigInteger(text), new BigInteger(text));
        for (String text : DECIMALS) row("D", text, new BigDecimal(text), new BigDecimal(text));
        BigDecimal first = new BigDecimal("1.0"), second = new BigDecimal("1.00");
        System.out.println("scale\t" + first.equals(second) + "\t" + first.hashCode() + "\t" + second.hashCode());
    }
}
