import java.util.function.IntUnaryOperator;

public class NativeStagedIntUnaryInputProbe {
    static final IllegalStateException getterFailure = new IllegalStateException("getter");
    static final IllegalArgumentException callbackFailure = new IllegalArgumentException("callback");

    static class Worker {
        int entries;
        int completed;
        int invoke(IntUnaryOperator operator, int count) {
            entries++;
            int total = 0;
            for (int i = 0; i < count; i++) {
                total += operator.applyAsInt(i);
                completed++;
            }
            return total;
        }
    }

    static class Owner {
        IntUnaryOperator operator;
        int getters;
        int calls;
        int failAt;
        boolean getterThrows;
        boolean reenter;
        boolean active;
        Worker worker;

        IntUnaryOperator getOperator() {
            getters++;
            if (getterThrows) throw getterFailure;
            return operator;
        }
        int call(Worker target, int count) {
            return target.invoke(getOperator(), count);
        }
        int step(int value) {
            calls++;
            if (failAt != 0 && calls == failAt) throw callbackFailure;
            if (reenter && !active) {
                active = true;
                if (call(worker, 0) != 0) throw new AssertionError("nested zero");
                active = false;
            }
            return value + calls;
        }
    }

    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    public static int run() {
        Owner owner = new Owner();
        Worker worker = new Worker();
        owner.worker = worker;
        check(owner.call(worker, 0) == 0);
        check(owner.getters == 1 && worker.entries == 1 && worker.completed == 0);
        boolean nullInvocation = false;
        try { owner.call(worker, 1); }
        catch (NullPointerException failure) { nullInvocation = true; }
        check(nullInvocation && owner.getters == 2 && worker.entries == 2 && worker.completed == 0);

        owner.getterThrows = true;
        boolean sameGetterFailure = false;
        try { owner.call(worker, 0); }
        catch (IllegalStateException failure) { sameGetterFailure = failure == getterFailure; }
        check(sameGetterFailure && owner.getters == 3 && worker.entries == 2);
        owner.getterThrows = false;

        owner.operator = owner::step;
        check(owner.call(worker, 2) == 4);
        check(owner.calls == 2 && owner.getters == 4 && worker.entries == 3 && worker.completed == 2);
        check(owner.call(worker, 2) == 8);
        check(owner.calls == 4 && owner.getters == 5 && worker.entries == 4 && worker.completed == 4);

        owner.failAt = 6;
        boolean sameCallbackFailure = false;
        try { owner.call(worker, 3); }
        catch (IllegalArgumentException failure) { sameCallbackFailure = failure == callbackFailure; }
        check(sameCallbackFailure && owner.calls == 6 && owner.getters == 6
                && worker.entries == 5 && worker.completed == 5);
        owner.failAt = 0;
        check(owner.call(worker, 1) == 7);
        check(owner.calls == 7 && owner.getters == 7 && worker.entries == 6 && worker.completed == 6);

        owner.reenter = true;
        check(owner.call(worker, 1) == 8);
        check(owner.calls == 8 && owner.getters == 9 && worker.entries == 8
                && worker.completed == 7 && !owner.active);
        owner.operator = null;
        check(owner.call(worker, 0) == 0);
        check(owner.getters == 10 && worker.entries == 9 && worker.completed == 7);
        return 0;
    }

    public static void main(String[] args) { System.out.println(run()); }
}
