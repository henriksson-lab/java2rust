import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

public final class CheckedStringMapCollector {
    public static Map<String, Integer> divide(List<String> words) {
        return words.stream().collect(Collectors.toMap(
                key -> key, value -> Integer.valueOf(12 / (value.length() - 2))));
    }

    public static Map<String, Integer> lengths(List<String> words) {
        return words.stream().collect(Collectors.toMap(key -> key, label -> label.length()));
    }

    public static Map<String, Integer> scores(List<String> words) {
        return words.stream().collect(Collectors.toMap(key -> key, label -> score(label)));
    }

    private static int score(String label) {
        return 12 / (label.length() - 2);
    }

    public static String caught(List<String> words) {
        try {
            words.stream().collect(Collectors.toMap(
                    key -> key, __java_collector_key -> Integer.valueOf(__java_collector_key.length())));
            return "ok";
        } catch (IllegalStateException failure) {
            return failure.getMessage();
        }
    }

    public static int caughtDuplicate(List<String> words) {
        try {
            words.stream().collect(Collectors.toMap(key -> key, value -> Integer.valueOf(value.length())));
            return 0;
        } catch (IllegalStateException failure) {
            return 1;
        }
    }
}
