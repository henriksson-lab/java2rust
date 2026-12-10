public class PublicFinalCapture<T> {
    public final T payload;

    public PublicFinalCapture(T payload) {
        this.payload = payload;
    }

    @Override public boolean equals(Object input) {
        if (this == input) return true;
        if (input == null || getClass() != input.getClass()) return false;
        PublicFinalCapture<?> other = (PublicFinalCapture<?>) input;
        return payload != null ? payload.equals(other.payload) : other.payload == null;
    }

    @Override public int hashCode() {
        return payload == null ? 0 : payload.hashCode();
    }
}
