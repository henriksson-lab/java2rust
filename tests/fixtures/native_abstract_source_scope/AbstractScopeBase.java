public abstract class AbstractScopeBase implements ScopeContract {
    int calls;
    ScopeToken current;
    protected abstract int transform();
    protected final int delta() { return transform(); }
    public ScopeToken apply(ScopeToken input) {
        calls++;
        current = input;
        if (input != null) input.value += delta();
        return current;
    }
}
