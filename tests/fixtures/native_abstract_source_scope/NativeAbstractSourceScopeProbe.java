public final class NativeAbstractSourceScopeProbe {
    public static int run() {
        ScopeChild first = new ScopeChild();
        ScopeChild second = new ScopeChild();
        ScopeContract original = first;
        ScopeContract alias = original;
        if (original != alias) return 1;
        ScopeToken input = new ScopeToken();
        input.value = 1;
        if (original.apply(input) != input) return 2;
        if (alias.apply(input) != input) return 3;
        if (input.value != 7 || first.calls != 2 || first.overrides != 2) return 4;
        if (first.current != input) return 5;
        if (second.calls != 0 || second.overrides != 0 || second.current != null) return 6;
        if (alias.apply(null) != null) return 7;
        if (first.calls != 3 || first.overrides != 2 || first.current != null) return 8;
        ScopeToken independent = new ScopeToken();
        independent.value = 2;
        ScopeContract other = second;
        if (other.apply(independent) != independent) return 9;
        if (independent.value != 5 || input.value != 7) return 10;
        if (second.calls != 1 || second.overrides != 1 || second.current != independent) return 11;
        if (first.calls != 3 || first.current != null) return 12;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
