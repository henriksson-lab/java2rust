public final class PriorFieldStagingProbe {
    static final class Token {
        int value;
        Token(int value) { this.value = value; }
    }
    static final class Group {
        final Token token;
        Group(Token token) { this.token = token; }
    }
    static final class ImplicitSmall {
        final Token token = new Token(7);
        final Group group = new Group(token);
    }
    static final class ExplicitSmall {
        final Token token = new Token(7);
        final Group group = new Group(token);
        ExplicitSmall() {}
    }

    static int events;
    static int tokenCalls;
    static int groupCalls;
    static int readCalls;
    static IllegalStateException sentinel;

    static void event(int step) { events = events * 10 + step; }
    static void reset() { events = 0; tokenCalls = 0; groupCalls = 0; readCalls = 0; }
    static int markMiddle() { event(3); return 31; }
    static Token makeToken() { event(1); tokenCalls++; return new Token(7); }
    static Group makeGroup(int step, Token token) { event(step); groupCalls++; return new Group(token); }
    static int readSame(Token first, Token second, Token third, Token repeated) {
        event(5);
        readCalls++;
        if (first != second || second != third || third != repeated) return -1;
        return first.value;
    }
    static Group throwGroup(Token token) {
        event(2);
        groupCalls++;
        if (token == null) throw new AssertionError("prior field disappeared");
        throw sentinel;
    }
    static final class ImplicitChain {
        final Token token = makeToken();
        final Group group = makeGroup(2, token);
        final int middle = markMiddle();
        final Group chain = makeGroup(4, group.token);
        final int observed = readSame(token, group.token, chain.token, group.token);
    }
    static final class ExplicitChain {
        final Token token = makeToken();
        final Group group = makeGroup(2, token);
        final int middle = markMiddle();
        final Group chain = makeGroup(4, group.token);
        final int observed = readSame(token, group.token, chain.token, group.token);
        ExplicitChain(Token token) {
            if (token.value != 99) throw new AssertionError("constructor parameter scope");
            event(6);
        }
    }
    static final class ImplicitThrowing {
        final Token token = makeToken();
        final Group group = throwGroup(token);
        final int skipped = markMiddle();
        final Group later = makeGroup(4, token);
    }
    static final class ExplicitThrowing {
        final Token token = makeToken();
        final Group group = throwGroup(token);
        final int skipped = markMiddle();
        final Group later = makeGroup(4, token);
        ExplicitThrowing() { event(6); }
    }

    public static int run() {
        ImplicitSmall small = new ImplicitSmall();
        ExplicitSmall explicitSmall = new ExplicitSmall();
        if (small.token != small.group.token || explicitSmall.token != explicitSmall.group.token) return 1;
        if (small.token == explicitSmall.token) return 2;

        reset();
        ImplicitChain first = new ImplicitChain();
        if (events != 12345 || tokenCalls != 1 || groupCalls != 2 || readCalls != 1) return 3;
        if (first.middle != 31 || first.observed != 7 || first.token != first.group.token || first.token != first.chain.token) return 4;
        reset();
        ImplicitChain second = new ImplicitChain();
        if (events != 12345 || tokenCalls != 1 || groupCalls != 2 || readCalls != 1) return 5;
        if (second.middle != 31 || first.token == second.token || second.token != second.group.token || second.token != second.chain.token) return 6;
        first.token.value = 19;
        if (first.group.token.value != 19 || first.chain.token.value != 19 || second.token.value != 7) return 7;

        reset();
        ExplicitChain explicit = new ExplicitChain(new Token(99));
        if (events != 123456 || tokenCalls != 1 || groupCalls != 2 || readCalls != 1) return 8;
        if (explicit.middle != 31 || explicit.observed != 7 || explicit.token != explicit.group.token || explicit.token != explicit.chain.token) return 9;
        if (explicit.token == first.token || explicit.token == second.token) return 10;

        sentinel = new IllegalStateException("initializer-sentinel");
        reset();
        try { new ImplicitThrowing(); return 11; }
        catch (IllegalStateException actual) { if (actual != sentinel) return 12; }
        if (events != 12 || tokenCalls != 1 || groupCalls != 1 || readCalls != 0) return 13;
        reset();
        try { new ExplicitThrowing(); return 14; }
        catch (IllegalStateException actual) { if (actual != sentinel) return 15; }
        if (events != 12 || tokenCalls != 1 || groupCalls != 1 || readCalls != 0) return 16;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
