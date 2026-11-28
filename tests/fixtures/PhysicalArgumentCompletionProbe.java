public final class PhysicalArgumentCompletionProbe {
    static Cell saved;
    static FreshCell savedFresh;
    static int receiverCalls;
    static int consumeCalls;
    static int trace;

    static final class Cell {
        int value;
        void touch() { value++; }
    }

    static final class Holder {
        final Cell required = new Cell();
        Cell nullable;
    }

    static final class FreshCell {
        static int marker = initialize();
        int value;
        static int initialize() { record(1); return 7; }
        FreshCell() { record(2); }
        void touch() { value++; }
    }

    static void check(boolean condition) {
        if (!condition) throw new AssertionError("physical argument completion");
    }

    static void record(int event) { trace = trace * 10 + event; }

    static Holder receiver(Holder holder) {
        receiverCalls++;
        return holder;
    }

    static int consume(Cell value) {
        consumeCalls++;
        if (value == null) return -1;
        saved = value;
        value.touch();
        return value.value;
    }

    static int consumeReenter(Holder owner, Cell value) {
        consumeCalls++;
        if (value == null) return -1;
        owner.nullable = value;
        saved = value;
        value.touch();
        return value.value;
    }

    static int borrowed(Cell value) { return value.value; }

    static int nextArgument() { record(3); return 7; }

    static int consumeFresh(FreshCell value, int argument) {
        if (value == null) return -1;
        check(argument == 7);
        record(4);
        savedFresh = value;
        value.touch();
        return value.value;
    }

    public static int run() {
        receiverCalls = 0;
        consumeCalls = 0;
        Holder holder = new Holder();
        Cell live = holder.required;
        check(consume(holder.required) == 1);
        check(consume(holder.required) == 2);
        check(saved == live && live.value == 2 && holder.required == live);
        check(consume(live) == 3 && live == saved && borrowed(live) == 3);

        holder.nullable = live;
        check(consume(holder.nullable) == 4 && saved == live);
        holder.nullable = null;
        check(consume(holder.nullable) == -1 && saved == live && live.value == 4);
        check(consumeReenter(holder, receiver(holder).required) == 5);
        check(receiverCalls == 1 && holder.nullable == live && saved == live);
        check(borrowed(holder.required) == 5 && borrowed(live) == 5);

        int beforeCalls = consumeCalls;
        try {
            consume(receiver(null).required);
            throw new AssertionError("null receiver accepted");
        } catch (NullPointerException expected) {
            check(receiverCalls == 2 && consumeCalls == beforeCalls);
        }
        check(saved == live && live.value == 5);

        trace = 0;
        check(consumeFresh(new FreshCell(), nextArgument()) == 1);
        check(trace == 1234 && FreshCell.marker == 7 && savedFresh.value == 1);
        FreshCell previous = savedFresh;
        trace = 0;
        check(consumeFresh(new FreshCell(), nextArgument()) == 1);
        check(trace == 234 && savedFresh != previous && previous.value == 1);
        check(savedFresh.value == 1 && borrowed(live) == 5);
        return 0;
    }

    public static void main(String[] args) {
        check(run() == 0);
        System.out.println(0);
    }
}
