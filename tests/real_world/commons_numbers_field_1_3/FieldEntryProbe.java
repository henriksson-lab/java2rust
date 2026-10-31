import org.apache.commons.numbers.field.Field;
import org.apache.commons.numbers.field.FP64;
import org.apache.commons.numbers.field.FP64Field;
import org.apache.commons.numbers.field.DDField;
import org.apache.commons.numbers.field.FractionField;
import org.apache.commons.numbers.field.BigFractionField;
import org.apache.commons.numbers.core.DD;
import org.apache.commons.numbers.fraction.Fraction;
import org.apache.commons.numbers.fraction.BigFraction;

/** Entry feasibility witness; this is not the complete acceptance oracle. */
public class FieldEntryProbe {
    static <T> T compute(Field<T> field, T a, T b) {
        Field<T> alias = field;
        if (alias != field) throw new IllegalStateException("field alias");
        return alias.add(alias.multiply(a, b), alias.one());
    }

    public static void main(String[] args) {
        Field<FP64> first = FP64Field.get();
        Field<FP64> second = FP64Field.get();
        System.out.println("singleton=" + (first == second));
        FP64 value = compute(first, FP64.of(1.5), FP64.of(2.0));
        System.out.println("fp64=" + Double.doubleToLongBits(value.doubleValue()));
        DD dd = compute(DDField.get(), DD.of(1.5), DD.of(2.0));
        System.out.println("dd=" + Double.doubleToLongBits(dd.hi()) + ":" + Double.doubleToLongBits(dd.lo()));
        Fraction fraction = compute(FractionField.get(), Fraction.of(2, 3), Fraction.of(3, 4));
        System.out.println("fraction=" + fraction.getNumerator() + "/" + fraction.getDenominator());
        BigFraction big = compute(BigFractionField.get(), BigFraction.of(2, 3), BigFraction.of(3, 4));
        System.out.println("big=" + big.getNumerator() + "/" + big.getDenominator());
        System.out.println("narrow=" + FP64.of(130.0).byteValue() + ":" + FP64.of(-130.0).byteValue());
        try {
            FP64Field.get().add(null, FP64.of(1.0));
            System.out.println("null=accepted");
        } catch (NullPointerException expected) {
            System.out.println("null=NullPointerException");
        }
    }
}
