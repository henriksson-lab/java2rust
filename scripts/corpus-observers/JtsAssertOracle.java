import org.locationtech.jts.util.Assert;
import org.locationtech.jts.util.AssertionFailedException;

public final class JtsAssertOracle {
    private static final StringBuilder trace = new StringBuilder();

    private static final class Probe {
        private final String label;
        private final boolean answer;
        Probe(String label, boolean answer) {
            this.label = label;
            this.answer = answer;
        }

        @Override public boolean equals(Object other) {
            trace.append("equals:").append(label).append(';');
            return answer;
        }

        @Override public String toString() {
            trace.append("text:").append(label).append(';');
            return label;
        }
    }

    public static void main(String[] args) {
        attempt("true", () -> Assert.isTrue(true));
        attempt("true-message", () -> Assert.isTrue(true, "unused"));
        attempt("false", () -> Assert.isTrue(false));
        attempt("false-message", () -> Assert.isTrue(false, ""));
        Probe expected = new Probe("expected", true);
        Probe success = new Probe("success", true);
        Probe fail = new Probe("actual", false);
        attempt("equals-success", () -> Assert.equals(expected, success));
        attempt("equals-failure", () -> Assert.equals(expected, fail, "detail"));
        attempt("equals-failure-no-message", () -> Assert.equals(null, fail));
        attempt("equals-null-receiver", () -> Assert.equals(expected, null));
        attempt("never", Assert::shouldNeverReachHere);
        attempt("never-message", () -> Assert.shouldNeverReachHere("detail"));
        AssertionFailedException plain = new AssertionFailedException();
        AssertionFailedException detail = new AssertionFailedException("constructed");
        System.out.println("construct=" + plain.getMessage() + "|" + detail.getMessage()
                + "|" + (detail instanceof RuntimeException));
    }

    private static void attempt(String label, Runnable operation) {
        trace.setLength(0);
        try {
            operation.run();
            System.out.println(label + "=returned|" + trace);
        } catch (RuntimeException ex) {
            String detail = ex instanceof AssertionFailedException ? String.valueOf(ex.getMessage()) : "-";
            System.out.println(label + "=" + ex.getClass().getName() + "|" + detail + "|" + trace);
        }
    }
}
