package acceptance;

import java.text.DecimalFormatSymbols;
import java.util.Locale;
import java.util.function.DoubleFunction;
import java.util.function.Supplier;
import org.apache.commons.text.numbers.DoubleFormat;

public final class TextDoubleFormatOracle {
    private static void modes() {
        for (DoubleFormat mode : DoubleFormat.values()) {
            DoubleFunction<String> format = mode.builder().get();
            System.out.println("mode|" + mode.name() + "|" + format.apply(12345.625)
                    + "|" + format.apply(-0.000125) + "|" + format.apply(1.0)
                    + "|" + format.apply(9999999.0) + "|" + format.apply(10000000.0)
                    + "|" + format.apply(0.001) + "|" + format.apply(0.0009));
        }
    }

    private static void rounding() {
        DoubleFunction<String> precision = DoubleFormat.PLAIN.builder().maxPrecision(2).get();
        System.out.println("half-even|" + precision.apply(1.25) + "|" + precision.apply(1.75)
                + "|" + precision.apply(-1.25) + "|" + precision.apply(9.95)
                + "|" + precision.apply(95.0));
        DoubleFunction<String> decimal = DoubleFormat.PLAIN.builder().minDecimalExponent(-2).get();
        System.out.println("round-decimal|" + decimal.apply(0.125) + "|" + decimal.apply(0.375)
                + "|" + decimal.apply(-0.004) + "|" + decimal.apply(99.995));
        DoubleFunction<String> mixed = DoubleFormat.MIXED.builder().maxPrecision(3)
                .plainFormatMinDecimalExponent(-2).plainFormatMaxDecimalExponent(2).get();
        System.out.println("transition|" + mixed.apply(999.0) + "|" + mixed.apply(999.5)
                + "|" + mixed.apply(0.01) + "|" + mixed.apply(0.009995));
    }

    private static void snapshots() {
        DoubleFormat.Builder builder = DoubleFormat.SCIENTIFIC.builder();
        Supplier<DoubleFunction<String>> supplier = builder;
        DoubleFunction<String> before = supplier.get();
        boolean sameBuilder = builder.alwaysIncludeExponent(true).includeFractionPlaceholder(false)
                .exponentSeparator(" exp ").allowSignedZero(true) == builder;
        DoubleFunction<String> after = supplier.get();
        builder.exponentSeparator("later").allowSignedZero(false);
        DoubleFunction<String> latest = supplier.get();
        System.out.println("snapshots|" + sameBuilder + "|" + before.apply(1.0)
                + "|" + after.apply(1.0) + "|" + latest.apply(1.0)
                + "|" + before.apply(-0.0) + "|" + after.apply(-0.0)
                + "|" + latest.apply(-0.0));
    }

    private static void symbols() {
        DecimalFormatSymbols symbols = new DecimalFormatSymbols(Locale.ROOT);
        symbols.setZeroDigit('\u0660');
        symbols.setDecimalSeparator('\u066b');
        symbols.setGroupingSeparator('\u066c');
        symbols.setMinusSign('\u2212');
        symbols.setExponentSeparator("\u00d710^");
        symbols.setInfinity("\u221e");
        symbols.setNaN("\u2205");
        DoubleFormat.Builder plainBuilder = DoubleFormat.PLAIN.builder().groupThousands(true).formatSymbols(symbols);
        DoubleFunction<String> plain = plainBuilder.get();
        DoubleFunction<String> scientific = DoubleFormat.SCIENTIFIC.builder().formatSymbols(symbols).get();
        symbols.setDecimalSeparator(':');
        symbols.setZeroDigit('0');
        DoubleFunction<String> custom = DoubleFormat.PLAIN.builder().digits("abcdefghij")
                .decimalSeparator(':').minusSign('!').allowSignedZero(true).get();
        System.out.println("unicode|" + plain.apply(-12345.625) + "|" + scientific.apply(-0.000125)
                + "|" + plainBuilder.get().apply(123.25) + "|" + custom.apply(-10.25)
                + "|" + custom.apply(-0.0));
        System.out.println("nonfinite|" + plain.apply(Double.NaN) + "|"
                + plain.apply(Double.POSITIVE_INFINITY) + "|" + plain.apply(Double.NEGATIVE_INFINITY));
    }

    private static void validation() {
        DoubleFormat.Builder builder = DoubleFormat.PLAIN.builder();
        try { builder.digits("123"); } catch (IllegalArgumentException ex) {
            System.out.println("invalid-digits|" + ex.getMessage());
        }
        try { builder.digits(null); } catch (NullPointerException ex) {
            System.out.println("null-digits|" + ex.getMessage());
        }
        try { builder.exponentSeparator(null); } catch (NullPointerException ex) {
            System.out.println("null-exponent|" + ex.getMessage());
        }
        try { builder.formatSymbols(null); } catch (NullPointerException ex) {
            System.out.println("null-symbols|" + ex.getMessage());
        }
        try { builder.infinity(null); } catch (NullPointerException ex) {
            System.out.println("null-infinity|" + ex.getMessage());
        }
        try { builder.nan(null); } catch (NullPointerException ex) {
            System.out.println("null-nan|" + ex.getMessage() + "|" + builder.get().apply(2.5));
        }
    }

    public static void main(String[] args) {
        modes();
        rounding();
        snapshots();
        symbols();
        validation();
    }
}
