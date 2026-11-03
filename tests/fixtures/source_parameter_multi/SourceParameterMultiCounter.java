public final class SourceParameterMultiCounter implements SourceParameterMultiSource, SourceParameterMultiFactory {
    long state;
    int same;
    public SourceParameterMultiCounter(long value) { state = value; }
    public long draw() { return ++state; }
    public long peek() { return state; }
    public SourceParameterMultiSource make(SourceParameterMultiSource value) {
        if (value == this) same++;
        return new SourceParameterMultiCounter(value.draw());
    }
}
