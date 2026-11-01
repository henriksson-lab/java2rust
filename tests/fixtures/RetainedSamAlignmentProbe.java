import java.util.function.Consumer;

public class RetainedSamAlignmentProbe {
    interface Provider { int next(); }
    static final class Counter implements Provider {
        int draws;
        public int next() { return ++draws; }
    }
    static final class State {
        int bodies;
        int touches;
        int nulls;
        int arguments;
        int ownerTouches;
        boolean reentered;
        Stored owner;
    }
    static final class Stored {
        Consumer<? super Provider> action;
        Stored(Consumer<Object> root) { action = root; }
        Consumer<? super Provider> get() { return action; }
        void accept(Provider value) { action.accept(value); }
        void acceptReturned(State state, Provider value) { action.accept(argument(state, value)); }
        void touchOwner(State state) { state.ownerTouches++; }
    }
    static Provider argument(State state, Provider value) { state.arguments++; return value; }
    static void invoke(Consumer<? super Provider> action, Provider value) { action.accept(value); }
    static void check(boolean ok, String name) { if (!ok) throw new AssertionError(name); }
    public static int run() {
        State state = new State();
        Counter counter = new Counter();
        Consumer<Object> original = value -> {
            state.bodies++;
            state.owner.touchOwner(state);
            if (value == null) { state.nulls++; }
            else {
                check(value == counter, "received-original-source-header");
                state.touches++;
                counter.next();
            }
            if (!state.reentered) {
                state.reentered = true;
                state.owner.accept(null);
            }
        };
        Stored stored = new Stored(original);
        state.owner = stored;
        check(state.bodies == 0 && counter.draws == 0, "creation-is-lazy");
        stored.accept(counter);
        check(state.bodies == 2 && state.nulls == 1 && counter.draws == 1, "same-root-and-owner-reentry");
        stored.acceptReturned(state, counter);
        check(state.arguments == 1 && state.bodies == 3 && counter.draws == 2, "returned-provider-evaluated-once");
        invoke(stored.get(), counter);
        check(state.bodies == 4 && counter.draws == 3, "inline-nominal-adapter");
        stored.get().accept(counter);
        check(state.bodies == 5 && counter.draws == 4, "returned-retained-call");
        stored.accept(null);
        check(state.bodies == 6 && state.nulls == 2, "nullable-stored-input");
        invoke(stored.get(), null);
        check(state.bodies == 7 && state.nulls == 3, "nullable-inline-input");
        original.accept(counter);
        check(state.bodies == 8 && counter.draws == 5, "original-alias-shares-state");
        boolean caught = false;
        try { invoke(null, argument(state, counter)); } catch (NullPointerException expected) { caught = true; }
        check(caught && state.arguments == 2 && state.bodies == 8 && counter.draws == 5,
            "argument-before-null-callback-check");
        Consumer<? super Provider> retained = stored.get();
        original = null;
        retained.accept(counter);
        check(state.bodies == 9 && state.touches == 6 && counter.draws == 6, "retained-after-original-cleared");
        check(state.ownerTouches == 9 && state.nulls == 3, "canonical-owner-state");
        state.owner = null;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
