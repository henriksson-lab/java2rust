import java.util.Arrays;
import java.util.Optional;
import java.util.function.Consumer;

public final class OptionalIfPresentChecked {
    public static final class Trace {
        private int events;

        public int events() {
            return events;
        }

        public void add(int event) {
            events = 10 * events + event;
        }
    }

    private static Consumer<String> absentAction(Trace trace) {
        trace.add(9);
        return null;
    }

    public static void checkNullAction(Optional<String> optional, Trace trace) {
        optional.ifPresent(absentAction(trace));
        trace.add(8);
    }

    private static Consumer<String> failingAction(Trace trace, IllegalStateException marker) {
        trace.add(9);
        throw marker;
    }

    public static void checkArgumentThrow(Optional<String> optional, Trace trace, IllegalStateException marker) {
        optional.ifPresent(failingAction(trace, marker));
        trace.add(8);
    }

    public static void checkSelectedPayload(Trace trace, IllegalStateException marker) {
        Arrays.asList("ignored", "selected", "later").stream()
                .filter(s -> !s.equals("ignored"))
                .findFirst()
                .ifPresent(s -> {
                    trace.add(s.equals("selected") ? 7 : 6);
                    throw marker;
                });
        trace.add(8);
    }
}
