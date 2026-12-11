import java.util.Collections;

public final class IterablesCallerOracle {
    public static void main(String[] args) {
        System.out.println("independent|" + IterablesCaller.independent(Collections.emptyIterator(), new String("extra")));
        failure("null-iterator", IterablesCaller::nullIterator);
        failure("null-iterable", IterablesCaller::nullIterable);
        failure("missing-cursor", IterablesCaller::missingCursor);
    }

    private static void failure(String label, Runnable call) {
        try {
            call.run();
            System.out.println(label + "|returned");
        } catch (NullPointerException error) {
            System.out.println(label + "|" + error.getClass().getName());
        }
    }
}
