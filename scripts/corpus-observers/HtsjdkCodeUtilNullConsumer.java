import htsjdk.samtools.util.CodeUtil;

public final class HtsjdkCodeUtilNullConsumer {
    public static void run(boolean present) {
        CodeUtil.<String>applyIfNotNull(present ? "input" : null, null);
    }
}
