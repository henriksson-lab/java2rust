import java.util.List;

public final class CheckedStringMapCollectorReference {
    public static void main(String[] args) {
        try {
            CheckedStringMapCollector.divide(List.of("a", "xx", "a"));
            throw new AssertionError("the failing mapper was skipped");
        } catch (ArithmeticException expected) {
            if (!"/ by zero".equals(expected.getMessage())) throw new AssertionError(expected);
        }
        try {
            CheckedStringMapCollector.divide(List.of("a", "a", "xx"));
            throw new AssertionError("the duplicate was replaced");
        } catch (IllegalStateException expected) {
            if (!"Duplicate key a (attempted merging values -12 and -12)".equals(expected.getMessage())) {
                throw new AssertionError(expected);
            }
        }
        String first = new String("a");
        var result = CheckedStringMapCollector.divide(List.of(first, "xyz"));
        if (result.get(first) != -12 || result.get("xyz") != 12
                || result.keySet().stream().noneMatch(key -> key == first)) {
            throw new AssertionError(result);
        }
        var lengths = CheckedStringMapCollector.lengths(List.of(first, "xyz"));
        if (lengths.get(first) != 1 || lengths.get("xyz") != 3) throw new AssertionError(lengths);
        var scores = CheckedStringMapCollector.scores(List.of(first, "xyz"));
        if (scores.get(first) != -12 || scores.get("xyz") != 12) throw new AssertionError(scores);
        try {
            CheckedStringMapCollector.scores(List.of("a", "xx", "a"));
            throw new AssertionError("the failing primitive mapper was skipped");
        } catch (ArithmeticException expected) {
            if (!"/ by zero".equals(expected.getMessage())) throw new AssertionError(expected);
        }
        try {
            CheckedStringMapCollector.scores(List.of("a", "a", "xx"));
            throw new AssertionError("the duplicate from the primitive mapper was replaced");
        } catch (IllegalStateException expected) {
            if (!"Duplicate key a (attempted merging values -12 and -12)".equals(expected.getMessage())) {
                throw new AssertionError(expected);
            }
        }
        if (!"Duplicate key a (attempted merging values 1 and 1)".equals(
                CheckedStringMapCollector.caught(List.of("a", "a")))) throw new AssertionError();
        if (!"ok".equals(CheckedStringMapCollector.caught(List.of("a", "abc")))) throw new AssertionError();
        if (CheckedStringMapCollector.caughtDuplicate(List.of("a", "a")) != 1) throw new AssertionError();
        System.out.println(0);
    }
}
