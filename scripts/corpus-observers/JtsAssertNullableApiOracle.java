import org.locationtech.jts.util.Assert;
import org.locationtech.jts.util.AssertionFailedException;

public final class JtsAssertNullableApiOracle {
    public static void main(String[] args) {
        row("true", () -> Assert.isTrue(true));
        row("true-message", () -> Assert.isTrue(true, "unused"));
        row("false", () -> Assert.isTrue(false));
        row("false-message", () -> Assert.isTrue(false, ""));
        row("equals-success", () -> Assert.equals(new String("same"), new String("same")));
        row("equals-failure", () -> Assert.equals("expected", "actual", "detail"));
        row("null-expected", () -> Assert.equals(null, "actual"));
        row("null-receiver", () -> Assert.equals("expected", null, "detail"));
        row("never", Assert::shouldNeverReachHere);
        row("never-message", () -> Assert.shouldNeverReachHere("detail"));
        AssertionFailedException plain = new AssertionFailedException();
        AssertionFailedException detail = new AssertionFailedException("constructed");
        System.out.println("construct=" + plain.getMessage() + "|" + detail.getMessage()
                + "|" + (detail instanceof RuntimeException));
    }

    private static void row(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + "=returned");
        } catch (RuntimeException failure) {
            String detail = failure instanceof NullPointerException ? "-" : String.valueOf(failure.getMessage());
            System.out.println(name + "=" + failure.getClass().getName() + "|" + detail);
        }
    }
}
