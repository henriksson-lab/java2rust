public final class SignedPairOracle {
    private static final StringBuilder trace = new StringBuilder();

    private static final class Part implements Comparable<Part> {
        final String label;
        final int result;

        Part(String label, int result) {
            this.label = label;
            this.result = result;
        }

        @Override public int compareTo(Part other) {
            trace.append(label).append(other == null ? ":null;" : ":value;");
            return other == null ? Integer.MIN_VALUE : result;
        }
    }

    private static void row(String name, Object value) {
        System.out.println(name + "=" + value + "|" + trace);
        trace.setLength(0);
    }

    public static void main(String[] args) {
        SignedPair<Part> left = new SignedPair<>(new Part("left", 17));
        SignedPair<Part> right = new SignedPair<>(new Part("right", -19));
        SignedPair<Part> missing = new SignedPair<>(null);
        row("forward", left.compareMember(right));
        row("reverse", right.compareMember(left));
        row("nullArgument", left.compareMember(missing));
        try {
            missing.compareMember(right);
            throw new AssertionError("null receiver should fail");
        } catch (NullPointerException ex) {
            row("nullReceiver", ex.getClass().getSimpleName());
        }
    }
}
