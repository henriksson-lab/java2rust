public final class ConstructorChildState<T> extends ConstructorParentState<T> {
    private final T echo;
    public ConstructorChildState(T value) {
        super(value);
        if (value == null) throw new IllegalArgumentException("missing value");
        echo = value;
    }
    public boolean same() { return value == echo; }
}
