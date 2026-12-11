import org.broadinstitute.hellbender.utils.Trilean;

public final class GatkTrileanOracle {
    public static void main(String[] args) {
        for (boolean value : new boolean[] {false, true}) {
            Trilean result = Trilean.of(value);
            System.out.println("of=" + value + "|" + result.name() + "|" + result.ordinal());
        }
        for (Trilean value : Trilean.values()) {
            System.out.println("value=" + value.name() + "|" + value.ordinal()
                    + "|" + (Trilean.valueOf(value.name()) == value));
        }
        Trilean[] snapshot = Trilean.values();
        snapshot[0] = Trilean.UNKNOWN;
        System.out.println("values-copy=" + Trilean.values()[0].name());
        try {
            Trilean.valueOf("true");
        } catch (IllegalArgumentException ex) {
            System.out.println("lowercase=" + ex.getClass().getName());
        }
        try {
            Trilean.valueOf(null);
        } catch (NullPointerException ex) {
            System.out.println("null=" + ex.getClass().getName());
        }
    }
}
