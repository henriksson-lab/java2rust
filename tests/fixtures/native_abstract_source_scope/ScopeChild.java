public final class ScopeChild extends AbstractScopeBase {
    int overrides;
    protected int transform() {
        overrides++;
        return 3;
    }
}
