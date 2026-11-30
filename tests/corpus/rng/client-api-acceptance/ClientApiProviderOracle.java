import java.util.Iterator;
import java.util.stream.Stream;
import org.apache.commons.rng.JumpableUniformRandomProvider;
import org.apache.commons.rng.LongJumpableUniformRandomProvider;
import org.apache.commons.rng.RandomProviderState;
import org.apache.commons.rng.RestorableUniformRandomProvider;
import org.apache.commons.rng.SplittableUniformRandomProvider;
import org.apache.commons.rng.UniformRandomProvider;

/** Scripted user ports; all stream/default algorithms are the pinned library's. */
public final class ClientApiProviderOracle {
    private static final IllegalStateException FAILURE = new IllegalStateException("port failure");
    private static final IllegalArgumentException BAD_STATE = new IllegalArgumentException("foreign state");

    private static void check(boolean value, int code) {
        if (!value) throw new AssertionError(code);
    }

    static final class Saved implements RandomProviderState {
        final long value;
        Saved(long value) { this.value = value; }
    }
    static final class ForeignState implements RandomProviderState {}

    static final class Script implements LongJumpableUniformRandomProvider, RestorableUniformRandomProvider {
        long value;
        int draws;
        int jumps;
        int longJumps;
        boolean fail;
        RandomProviderState restored;
        Script(long value) { this.value = value; }
        public long nextLong() { draws++; return value++; }
        public UniformRandomProvider jump() {
            jumps++;
            if (fail) { fail = false; throw FAILURE; }
            Script copy = new Script(value);
            value += 10;
            return copy;
        }
        public JumpableUniformRandomProvider longJump() {
            longJumps++;
            if (fail) { fail = false; throw FAILURE; }
            Script copy = new Script(value);
            value += 100;
            return copy;
        }
        public RandomProviderState saveState() { return new Saved(value); }
        public void restoreState(RandomProviderState state) {
            restored = state;
            if (!(state instanceof Saved)) throw BAD_STATE;
            value = ((Saved) state).value;
        }
    }

    // These are genuinely abstract state ports. The pinned interface explicitly
    // permits UnsupportedOperationException when a source cannot save/restore.
    static final class UnsupportedStateScript implements RestorableUniformRandomProvider {
        final UnsupportedOperationException failure;
        RandomProviderState attempted;
        int draws;
        int saves;
        int restores;
        UnsupportedStateScript(UnsupportedOperationException failure) { this.failure = failure; }
        public long nextLong() { draws++; return 17L; }
        public RandomProviderState saveState() { saves++; throw failure; }
        public void restoreState(RandomProviderState state) {
            restores++; attempted = state; throw failure;
        }
    }

    static final class SplitScript implements SplittableUniformRandomProvider {
        long value;
        int draws;
        int splits;
        boolean fail;
        UniformRandomProvider lastSource;
        SplitScript(long value) { this.value = value; }
        public long nextLong() {
            draws++;
            if (fail) { fail = false; throw FAILURE; }
            return value++;
        }
        public SplittableUniformRandomProvider split(UniformRandomProvider source) {
            splits++;
            lastSource = source;
            return new SplitScript(1000 + source.nextLong());
        }
    }

    private static void jumpAndState() {
        Script root = new Script(5);
        LongJumpableUniformRandomProvider longView = root;
        JumpableUniformRandomProvider jumpView = longView;
        UniformRandomProvider uniform = jumpView;
        Stream<UniformRandomProvider> stream = jumpView.jumps(2);
        check(root.jumps == 0 && root.draws == 0, 1);
        check(uniform == root && uniform.nextLong() == 5, 2);
        Iterator<UniformRandomProvider> it = stream.iterator();
        check(root.jumps == 0, 3);
        UniformRandomProvider first = it.next();
        UniformRandomProvider second = it.next();
        check(!it.hasNext() && root.jumps == 2 && root.value == 26, 4);
        check(first != root && second != root && first != second, 5);
        check(first.nextLong() == 6 && second.nextLong() == 16 && root.value == 26, 6);
        check(!jumpView.jumps(0).iterator().hasNext() && root.jumps == 2, 7);
        Iterator<UniformRandomProvider> unlimited = jumpView.jumps().limit(1).iterator();
        check(root.jumps == 2 && unlimited.next().nextLong() == 26 && !unlimited.hasNext(), 8);
        check(root.jumps == 3 && root.value == 36, 9);
        try { jumpView.jumps(-1); throw new AssertionError(10); }
        catch (IllegalArgumentException expected) { check(root.jumps == 3, 11); }

        Stream<JumpableUniformRandomProvider> longs = longView.longJumps(1);
        check(root.longJumps == 0 && uniform.nextLong() == 36, 12);
        JumpableUniformRandomProvider distant = longs.iterator().next();
        check(distant != root && distant.nextLong() == 37 && root.value == 137, 13);
        check(!longView.longJumps(0).iterator().hasNext() && root.longJumps == 1, 14);
        Iterator<JumpableUniformRandomProvider> more = longView.longJumps().limit(1).iterator();
        check(root.longJumps == 1 && more.next().nextLong() == 137 && !more.hasNext(), 15);
        check(root.longJumps == 2 && root.value == 237, 16);
        try { longView.longJumps(-1); throw new AssertionError(17); }
        catch (IllegalArgumentException expected) { check(root.longJumps == 2, 18); }

        RestorableUniformRandomProvider restorable = root;
        RandomProviderState state = restorable.saveState();
        check(state != restorable && uniform.nextLong() == 237 && root.value == 238, 19);
        restorable.restoreState(state);
        check(root.restored == state && uniform.nextLong() == 237, 20);
        try { restorable.restoreState(new ForeignState()); throw new AssertionError(21); }
        catch (IllegalArgumentException expected) { check(expected == BAD_STATE && root.value == 238, 22); }
        int drawsBeforeNullState = root.draws;
        try { restorable.restoreState(null); throw new AssertionError(52); }
        catch (IllegalArgumentException expected) {
            check(expected == BAD_STATE && root.restored == null && root.value == 238
                    && root.draws == drawsBeforeNullState, 53);
        }
        root.fail = true;
        Stream<UniformRandomProvider> failing = jumpView.jumps(1);
        check(root.fail && root.jumps == 3, 23);
        try { failing.iterator().next(); throw new AssertionError(24); }
        catch (IllegalStateException expected) { check(expected == FAILURE && root.value == 238, 25); }
        check(jumpView.jumps(1).iterator().next().nextLong() == 238 && root.jumps == 5, 26);
        root.fail = true;
        try { longView.longJumps(1).iterator().next(); throw new AssertionError(27); }
        catch (IllegalStateException expected) { check(expected == FAILURE && root.value == 248, 28); }
        check(longView.longJumps(1).iterator().next().nextLong() == 248 && root.longJumps == 4, 29);
    }

    private static void unsupportedStatePorts() {
        UnsupportedOperationException unavailable = new UnsupportedOperationException("state unavailable");
        UnsupportedStateScript root = new UnsupportedStateScript(unavailable);
        RestorableUniformRandomProvider stateView = root;
        UniformRandomProvider uniform = stateView;
        check(stateView == root && uniform == root, 54);
        try { stateView.saveState(); throw new AssertionError(55); }
        catch (UnsupportedOperationException expected) {
            check(expected == unavailable && root.saves == 1 && root.restores == 0
                    && root.draws == 0, 56);
        }
        RandomProviderState supplied = new Saved(23);
        try { stateView.restoreState(supplied); throw new AssertionError(57); }
        catch (UnsupportedOperationException expected) {
            check(expected == unavailable && root.attempted == supplied && root.restores == 1
                    && root.saves == 1 && root.draws == 0, 58);
        }
        check(uniform.nextLong() == 17L && root.draws == 1 && root.saves == 1 && root.restores == 1, 59);
    }

    private static void splitting() {
        SplitScript root = new SplitScript(7);
        SplittableUniformRandomProvider view = root;
        SplittableUniformRandomProvider selfChild = view.split();
        check(root.lastSource == root && root.draws == 1 && root.splits == 1, 30);
        check(selfChild != root && selfChild.nextLong() == 1007 && root.value == 8, 31);
        SplitScript source = new SplitScript(20);
        SplittableUniformRandomProvider otherChild = view.split(source);
        check(root.lastSource == source && source.draws == 1 && root.draws == 1, 32);
        check(otherChild != root && otherChild != source && otherChild.nextLong() == 1020, 33);
        Stream<SplittableUniformRandomProvider> stream = view.splits(2, source);
        check(root.splits == 2 && source.draws == 1, 34);
        check(source.nextLong() == 21, 35);
        Iterator<SplittableUniformRandomProvider> it = stream.iterator();
        check(root.splits == 2, 36);
        SplittableUniformRandomProvider first = it.next();
        SplittableUniformRandomProvider second = it.next();
        check(first != second && first.nextLong() == 1022 && second.nextLong() == 1023, 37);
        check(!it.hasNext() && root.splits == 4 && source.draws == 4 && root.value == 8, 38);
        check(!view.splits(0, source).iterator().hasNext() && root.splits == 4, 39);
        check(!view.splits(0).iterator().hasNext() && root.draws == 1, 40);
        Iterator<SplittableUniformRandomProvider> unbounded = view.splits(source).limit(1).iterator();
        check(root.splits == 4 && unbounded.next().nextLong() == 1024 && !unbounded.hasNext(), 41);
        Iterator<SplittableUniformRandomProvider> own = view.splits().limit(1).iterator();
        check(root.lastSource == source && own.next().nextLong() == 1008 && root.lastSource == root, 42);
        check(!own.hasNext() && root.value == 9, 43);
        try { view.splits(-1, null); throw new AssertionError(44); }
        catch (IllegalArgumentException expected) { check(root.splits == 6, 45); }
        try { view.splits(0, null); throw new AssertionError(46); }
        catch (NullPointerException expected) { check("source".equals(expected.getMessage()) && root.splits == 6, 47); }
        source.fail = true;
        Stream<SplittableUniformRandomProvider> failing = view.splits(1, source);
        check(source.fail && root.splits == 6, 48);
        try { failing.iterator().next(); throw new AssertionError(49); }
        catch (IllegalStateException expected) { check(expected == FAILURE && root.splits == 7, 50); }
        check(view.splits(1, source).iterator().next().nextLong() == 1025 && root.splits == 8, 51);
    }

    public static int run() { jumpAndState(); unsupportedStatePorts(); splitting(); return 0; }
    public static void main(String[] args) { System.out.println(run()); }
}
