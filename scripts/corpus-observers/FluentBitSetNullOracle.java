import org.apache.commons.lang3.util.FluentBitSet;

public final class FluentBitSetNullOracle {
    public static void main(String[] args) {
        FluentBitSet set = new FluentBitSet().set(1);
        try {
            set.and((FluentBitSet) null);
        } catch (NullPointerException ex) {
            System.out.println("null-and|" + set);
        }
        try {
            set.intersects((FluentBitSet) null);
        } catch (NullPointerException ex) {
            System.out.println("null-intersects|" + set);
        }
        try {
            set.clear((int[]) null);
        } catch (NullPointerException ex) {
            System.out.println("null-clear|" + set);
        }
        try {
            set.set((int[]) null);
        } catch (NullPointerException ex) {
            System.out.println("null-set|" + set);
        }
        try {
            set.or((FluentBitSet[]) null);
        } catch (NullPointerException ex) {
            System.out.println("null-or-array|" + set);
        }
        try {
            set.or(new FluentBitSet().set(3), null);
        } catch (NullPointerException ex) {
            System.out.println("null-or-element|" + set);
        }
    }
}
