import org.locationtech.jts.util.Assert;
import org.locationtech.jts.util.AssertionFailedException;

public final class JtsAssertFullCaller {
    private static String trace = "";

    private static final class Probe {
        private final String label;
        private final boolean answer;

        Probe(String label, boolean answer) {
            this.label = label;
            this.answer = answer;
        }

        @Override public boolean equals(Object other) {
            trace = trace + "equals:" + label + ";";
            return answer;
        }

        @Override public String toString() {
            trace = trace + "text:" + label + ";";
            return label;
        }
    }

    private static void invoke(int scenario) {
        if (scenario == 0) Assert.isTrue(true);
        if (scenario == 1) Assert.isTrue(true, "unused");
        if (scenario == 2) Assert.isTrue(false);
        if (scenario == 3) Assert.isTrue(false, "");
        if (scenario == 4) Assert.equals(new Probe("expected", true), new Probe("success", true));
        if (scenario == 5) Assert.equals(new Probe("expected", true), new Probe("actual", false), "detail");
        if (scenario == 6) Assert.equals(null, new Probe("actual", false));
        if (scenario == 7) Assert.equals(new Probe("expected", true), null);
        if (scenario == 8) Assert.shouldNeverReachHere();
        if (scenario == 9) Assert.shouldNeverReachHere("detail");
    }

    public static String observe(int scenario) {
        trace = "";
        try {
            invoke(scenario);
            return "returned|" + trace;
        } catch (AssertionFailedException failure) {
            return failure.getClass().getName() + "|" + failure.getMessage() + "|" + trace;
        } catch (RuntimeException failure) {
            return failure.getClass().getName() + "|-|" + trace;
        }
    }

    public static String constructors() {
        AssertionFailedException plain = new AssertionFailedException();
        AssertionFailedException detail = new AssertionFailedException("constructed");
        return plain.getMessage() + "|" + detail.getMessage() + "|"
                + (detail instanceof RuntimeException);
    }
}
