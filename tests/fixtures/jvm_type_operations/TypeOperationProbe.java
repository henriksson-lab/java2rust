import java.util.Map;
import java.util.HashMap;
public class TypeOperationProbe {
    private final Map<Class<?>, CastFace<?, ? extends Throwable>> values = new HashMap<>();
    private Class<?> saved;
    public Map<Class<?>, CastFace<?, ? extends Throwable>> raw() { return values; }
    @SuppressWarnings("unchecked")
    public <T> Object converter(Class<T> key) { return (CastFace<T, ?>) values.getOrDefault(key, null); }
    public Object cast(Object value) { return (SourcePayload) value; }
    public boolean is(Object value) { return value instanceof SourcePayload; }
    public boolean face(Object value) { return value instanceof CastFace; }
    public Object jdk(Object value) { return (java.lang.String) value; }
    public Object shadow(Object value) { return (String) value; }
    public Object type(Object value) { saved = (Class<?>) value; return saved; }
    public Class<?> saved() { return saved; }
    @SuppressWarnings("unchecked")
    public <T> Object identity(Object value) { return (T) value; }
    private boolean keep(boolean value) { return value; }
    public boolean guarded(Object value) {
        if (!(value instanceof SourcePayload)) { return false; }
        return keep(((SourcePayload) value) == value && once(value) instanceof CastFace);
    }
    private Object once(Object value) { CastCounter.operand = CastCounter.operand + 1; return value; }
    private int mark() { CastCounter.next = CastCounter.next + 1; return CastCounter.next; }
    private Object finish(Object first, int unused) { return first; }
    public Object ordered(Object value) { return finish((SourcePayload) once(value), mark()); }
}
