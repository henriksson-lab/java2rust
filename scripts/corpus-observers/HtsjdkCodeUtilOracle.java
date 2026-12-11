import htsjdk.samtools.util.CodeUtil;

public final class HtsjdkCodeUtilOracle {
    public static void main(String[] args) {
        StringBuilder first = new StringBuilder("first");
        StringBuilder fallback = new StringBuilder("fallback");
        System.out.println("selected=" + (CodeUtil.getOrElse(first, fallback) == first)
                + "|" + (CodeUtil.getOrElse(null, fallback) == fallback)
                + "|" + (CodeUtil.getOrElse(null, null) == null));
        System.out.println("same=" + (CodeUtil.getOrElse(first, first) == first));
        CodeUtil.applyIfNotNull(null, unused -> {
            throw new AssertionError("null input invoked consumer");
        });
        CodeUtil.applyIfNotNull(null, null);
        CodeUtil.applyIfNotNull(first, value -> {
            System.out.println("consumer=" + (value == first));
            value.append("!");
        });
        System.out.println("mutation=" + first);
        try {
            CodeUtil.applyIfNotNull(first, null);
        } catch (NullPointerException error) {
            System.out.println("null-action=" + error.getClass().getName());
        }
        try {
            CodeUtil.applyIfNotNull(first, value -> {
                throw new IllegalStateException(value.toString());
            });
        } catch (IllegalStateException error) {
            System.out.println("propagation=" + error.getClass().getName() + "|" + error.getMessage());
        }
    }
}
