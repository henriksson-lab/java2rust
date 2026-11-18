interface HeaderOriginProducer<T,E extends Throwable> {
    T apply(String text) throws E;
}
class HeaderOriginState { static int reads; static int calls; static int arguments; }
class HeaderHashOwner implements HeaderOriginProducer<Object,RuntimeException> {
    int hashes;
    boolean fail;
    public Object apply(String text) { HeaderOriginState.calls++; return text; }
    public int hashCode() {
        hashes++;
        if (fail) throw new IllegalStateException("hash invoked");
        return -1;
    }
}
class HeaderNullStringOwner implements HeaderOriginProducer<Object,RuntimeException> {
    int strings;
    int hashes;
    public Object apply(String text) { HeaderOriginState.calls++; return text; }
    public int hashCode() { hashes++; return 71; }
    public String toString() { strings++; return null; }
}
class HeaderMethodTarget {
    String prefix;
    HeaderMethodTarget(String prefix) { this.prefix = prefix; }
    String append(String text) { HeaderOriginState.calls++; return prefix + text; }
}
public class HeaderOriginalReferenceProbe {
    static final HeaderOriginProducer<?,RuntimeException> UNSUPPORTED = text -> {
        HeaderOriginState.calls++;
        throw new UnsupportedOperationException("later apply");
    };
    @SuppressWarnings("unchecked")
    static <T> T unsupported() { HeaderOriginState.reads++; return (T) UNSUPPORTED; }
    @SuppressWarnings("unchecked")
    static <T> T forward(HeaderOriginProducer<?,?> original) { return (T) original; }
    @SuppressWarnings("unchecked")
    static <T> T nullable(boolean present) { return present ? (T) UNSUPPORTED : null; }
    static HeaderOriginProducer<String,RuntimeException> capture(String prefix) {
        return text -> { HeaderOriginState.calls++; return prefix + text; };
    }
    static HeaderOriginProducer<String,RuntimeException> otherSite(String prefix) {
        return text -> { HeaderOriginState.calls++; return prefix + text; };
    }
    static Object argument() { HeaderOriginState.arguments++; return "argument"; }
    static void nullReceiver(HeaderOriginProducer<?,?> original) {
        try {
            original.equals(argument());
            throw new IllegalStateException("missing null receiver exception");
        } catch (NullPointerException expected) { }
    }
    public static int run() throws Throwable {
        HeaderOriginState.reads = 0; HeaderOriginState.calls = 0; HeaderOriginState.arguments = 0;
        unsupported();
        Object erased = unsupported();
        HeaderOriginProducer<String,RuntimeException> typed = unsupported();
        if (HeaderOriginState.reads != 3 || HeaderOriginState.calls != 0)
            throw new IllegalStateException("factory invoked callback or repeated field read");
        if (erased != unsupported() || typed != UNSUPPORTED)
            throw new IllegalStateException("header identity changed");
        int continued = 0;
        try {
            String wrong = unsupported();
            continued++;
            throw new IllegalStateException(wrong);
        } catch (ClassCastException expected) { }
        if (continued != 0 || HeaderOriginState.reads != 5 || HeaderOriginState.calls != 0)
            throw new IllegalStateException("generic cast timing changed");
        try { typed.apply("x"); throw new IllegalStateException("missing apply failure"); }
        catch (UnsupportedOperationException expected) { }
        if (HeaderOriginState.calls != 1) throw new IllegalStateException("apply count");
        if (nullable(false) != null || nullable(true) != erased)
            throw new IllegalStateException("null generic header changed");
        java.util.Map<String,HeaderOriginProducer<String,RuntimeException>> map = new java.util.HashMap<>();
        map.put("callback", unsupported());
        if (map.get("callback") != typed) throw new IllegalStateException("stored header changed");
        HeaderHashOwner owner = new HeaderHashOwner();
        HeaderOriginProducer<?,?> named = owner;
        Object original = forward(named);
        HeaderOriginProducer<?,?> projected = forward(named);
        HeaderHashOwner recovered = (HeaderHashOwner) original;
        if (named != projected || recovered != owner || owner.hashes != 0 || HeaderOriginState.calls != 1)
            throw new IllegalStateException("erasure copied or executed source object");
        String text = original.toString();
        if (!text.endsWith("@ffffffff") || owner.hashes != 1 || HeaderOriginState.calls != 1)
            throw new IllegalStateException("default toString ignored dynamic hash");
        if (original.getClass() != owner.getClass()) throw new IllegalStateException("original class changed");
        owner.fail = true;
        boolean hashFailed = false;
        try { original.toString(); }
        catch (IllegalStateException expected) { hashFailed = true; }
        if (!hashFailed || owner.hashes != 2) throw new IllegalStateException("hash failure timing");
        HeaderNullStringOwner nullOwner = new HeaderNullStringOwner();
        Object nullString = forward(nullOwner);
        if (nullOwner.strings != 0 || nullOwner.hashes != 0 || nullString.toString() != null
            || nullOwner.strings != 1 || nullOwner.hashes != 0)
            throw new IllegalStateException("nullable toString override changed");
        HeaderOriginProducer<String,RuntimeException> first = capture("a");
        HeaderOriginProducer<String,RuntimeException> second = capture("b");
        HeaderOriginProducer<String,RuntimeException> other = otherSite("a");
        Object firstObject = forward(first);
        if (first.getClass() != second.getClass() || first.getClass() == other.getClass()
            || firstObject.getClass() != first.getClass())
            throw new IllegalStateException("functional site class changed");
        if (!first.apply("x").equals("ax") || !second.apply("x").equals("bx"))
            throw new IllegalStateException("captured state changed");
        HeaderMethodTarget methodTarget = new HeaderMethodTarget("m");
        HeaderOriginProducer<String,RuntimeException> reference = methodTarget::append;
        Object referenceObject = forward(reference);
        HeaderOriginProducer<String,RuntimeException> referenceAlias = forward(reference);
        if (referenceAlias != reference || referenceObject.getClass() != reference.getClass()
            || !referenceAlias.apply("x").equals("mx"))
            throw new IllegalStateException("bound method reference changed");
        HeaderMethodTarget missing = null;
        boolean nullReference = false;
        try { HeaderOriginProducer<String,RuntimeException> ignored = missing::append; }
        catch (NullPointerException expected) { nullReference = true; }
        if (!nullReference) throw new IllegalStateException("method reference null checked too late");
        nullReceiver(null);
        if (HeaderOriginState.arguments != 1) throw new IllegalStateException("receiver null checked before argument");
        return 17;
    }
    public static void main(String[] args) throws Throwable {
        if (run() != 17) throw new IllegalStateException("wrong result");
        System.out.println(0);
    }
}
