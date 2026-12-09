import org.apache.commons.text.similarity.EditDistance;
import org.apache.commons.text.similarity.LevenshteinDetailedDistance;
import org.apache.commons.text.similarity.LevenshteinDistance;
import org.apache.commons.text.similarity.LevenshteinResults;
import org.apache.commons.text.similarity.SimilarityScore;

public final class CommonsTextLevenshteinOracle {
    private static final String[] INPUTS = {
        "", "a", "b", "ab", "ba", "aaa", "baba", "aaaaab",
        "aa", "aab",
        "kitten", "sitting", "\u00e9", "\u0065\u0301", "\ud83d\ude00",
        "\ud83d\ude01", "\ud83d", "\ude00"
    };

    private static final class ObservedSequence implements CharSequence {
        private final String contents;
        private final IllegalStateException failure;
        private final int failIndex;
        private String trace = "";

        ObservedSequence(String contents, int failIndex, IllegalStateException failure) {
            this.contents = contents;
            this.failIndex = failIndex;
            this.failure = failure;
        }

        public int length() {
            trace += "L;";
            return contents.length();
        }

        public char charAt(int index) {
            trace += "C" + index + ";";
            if (index == failIndex) {
                throw failure;
            }
            return contents.charAt(index);
        }

        public CharSequence subSequence(int start, int end) {
            trace += "S" + start + "," + end + ";";
            return contents.substring(start, end);
        }

        @Override
        public String toString() {
            throw new AssertionError("Distance must read UTF-16 through CharSequence");
        }
    }

    private static String fields(LevenshteinResults result) {
        return result.getDistance() + "," + result.getInsertCount() + ","
                + result.getDeleteCount() + "," + result.getSubstituteCount();
    }

    private static void matrix() {
        Integer[] thresholds = {null, 0, 1, 2, 4, 8, Integer.MAX_VALUE};
        for (int t = 0; t < thresholds.length; t++) {
            Integer threshold = thresholds[t];
            LevenshteinDistance simple = new LevenshteinDistance(threshold);
            LevenshteinDetailedDistance detailed = new LevenshteinDetailedDistance(threshold);
            System.out.println("threshold/" + t + "=" + simple.getThreshold() + "," + detailed.getThreshold());
            for (int left = 0; left < INPUTS.length; left++) {
                for (int right = 0; right < INPUTS.length; right++) {
                    String a = INPUTS[left];
                    String b = INPUTS[right];
                    System.out.println("pair/" + t + "/" + left + "/" + right + "="
                            + simple.apply(a, b) + ";" + fields(detailed.apply(a, b)));
                }
            }
        }
    }

    private static void invalidInputs() {
        try {
            new LevenshteinDistance(-1);
        } catch (IllegalArgumentException ex) {
            System.out.println("simple/negative=" + ex.getMessage());
        }
        try {
            new LevenshteinDetailedDistance(-1);
        } catch (IllegalArgumentException ex) {
            System.out.println("detailed/negative=" + ex.getMessage());
        }
        try {
            LevenshteinDistance.getDefaultInstance().apply(null, "x");
        } catch (IllegalArgumentException ex) {
            System.out.println("simple/null-left=" + ex.getMessage());
        }
        try {
            new LevenshteinDistance(1).apply("x", null);
        } catch (IllegalArgumentException ex) {
            System.out.println("simple/null-right=" + ex.getMessage());
        }
        try {
            new LevenshteinDetailedDistance(1).apply(null, "x");
        } catch (IllegalArgumentException ex) {
            System.out.println("detailed/null-left=" + ex.getMessage());
        }
        try {
            LevenshteinDetailedDistance.getDefaultInstance().apply("x", null);
        } catch (IllegalArgumentException ex) {
            System.out.println("detailed/null-right=" + ex.getMessage());
        }
    }

    private static void observations() {
        LevenshteinDistance simple = LevenshteinDistance.getDefaultInstance();
        LevenshteinDetailedDistance detailed = LevenshteinDetailedDistance.getDefaultInstance();
        System.out.println("singleton=" + (simple == LevenshteinDistance.getDefaultInstance())
                + "," + (detailed == LevenshteinDetailedDistance.getDefaultInstance()));
        EditDistance<Integer> scalar = simple;
        SimilarityScore<LevenshteinResults> counts = detailed;
        SimilarityScore<Integer> scalarParent = scalar;
        EditDistance<LevenshteinResults> detailedChild = detailed;
        System.out.println("interface/parent-and-child=" + scalarParent.apply("ab", "b")
                + ";" + fields(detailedChild.apply("a", "ba")));
        ObservedSequence left = new ObservedSequence("\ud83d\ude00abc", -1, null);
        ObservedSequence right = new ObservedSequence("\ud83d\ude01ac", -1, null);
        System.out.println("interface/scalar=" + scalar.apply(left, right) + ";" + left.trace + ";" + right.trace);
        left.trace = "";
        right.trace = "";
        LevenshteinResults first = counts.apply(left, right);
        System.out.println("interface/detailed=" + fields(first) + ";" + left.trace + ";" + right.trace);

        IllegalStateException sentinel = new IllegalStateException("charAt sentinel");
        ObservedSequence failing = new ObservedSequence("a", 0, sentinel);
        try {
            scalar.apply(failing, "b");
        } catch (IllegalStateException ex) {
            System.out.println("interface/throw=" + (ex == sentinel) + ";" + failing.trace);
        }
        LevenshteinResults copy = new LevenshteinResults(first.getDistance(), first.getInsertCount(),
                first.getDeleteCount(), first.getSubstituteCount());
        Integer boxed = Integer.valueOf(1000);
        LevenshteinResults nullable = new LevenshteinResults(null, 2, null, boxed);
        Object otherClass = "wrong class";
        System.out.println("result/equals=" + first.equals(first) + "," + first.equals(copy)
                + "," + first.equals(null) + "," + first.equals(otherClass) + "," + first.equals(nullable));
        System.out.println("result/hash=" + first.hashCode() + "," + copy.hashCode() + "," + nullable.hashCode());
        System.out.println("result/text=" + first.toString() + ";" + nullable.toString());
        System.out.println("result/retained-box=" + (nullable.getSubstituteCount() == boxed));
    }

    private static void thresholdCallbacks() {
        IllegalStateException sentinel = new IllegalStateException("outside stripe");
        ObservedSequence left = new ObservedSequence("a", -1, null);
        ObservedSequence right = new ObservedSequence("abc", 1, sentinel);
        System.out.println("threshold/scalar-callback=" + new LevenshteinDistance(0).apply(left, right)
                + ";" + left.trace + ";" + right.trace);
        left.trace = "";
        right.trace = "";
        try {
            new LevenshteinDetailedDistance(0).apply(left, right);
        } catch (IllegalStateException ex) {
            System.out.println("threshold/detailed-callback=" + (ex == sentinel)
                    + ";" + left.trace + ";" + right.trace);
        }
        right.trace = "";
        try {
            new LevenshteinDetailedDistance(0).apply(null, right);
        } catch (IllegalArgumentException ex) {
            System.out.println("threshold/null-before-callback=" + right.trace + ";" + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        matrix();
        invalidInputs();
        observations();
        thresholdCallbacks();
    }
}
