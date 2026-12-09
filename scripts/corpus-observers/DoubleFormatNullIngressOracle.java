package acceptance;

import java.text.DecimalFormatSymbols;
import java.util.Locale;
import java.util.function.DoubleFunction;
import org.apache.commons.text.numbers.DoubleFormat;

public final class DoubleFormatNullIngressOracle {
    public static void main(String[] args) {
        DoubleFormat.Builder builder = DoubleFormat.SCIENTIFIC.builder().alwaysIncludeExponent(true);
        DecimalFormatSymbols symbols = new DecimalFormatSymbols(Locale.ROOT);
        symbols.setDecimalSeparator(':');
        symbols.setMinusSign('!');
        symbols.setExponentSeparator("exp");
        symbols.setInfinity(null);
        try {
            builder.formatSymbols(symbols);
            throw new AssertionError("formatSymbols must reject null infinity");
        } catch (NullPointerException expected) {
            DoubleFunction<String> snapshot = builder.build();
            System.out.println("infinity|" + expected.getMessage() + "|" + snapshot.apply(-1.25)
                    + "|" + snapshot.apply(Double.NEGATIVE_INFINITY) + "|" + snapshot.apply(Double.NaN));
        }

        symbols.setInfinity("inf");
        symbols.setNaN(null);
        symbols.setDecimalSeparator(',');
        try {
            builder.formatSymbols(symbols);
            throw new AssertionError("formatSymbols must reject null NaN");
        } catch (NullPointerException expected) {
            DoubleFunction<String> snapshot = builder.build();
            System.out.println("nan|" + expected.getMessage() + "|" + snapshot.apply(-1.25)
                    + "|" + snapshot.apply(Double.NEGATIVE_INFINITY) + "|" + snapshot.apply(Double.NaN));
        }
    }
}
