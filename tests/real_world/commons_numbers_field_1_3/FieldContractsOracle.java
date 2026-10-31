import org.apache.commons.numbers.field.*;
import org.apache.commons.numbers.core.DD;
import org.apache.commons.numbers.fraction.Fraction;
import org.apache.commons.numbers.fraction.BigFraction;

/** Independent JVM oracle and translated client: all algorithms stay in production classes. */
public class FieldContractsOracle {
    static String show(FP64 value) { return Long.toString(Double.doubleToLongBits(value.doubleValue())); }
    static String show(DD value) { return Double.doubleToLongBits(value.hi()) + ":" + Double.doubleToLongBits(value.lo()); }
    static String show(Fraction value) { return value.getNumerator() + "/" + value.getDenominator(); }
    static String show(BigFraction value) { return value.getNumerator() + "/" + value.getDenominator(); }
    static <T> boolean same(Field<T> a, Field<T> b) { return a == b; }
    static <T> T add(Field<T> field, T a, T b) { return field.add(a, b); }
    static <T> T subtract(Field<T> field, T a, T b) { return field.subtract(a, b); }
    static <T> T negate(Field<T> field, T a) { return field.negate(a); }
    static <T> T scale(Field<T> field, T a) { return field.multiply(-3, a); }
    static <T> T multiply(Field<T> field, T a, T b) { return field.multiply(a, b); }
    static <T> T divide(Field<T> field, T a, T b) { return field.divide(a, b); }
    static <T> T reciprocal(Field<T> field, T a) { return field.reciprocal(a); }
    static <T> T one(Field<T> field) { return field.one(); }
    static <T> T zero(Field<T> field) { return field.zero(); }
    static void fp64() {
        Field<FP64> field = FP64Field.get();
        FP64 a = FP64.of(1.5);
        FP64 b = FP64.of(2.0);
        System.out.println("fp64.singleton=" + same(field, FP64Field.get()));
        System.out.println("fp64.identities=" + (one(field) == one(field)) + ":" + (zero(field) == zero(field)));
        System.out.println("fp64.add=" + show(add(field, a, b)));
        System.out.println("fp64.subtract=" + show(subtract(field, a, b)));
        System.out.println("fp64.negate=" + show(negate(field, a)));
        System.out.println("fp64.scale=" + show(scale(field, a)));
        System.out.println("fp64.multiply=" + show(multiply(field, a, b)));
        System.out.println("fp64.divide=" + show(divide(field, a, b)));
        System.out.println("fp64.reciprocal=" + show(reciprocal(field, a)));
        System.out.println("fp64.one=" + show(one(field)));
        System.out.println("fp64.zero=" + show(zero(field)));
        System.out.println("fp64.add-zero-alias=" + (add(field, a, zero(field)) == a));
    }
    static void dd() {
        Field<DD> field = DDField.get();
        DD a = DD.of(3.0);
        DD b = DD.of(2.0);
        System.out.println("dd.singleton=" + same(field, DDField.get()));
        System.out.println("dd.identities=" + (one(field) == one(field)) + ":" + (zero(field) == zero(field)));
        System.out.println("dd.add=" + show(add(field, a, b)));
        System.out.println("dd.subtract=" + show(subtract(field, a, b)));
        System.out.println("dd.negate=" + show(negate(field, a)));
        System.out.println("dd.scale=" + show(scale(field, a)));
        System.out.println("dd.multiply=" + show(multiply(field, a, b)));
        System.out.println("dd.divide=" + show(divide(field, a, b)));
        System.out.println("dd.reciprocal=" + show(reciprocal(field, a)));
        System.out.println("dd.one=" + show(one(field)));
        System.out.println("dd.zero=" + show(zero(field)));
        System.out.println("dd.add-zero-alias=" + (add(field, a, zero(field)) == a));
    }
    static void fraction() {
        Field<Fraction> field = FractionField.get();
        Fraction a = Fraction.of(2, 3);
        Fraction b = Fraction.of(3, 4);
        System.out.println("fraction.singleton=" + same(field, FractionField.get()));
        System.out.println("fraction.identities=" + (one(field) == one(field)) + ":" + (zero(field) == zero(field)));
        System.out.println("fraction.add=" + show(add(field, a, b)));
        System.out.println("fraction.subtract=" + show(subtract(field, a, b)));
        System.out.println("fraction.negate=" + show(negate(field, a)));
        System.out.println("fraction.scale=" + show(scale(field, a)));
        System.out.println("fraction.multiply=" + show(multiply(field, a, b)));
        System.out.println("fraction.divide=" + show(divide(field, a, b)));
        System.out.println("fraction.reciprocal=" + show(reciprocal(field, a)));
        System.out.println("fraction.one=" + show(one(field)));
        System.out.println("fraction.zero=" + show(zero(field)));
        System.out.println("fraction.add-zero-alias=" + (add(field, a, zero(field)) == a));
    }
    static void big() {
        Field<BigFraction> field = BigFractionField.get();
        BigFraction a = BigFraction.of(2, 3);
        BigFraction b = BigFraction.of(3, 4);
        System.out.println("big.singleton=" + same(field, BigFractionField.get()));
        System.out.println("big.identities=" + (one(field) == one(field)) + ":" + (zero(field) == zero(field)));
        System.out.println("big.add=" + show(add(field, a, b)));
        System.out.println("big.subtract=" + show(subtract(field, a, b)));
        System.out.println("big.negate=" + show(negate(field, a)));
        System.out.println("big.scale=" + show(scale(field, a)));
        System.out.println("big.multiply=" + show(multiply(field, a, b)));
        System.out.println("big.divide=" + show(divide(field, a, b)));
        System.out.println("big.reciprocal=" + show(reciprocal(field, a)));
        System.out.println("big.one=" + show(one(field)));
        System.out.println("big.zero=" + show(zero(field)));
        System.out.println("big.add-zero-alias=" + (add(field, a, zero(field)) == a));
    }
    static FP64 escaped() {
        Field<FP64> field = FP64Field.get();
        return add(field, FP64.of(2), FP64.of(3));
    }
    static void fp64Values() {
        FP64 positive = FP64.of(0.0);
        FP64 negative = FP64.of(-0.0);
        FP64 nan = FP64.of(Double.NaN);
        System.out.println("fp64.zero-equality=" + negative.equals(positive) + ":" + (negative.hashCode() == positive.hashCode()));
        System.out.println("fp64.zero-order=" + negative.compareTo(positive));
        System.out.println("fp64.nan=" + nan.equals(FP64.of(Double.NaN)) + ":" + nan.hashCode() + ":" + nan.compareTo(FP64.of(1)));
        System.out.println("fp64.other=" + positive.equals(null) + ":" + positive.equals("other"));
        System.out.println("fp64.new-identity=" + (FP64.of(1) == FP64.of(1)));
        System.out.println("fp64.value-identities=" + (FP64.of(4).zero() == FP64.of(5).zero()) + ":" + (FP64.of(4).one() == FP64.of(5).one()));
        System.out.println("fp64.separate-identities=" + (positive.zero() == FP64Field.get().zero()) + ":" + (positive.one() == FP64Field.get().one()));
        System.out.println("fp64.predicates=" + negative.isZero() + ":" + negative.isOne() + ":" + FP64.of(1).isOne());
        System.out.println("fp64.escape=" + show(escaped()));
        System.out.println("fp64.pow=" + show(FP64.of(2).pow(-3)) + ":" + show(FP64.of(2).pow(0)) + ":" + show(FP64.of(2).pow(3)));
        System.out.println("fp64.pow-alias=" + (positive.pow(0) == positive.one()));
        double[] values = {130.75, -130.75, 0.0, -0.0, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY};
        for (int i = 0; i < values.length; i++) {
            FP64 value = FP64.of(values[i]);
            System.out.println("fp64.convert." + i + "=" + value.byteValue() + ":" + value.intValue() + ":" + value.longValue() + ":" + Float.floatToIntBits(value.floatValue()));
        }
        System.out.println("fp64.text=" + FP64.of(-0.0).toString() + ":" + FP64.of(1.5).toString() + ":" + nan.toString());
        Field<FP64> field = FP64Field.get();
        System.out.println("fp64.zero-divide=" + show(divide(field, FP64.of(1), zero(field))) + ":" + show(reciprocal(field, FP64.of(-0.0))));
    }
    static <T> void nullInputs(String name, Field<T> field, T value) {
        try { add(field, null, value); System.out.println(name + ".null-add-left=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-add-left=NullPointerException"); }
        try { add(field, value, null); System.out.println(name + ".null-add-right=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-add-right=NullPointerException"); }
        try { subtract(field, null, value); System.out.println(name + ".null-subtract-left=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-subtract-left=NullPointerException"); }
        try { subtract(field, value, null); System.out.println(name + ".null-subtract-right=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-subtract-right=NullPointerException"); }
        try { negate(field, null); System.out.println(name + ".null-negate=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-negate=NullPointerException"); }
        try { scale(field, null); System.out.println(name + ".null-scale=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-scale=NullPointerException"); }
        try { multiply(field, null, value); System.out.println(name + ".null-multiply-left=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-multiply-left=NullPointerException"); }
        try { multiply(field, value, null); System.out.println(name + ".null-multiply-right=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-multiply-right=NullPointerException"); }
        try { divide(field, null, value); System.out.println(name + ".null-divide-left=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-divide-left=NullPointerException"); }
        try { divide(field, value, null); System.out.println(name + ".null-divide-right=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-divide-right=NullPointerException"); }
        try { reciprocal(field, null); System.out.println(name + ".null-reciprocal=accepted"); }
        catch (NullPointerException expected) { System.out.println(name + ".null-reciprocal=NullPointerException"); }
    }
    static void failures() {
        Field<FP64> field = FP64Field.get();
        try { add(field, null, FP64.of(1)); System.out.println("null.add-left=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.add-left=NullPointerException"); }
        try { add(field, FP64.of(1), null); System.out.println("null.add-right=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.add-right=NullPointerException"); }
        try { negate(field, null); System.out.println("null.negate=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.negate=NullPointerException"); }
        try { scale(field, null); System.out.println("null.scale=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.scale=NullPointerException"); }
        try { reciprocal(field, null); System.out.println("null.reciprocal=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.reciprocal=NullPointerException"); }
        try { zero((Field<FP64>) null); System.out.println("null.field=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.field=NullPointerException"); }
        try { FP64.of(1).compareTo(null); System.out.println("null.compare=accepted"); }
        catch (NullPointerException expected) { System.out.println("null.compare=NullPointerException"); }
        try { divide(FractionField.get(), Fraction.of(1), Fraction.ZERO); System.out.println("fraction.divide-zero=accepted"); }
        catch (ArithmeticException expected) { System.out.println("fraction.divide-zero=" + expected.getClass().getSimpleName()); }
        try { reciprocal(BigFractionField.get(), BigFraction.ZERO); System.out.println("big.reciprocal-zero=accepted"); }
        catch (ArithmeticException expected) { System.out.println("big.reciprocal-zero=" + expected.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        fp64(); dd(); fraction(); big(); fp64Values(); failures();
        nullInputs("fp64", FP64Field.get(), FP64.of(1));
        nullInputs("dd", DDField.get(), DD.of(1));
        nullInputs("fraction", FractionField.get(), Fraction.of(1));
        nullInputs("big", BigFractionField.get(), BigFraction.of(1));
    }
}
