interface DefaultProducer<T, E extends Throwable> {
    T apply(String text) throws E;
    DefaultProducer<?, RuntimeException> DEFAULT = text -> {
        DefaultHeaderState.calls++;
        return text;
    };
}
class DefaultHeaderState {
    static int calls;
    static int reads;
}
public class DefaultHeaderProbe {
    static DefaultProducer<?, ?> readDefault() {
        DefaultHeaderState.reads++;
        return DefaultProducer.DEFAULT;
    }
    static DefaultProducer<?, ?> copyOnly() {
        DefaultProducer<?, ?> selected = DefaultProducer.DEFAULT;
        DefaultProducer<?, ?> alias = selected;
        selected = DefaultProducer.DEFAULT;
        if (alias != selected) throw new IllegalStateException("copy changed original header");
        return selected;
    }
    @SuppressWarnings("rawtypes")
    static DefaultProducer<?, ?> rawView(DefaultProducer original) {
        return (DefaultProducer<?, ?>) original;
    }
    static DefaultProducer<String, RuntimeException> typed() {
        return text -> text;
    }
    static DefaultProducer<?, ?> nullableView(boolean clear) {
        DefaultProducer<?, ?> selected = null;
        selected = typed();
        if (clear) selected = null;
        return selected;
    }
    static DefaultProducer<?, ?> conditionalView(boolean present) {
        DefaultProducer<?, ?> selected = null;
        if (present) selected = typed();
        return selected;
    }
    public static int run() throws Throwable {
        DefaultHeaderState.calls = 0;
        DefaultHeaderState.reads = 0;
        DefaultProducer<?, ?> selected = copyOnly();
        DefaultProducer<?, ?> alias = selected;
        selected = readDefault();
        if (DefaultHeaderState.calls != 0 || DefaultHeaderState.reads != 1)
            throw new IllegalStateException("copy evaluated SAM or repeated getter");
        if (selected != alias || selected != DefaultProducer.DEFAULT || rawView(selected) != selected)
            throw new IllegalStateException("static/alias/raw view changed identity");
        String token = "original";
        if (nullableView(true) != null || nullableView(false).apply(token) != token)
            throw new IllegalStateException("reassignment changed null or producer result");
        if (conditionalView(false) != null || conditionalView(true).apply(token) != token)
            throw new IllegalStateException("branch assignment changed null or producer result");
        Object result = alias.apply(token);
        if (result != token || DefaultHeaderState.calls != 1)
            throw new IllegalStateException("callback did not retain original result reference");
        return 17;
    }
    public static void main(String[] args) throws Throwable {
        int result = run();
        if (result != 17) throw new AssertionError(result);
        System.out.println(0);
    }
}
