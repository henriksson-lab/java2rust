import htsjdk.samtools.util.ComparableTuple;
import htsjdk.samtools.util.Tuple;

public final class HtsjdkComparableTupleOracle {
    private static final StringBuilder trace = new StringBuilder();

    private static final class Part implements Comparable<Part> {
        private final String label;
        private final int value;

        private Part(String label, int value) {
            this.label = label;
            this.value = value;
        }

        @Override
        public int compareTo(Part other) {
            trace.append(label).append(".compare;");
            return value - other.value;
        }

        @Override
        public boolean equals(Object other) {
            trace.append(label).append(".equals;");
            return other instanceof Part && value == ((Part) other).value;
        }

        @Override
        public int hashCode() {
            trace.append(label).append(".hash;");
            return value;
        }

        @Override
        public String toString() {
            trace.append(label).append(".text;");
            return label;
        }
    }

    private static void row(String name, Object result) {
        System.out.println(name + "=" + result + "|" + trace);
        trace.setLength(0);
    }

    public static void main(String[] args) {
        Part a = new Part("a", 19);
        Part b = new Part("b", 31);
        ComparableTuple<Part, Part> tuple = new ComparableTuple<>(a, b);
        Tuple<?, ?> parent = tuple;
        Comparable<ComparableTuple<Part, Part>> comparable = tuple;
        row("identity", parent.a == a && parent.b == b);
        row("first", comparable.compareTo(new ComparableTuple<>(new Part("rightA", 2), b)));
        row("second", comparable.compareTo(new ComparableTuple<>(new Part("rightA", 19), new Part("rightB", 50))));
        row("class", parent.equals(new Tuple<>(a, b)));
        row("equal", parent.equals(new ComparableTuple<>(new Part("rightA", 19), new Part("rightB", 31))));
        row("hash", parent.hashCode());
        row("text", parent.toString());
        Tuple<Part, Part> nullable = new Tuple<>(null, b);
        row("nullableEqual", nullable.equals(new Tuple<>(null, new Part("rightB", 31))));
        row("nullableUnequal", nullable.equals(new Tuple<>(a, b)));
        row("nullableHash", nullable.hashCode());
        row("nullableText", nullable.toString());
        try {
            new ComparableTuple<>(a, null);
            throw new AssertionError("comparable tuple accepted null");
        } catch (IllegalArgumentException ex) {
            row("nullConstructor", ex.getMessage());
        }
    }
}
