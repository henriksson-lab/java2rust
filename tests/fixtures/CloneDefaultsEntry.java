interface CloneDefaultsConverter<T, E extends Throwable> {
    CloneDefaultsConverter<String, RuntimeException> DEFAULT = input -> input;
    T apply(String input) throws E;
}

class CloneDefaultsOther {
    static final CloneDefaultsOther DEFAULT = new CloneDefaultsOther();
}

class CloneDefaultsThird {
    static final CloneDefaultsThird DEFAULT = new CloneDefaultsThird();
}

public class CloneDefaultsEntry implements Cloneable {
    static class Cell { int value; }
    static int constructions;
    Cell cell = new Cell();
    CloneDefaultsConverter<String, RuntimeException> converter = CloneDefaultsConverter.DEFAULT;
    String label = "retained";
    int scalar;

    CloneDefaultsEntry() { constructions++; }

    CloneDefaultsEntry copy() throws CloneNotSupportedException {
        return (CloneDefaultsEntry) super.clone();
    }

    public static int run() throws CloneNotSupportedException {
        constructions = 0;
        CloneDefaultsEntry original = new CloneDefaultsEntry();
        original.scalar = 7;
        original.cell.value = 11;
        CloneDefaultsEntry alias = original;
        CloneDefaultsEntry copy = alias.copy();
        if (copy == original || copy == alias || constructions != 1) return 1;
        if (copy.cell != original.cell || copy.converter != original.converter) return 2;
        if (copy.label != original.label || copy.scalar != 7) return 3;
        copy.scalar = 19;
        copy.cell.value = 23;
        if (original.scalar != 7 || alias.cell.value != 23) return 4;
        if (copy.converter.apply(copy.label) != original.label) return 5;
        return 0;
    }

    public static void main(String[] args) throws CloneNotSupportedException {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
