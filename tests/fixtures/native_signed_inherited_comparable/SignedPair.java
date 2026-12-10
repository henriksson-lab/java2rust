public final class SignedPair<T extends Comparable<T>> extends SignedHolder<T> {
    public SignedPair(T value) {
        super(value);
        if (value == null) return;
    }

    public int compareMember(SignedPair<T> other) {
        return value.compareTo(other.value);
    }
}
