interface IngressProducer<T,E extends Throwable> {
    T apply(String text) throws E;
}
class IngressConcrete implements IngressProducer<Object,RuntimeException> {
    int calls;
    public Object apply(String text) { calls++; return text; }
}
public class OwningProducerIngressProbe {
    static IngressProducer<Object,RuntimeException> ordinary(IngressConcrete original) {
        return original;
    }
    @SuppressWarnings({"rawtypes", "unchecked"})
    static IngressProducer<String,RuntimeException> raw(IngressConcrete original) {
        return (IngressProducer) original;
    }
    static IngressProducer<Object,RuntimeException> optional(IngressConcrete original) {
        return original;
    }
    static Object invoke(IngressProducer<Object,RuntimeException> original, String text) {
        return original.apply(text);
    }
    public static int run() {
        IngressConcrete original = new IngressConcrete();
        IngressConcrete alias = original;
        IngressProducer<Object,RuntimeException> first = ordinary(original);
        IngressProducer<String,RuntimeException> second = raw(original);
        if (original.calls != 0 || alias.calls != 0)
            throw new IllegalStateException("conversion invoked callback");
        if (first != ordinary(alias) || second != raw(alias))
            throw new IllegalStateException("conversion replaced owning header");
        String token = "original";
        if (first.apply(token) != token || second.apply(token) != token || invoke(original, token) != token)
            throw new IllegalStateException("conversion changed callback result");
        if (original.calls != 3 || alias.calls != 3)
            throw new IllegalStateException("conversion cloned mutable object");
        if (optional(null) != null || optional(original) != first || original.calls != 3)
            throw new IllegalStateException("conversion changed null");
        return 17;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 17) throw new AssertionError(result);
        System.out.println(0);
    }
}
