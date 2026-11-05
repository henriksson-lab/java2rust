package probe.originaltypes;

/** Original String type binding across packaged exception constructors. */
public class CliParseExceptionStringPreparationProbe extends Exception {
    private static final long serialVersionUID = 1234567890123456789L;

    public CliParseExceptionStringPreparationProbe(final String message) {
        super(message);
    }

    public CliParseExceptionStringPreparationProbe(final Throwable cause) {
        super(cause);
    }

    public static CliParseExceptionStringPreparationProbe create(
            String message, Throwable cause) throws IllegalArgumentException {
        if (message == null) {
            throw new IllegalArgumentException();
        }
        if (cause == null) {
            return new CliParseExceptionStringPreparationProbe(message);
        }
        return new CliParseExceptionStringPreparationProbe(cause);
    }
}
