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
        if (!"Duplicate key a (attempted merging values 1 and 1)".equals(
                CheckedStringMapCollector.caught(List.of("a", "a")))) throw new AssertionError();
        if (!"ok".equals(CheckedStringMapCollector.caught(List.of("a", "abc")))) throw new AssertionError();
        if (CheckedStringMapCollector.caughtDuplicate(List.of("a", "a")) != 1) throw new AssertionError();
        System.out.println(0);
    }
}
