import java.util.Optional;

public final class OptionalIfPresentCheckedOracle {
    private static void nullAction(String name, Optional<String> value) {
        var trace = new OptionalIfPresentChecked.Trace();
        try {
            OptionalIfPresentChecked.checkNullAction(value, trace);
            System.out.println(name + "=ok|" + trace.events());
        } catch (NullPointerException ex) {
            System.out.println(name + "=java.lang.NullPointerException|" + trace.events());
        }
    }

    public static void main(String[] args) {
        nullAction("empty", Optional.empty());
        nullAction("presentNullAction", Optional.of("value"));
        nullAction("nullReceiver", null);

        var marker = new IllegalStateException("same Java object");
        var argumentTrace = new OptionalIfPresentChecked.Trace();
        try {
            OptionalIfPresentChecked.checkArgumentThrow(null, argumentTrace, marker);
        } catch (IllegalStateException ex) {
            System.out.println("argumentThrow=" + (ex == marker) + "|" + argumentTrace.events());
        }

        var callbackTrace = new OptionalIfPresentChecked.Trace();
        try {
            OptionalIfPresentChecked.checkSelectedPayload(callbackTrace, marker);
        } catch (IllegalStateException ex) {
            System.out.println("callbackThrow=" + (ex == marker) + "|" + callbackTrace.events());
        }
    }
}
